#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>

struct Wave {
	int rate = 0;
	std::vector<float> s;
	long frames() const { return s.size() / 2; }
};

static Wave read_wave(const char *path)
{
	FILE *f = fopen(path, "rb");
	if (!f) perror(path), exit(2);
	uint8_t h[12], c[8], fmt[16] = {};
	Wave w;
	if (fread(h, 1, 12, f) != 12 || memcmp(h, "RIFF", 4) || memcmp(h + 8, "WAVE", 4)) goto bad;
	while (fread(c, 1, 8, f) == 8) {
		uint32_t n;
		memcpy(&n, c + 4, 4);
		if (!memcmp(c, "data", 4)) {
			uint16_t channels, bits;
			memcpy(&channels, fmt + 2, 2);
			memcpy(&w.rate, fmt + 4, 4);
			memcpy(&bits, fmt + 14, 2);
			if (channels != 2 || bits != 16) goto bad;
			static int16_t buf[65536];
			for (size_t got; (got = fread(buf, 2, 65536, f)) > 0;)
				for (size_t i = 0; i < got; i++) w.s.push_back(buf[i] / 32768.f);
			w.s.resize(w.s.size() / 2 * 2);
			fclose(f);
			return w;
		}
		if (!memcmp(c, "fmt ", 4) && n >= 16) {
			if (fread(fmt, 1, 16, f) != 16) goto bad;
			n -= 16;
		}
		fseek(f, n + (n & 1), SEEK_CUR);
	}
bad:
	fprintf(stderr, "%s: not a 16-bit stereo wave file\n", path);
	exit(2);
}

static double db(double v) { return 20 * log10(std::max(v, 1e-6)); }

struct Match {
	double r = -1, gain = 0, rest = 0;
	long at = 0;
};

static Match compare(const Wave &x, long at, const Wave &ref, long lag, long n)
{
	double xx = 0, yy = 0, xy = 0;
	long len = ref.s.size();
	lag = (lag % ref.frames() + ref.frames()) % ref.frames();
	const float *a = &x.s[at * 2];
	for (long i = 0, j = lag * 2; i < n * 2; i++) {
		double p = a[i], q = ref.s[j];
		xx += p * p, yy += q * q, xy += p * q;
		if (++j == len) j = 0;
	}
	Match m;
	m.at = lag;
	if (xx > 0 && yy > 0) {
		m.r = xy / sqrt(xx * yy);
		m.gain = xy / yy;
		m.rest = sqrt(std::max(0., xx - xy * xy / yy) / (2 * n));
	}
	return m;
}

static std::vector<float> thin(const Wave &w, long from, long n, int by)
{
	std::vector<float> out(n / by);
	for (size_t i = 0; i < out.size(); i++)
		for (int k = 0; k < by; k++) out[i] += w.s[(from + i * by + k) * 2] + w.s[(from + i * by + k) * 2 + 1];
	return out;
}

static Match near(const Wave &x, long at, const Wave &ref, long lag, long n, int reach)
{
	Match best;
	for (int d = -reach; d <= reach; d++) {
		Match m = compare(x, at, ref, lag + d, n);
		if (m.r > best.r) best = m;
	}
	return best;
}

static Match find(const Wave &x, long at, const Wave &ref, long n)
{
	const int by = 8;
	static const std::vector<float> all = thin(ref, 0, ref.frames(), by);
	std::vector<float> a = thin(x, at, n, by);
	size_t best = 0;
	float top = 0;
	for (size_t lag = 0; lag < all.size(); lag++) {
		float xy = 0, yy = 1e-9f;
		size_t m = std::min(a.size(), all.size() - lag);
		if (m < a.size() / 2) break;
		for (size_t i = 0; i < m; i++) xy += a[i] * all[lag + i], yy += all[lag + i] * all[lag + i];
		if (xy > 0 && xy * xy / yy > top) top = xy * xy / yy, best = lag;
	}
	return near(x, at, ref, best * by, n, by * 2);
}

int main(int argc, char **argv)
{
	if (argc < 2) return fprintf(stderr, "usage: wave CAPTURE.wav [REFERENCE.wav]\n"), 2;
	Wave x = read_wave(argv[1]), ref;
	if (argc > 2) {
		ref = read_wave(argv[2]);
		if (ref.rate != x.rate) return fprintf(stderr, "the reference must be %d Hz\n", x.rate), 2;
	}
	long n = x.rate, start = 0, quiet = 0, longest = 0, seconds = x.frames() / n;
	const float hush = 0.0005f;
	while (start < x.frames() && fabsf(x.s[start * 2]) < hush && fabsf(x.s[start * 2 + 1]) < hush) start++;
	for (long i = start; i < x.frames(); i++) {
		quiet = fabsf(x.s[i * 2]) < hush && fabsf(x.s[i * 2 + 1]) < hush ? quiet + 1 : 0;
		longest = std::max(longest, quiet);
	}
	if (start >= x.frames()) return printf("length %ld s, silent\n", seconds), 1;
	printf("length %ld s, first sound at %.2f s, longest silence after it %.3f s\n", seconds, (double)start / n, (double)longest / n);
	puts(argc > 2 ? "second  peak dB  RMS dB  match  gain dB  rest dB  position s  slip" : "second  peak dB  RMS dB");
	Match last;
	long jumps = 0, matched = 0, checked = 0, total = 0;
	for (long s = 0; s < seconds; s++) {
		double peak = 0, sum = 0;
		for (long i = s * n * 2; i < (s + 1) * n * 2; i++) peak = std::max(peak, (double)fabsf(x.s[i])), sum += x.s[i] * x.s[i];
		double rms = sqrt(sum / (2 * n));
		printf("%6ld  %7.1f  %6.1f", s, db(peak), db(rms));
		if (argc > 2 && rms > hush && s * n >= start) {
			checked++;
			Match m = last.r > 0.5 ? near(x, s * n, ref, last.at + n, n, 24) : Match();
			long slip = m.at - (last.at + n) % ref.frames();
			if (m.r < 0.5) {
				m = find(x, s * n, ref, n);
				if (m.r > 0.5) jumps += last.r > 0.5;
				slip = 0;
			}
			if (m.r > 0.5) matched++, total += slip;
			printf("  %5.3f  %7.1f  %7.1f  %10.3f  %4ld", m.r, db(m.gain), db(m.rest), (double)m.at / n, slip);
			last = m;
		}
		putchar('\n');
	}
	if (argc > 2) {
		printf("%ld of %ld seconds match, %ld jumps, total slip %ld samples (%.1f per million)\n", matched, checked, jumps, total,
			matched ? total * 1e6 / (matched * n) : 0.);
		return !(checked && matched >= checked * 9 / 10 && labs(total) <= n / 1000 + matched * n / 10000);
	}
	return 0;
}
