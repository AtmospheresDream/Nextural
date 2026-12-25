#include "check.h"

#define BLOCKS 2000
#define SIZE 600

static HANDLE heap, going, stopping;
static void *volatile *block[BLOCKS];
static volatile LONG rounds;

static DWORD WINAPI late(void *arg)
{
	(void)arg;
	while (WaitForSingleObject(stopping, 0) == WAIT_TIMEOUT) {
		for (int i = 0; i < BLOCKS; i++) block[i][0] = block[i][1] = (void *)&block[i];
		if (++rounds == 1) SetEvent(going);
	}
	*(volatile int *)4 = 1;
	return 0;
}

static int was_given_back(void *p)
{
	for (int i = 0; i < BLOCKS; i++)
		if (p == (void *)block[i]) return 1;
	return 0;
}

void start(void)
{
	heap = GetProcessHeap();
	going = CreateEventA(0, FALSE, FALSE, 0);
	stopping = CreateEventA(0, TRUE, FALSE, 0);
	for (int i = 0; i < BLOCKS; i++) CHECK(block[i] = HeapAlloc(heap, 0, SIZE));
	CHECK(CreateThread(0, 0, late, 0, 0, 0));
	CHECK(WaitForSingleObject(going, INFINITE) == WAIT_OBJECT_0);
	const char *line = GetCommandLineA();
	if (line[length(line) - 1] == '!') {
		SetEvent(stopping);
		Sleep(INFINITE);
	}
	timeEndPeriod(1);
	for (int i = 0; i < BLOCKS; i++) CHECK(i % 4 == 0 || HeapFree(heap, 0, (void *)block[i]));
	for (int i = 0; i < BLOCKS; i += 4) {
		char *moved = HeapReAlloc(heap, 0, (void *)block[i], SIZE * 2);
		CHECK(moved && !was_given_back(moved) && *(void **)moved == (void *)&block[i] && !moved[SIZE] && !moved[SIZE * 2 - 1]);
	}
	CHECK(!HeapFree(heap, 0, (void *)block[1]));
	for (int i = 0; i < BLOCKS; i++) CHECK(!was_given_back(HeapAlloc(heap, 0, SIZE)));
	LONG seen = rounds;
	while (rounds < seen + 2) Sleep(1);
	SetEvent(stopping);
	Sleep(50);
	ExitProcess(42);
}
