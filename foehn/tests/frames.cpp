#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/extensions/Xdamage.h>
#include <cstdio>
#include <cstdlib>
#include <ctime>
#include <poll.h>
#include <unistd.h>

static double now()
{
	timespec t;
	clock_gettime(CLOCK_MONOTONIC, &t);
	return t.tv_sec + t.tv_nsec / 1e9;
}

static int ignore(Display *, XErrorEvent *) { return 0; }

static int green(Display *d, int x, int y, int w, int h)
{
	XImage *image = XGetImage(d, DefaultRootWindow(d), x, y, w, h, AllPlanes, ZPixmap);
	if (!image) return 0;
	int count = 0;
	for (int i = 0; i < w * h; i++) {
		unsigned long p = XGetPixel(image, i % w, i / w);
		count += (p >> 8 & 255) > 170 && (p >> 16 & 255) < 90 && (p & 255) < 130;
	}
	XDestroyImage(image);
	return count;
}

int main(int argc, char **argv)
{
	if (argc < 4) return fprintf(stderr, "usage: frames WIDTH HEIGHT SECONDS [program [arguments]]\n"), 2;
	int width = atoi(argv[1]), height = atoi(argv[2]), error, event;
	double length = atof(argv[3]);
	Display *d = XOpenDisplay(nullptr);
	if (!d || !XDamageQueryExtension(d, &event, &error)) return fprintf(stderr, "no display with the damage extension\n"), 2;
	XSetErrorHandler(ignore);
	XDamageCreate(d, DefaultRootWindow(d), XDamageReportRawRectangles);
	XSync(d, False);
	double start = now(), first = 0, menu = argc > 4 ? 0 : start, last = start, worst = 0;
	pid_t child = argc > 4 ? fork() : getppid();
	if (!child) {
		setsid();
		dup2(2, 1);
		execvp(argv[4], argv + 4);
		_exit(127);
	}
	long frames = 0;
	while (!menu || now() < menu + length) {
		if (!menu && now() > start + 120) return printf("%d no menu\n", child), 1;
		pollfd p = {ConnectionNumber(d), POLLIN, 0};
		if (!XPending(d)) poll(&p, 1, 100);
		while (XPending(d)) {
			XEvent e;
			XNextEvent(d, &e);
			if (e.type != event + XDamageNotify) continue;
			XRectangle r = ((XDamageNotifyEvent *)&e)->area;
			if (r.width != width || r.height != height) continue;
			double t = now();
			if (!first) first = t;
			if (!menu) {
				int unit = height / 480, x = r.x + width / 2 - 96 * unit;
				if (green(d, x, r.y + 306 * unit, 192 * unit, 32 * unit) > 100 && green(d, x, r.y + 420 * unit, 192 * unit, 32 * unit) > 50) menu = last = t;
				continue;
			}
			frames++;
			if (t - last > worst) worst = t - last;
			last = t;
		}
	}
	if (argc > 4) printf("%d %.2f %.2f\n", child, first - start, menu - start);
	else printf("%ld %.0f\n", frames, worst * 1000);
}
