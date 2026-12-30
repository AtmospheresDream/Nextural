
#include <sys/resource.h>
#include <time.h>
static long long clock_us() {
  timespec t;
  clock_gettime(CLOCK_MONOTONIC, &t);
  return (long long)t.tv_sec * 1000000 + t.tv_nsec / 1000;
}

void sample_swap() {
  extern unsigned sample_draws, sample_vertices;
  extern void sample_start(bool), page_frame(int);
  extern bool sample_waiting;
  static bool watch = getenv("MEASURE_PAGES") != nullptr;
  int total = watch ? 301 : 121;
  static long long draws[301], vertices[301];
  auto calls = sample_draws, sent = sample_vertices;
  sample_draws = sample_vertices = 0;
  static int frames, count;
  static long long start, loaded, prev, times[301];
  static char id[16];
  static FILE *list;
  if (!frames++) {
    list = fopen("samples.txt", "r");
    if (!list)
      exit(2);
    start = clock_us();
  }
  auto now = clock_us();
  if (now - start > 20000000)
    exit(3);
  if (!*id) {
    if (frames < 60 || now - start < 500000)
      return;
    if (fscanf(list, "%15s", id) != 1)
      exit(0);
    sample_start(watch);
    go_to_map(id);
    start = clock_us();
    return;
  }
  if (!loaded) {
    if (sample_waiting || *(int *)0x7EF29C || !find_player() ||
        *(int *)0x7F7C84 || strcmp(((Text *)0x65F318)->c_str(), id))
      return;
    loaded = now;
    count = -30;
    print_world();
  }
  if (watch) {
    page_frame(count);
    if ((count == 59 || count == 235) && getenv("JUMP")) {
      float dx = count == 59 ? 8192 : -8192;
      find_player()->pos[0] += dx;
      *(float *)((char *)find_player() + 0x208) += dx;
    }
    if (count == 59 || count == 80 || count == 230 || count == 300)
      fprintf(stderr, "pos %.0f %.0f %.0f vis %u surf %u\n",
              find_player()->pos[0], find_player()->pos[1],
              find_player()->pos[2], *(unsigned *)0x810628,
              *(unsigned *)0x7ffe1c);
    fprintf(stderr, "frame %d %lld\n", count, now - prev);
  }
  if (count >= 0) {
    draws[count] = calls;
    vertices[count] = sent;
    times[count] = now - prev;
  }
  prev = now;
  if (++count < total)
    return;
  auto order = [](const void *a, const void *b) {
    auto d = *(const long long *)a - *(const long long *)b;
    return (d > 0) - (d < 0);
  };
  qsort(times, total, sizeof times[0], order);
  if (watch)
    fprintf(stderr, "\np99 %lld max %lld\n", times[297], times[300]);
  qsort(draws, total, sizeof draws[0], order);
  qsort(vertices, total, sizeof vertices[0], order);
  rusage r;
  getrusage(RUSAGE_SELF, &r);
  fprintf(stderr, "\nsample %s %lld %lld %ld %lld %lld\n", id, loaded - start,
          times[total / 2], r.ru_maxrss, draws[total / 2], vertices[total / 2]);
  *id = 0;
  loaded = 0;
}
