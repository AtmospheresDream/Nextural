#define _GNU_SOURCE
#include <dlfcn.h>
#include <pthread.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

static int64_t began;
static int times;

static int64_t now(clockid_t c)
{
	struct timespec t;
	syscall(SYS_clock_gettime, c, &t);
	return t.tv_sec * 1000000000ll + t.tv_nsec;
}

__attribute__((constructor)) static void begin(void)
{
	times = atoi(getenv("STUNT_SPEED") ? getenv("STUNT_SPEED") : "1");
	began = now(CLOCK_MONOTONIC);
}

int clock_gettime(clockid_t c, struct timespec *t)
{
	int64_t ns = now(c);
	if (c == CLOCK_MONOTONIC && times > 1) ns = began + (ns - began) * times;
	t->tv_sec = ns / 1000000000;
	t->tv_nsec = ns % 1000000000;
	return 0;
}

static struct timespec real_time(const struct timespec *t)
{
	int64_t ns = began + (t->tv_sec * 1000000000ll + t->tv_nsec - began) / times;
	struct timespec real = {ns / 1000000000, ns % 1000000000};
	return real;
}

int pthread_cond_clockwait(pthread_cond_t *cond, pthread_mutex_t *mutex, clockid_t c, const struct timespec *t)
{
	static int (*wait)(pthread_cond_t *, pthread_mutex_t *, clockid_t, const struct timespec *);
	if (!wait) wait = dlsym(RTLD_NEXT, "pthread_cond_clockwait");
	struct timespec real = c == CLOCK_MONOTONIC && times > 1 ? real_time(t) : *t;
	return wait(cond, mutex, c, &real);
}

int clock_nanosleep(clockid_t c, int flags, const struct timespec *t, struct timespec *left)
{
	struct timespec real = *t;
	if (c == CLOCK_MONOTONIC && times > 1 && flags & TIMER_ABSTIME) real = real_time(t);
	else if (c == CLOCK_MONOTONIC && times > 1) {
		int64_t ns = (t->tv_sec * 1000000000ll + t->tv_nsec) / times;
		real.tv_sec = ns / 1000000000;
		real.tv_nsec = ns % 1000000000;
	}
	return syscall(SYS_clock_nanosleep, c, flags, &real, left) ? 4 : 0;
}
