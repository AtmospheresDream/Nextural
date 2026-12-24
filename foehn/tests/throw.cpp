struct Counted {
	int *n;
	~Counted() { ++*n; }
};

struct Base {
	int a;
};

struct Derived : Base {
	int b;
};

struct Big {
	int *copies;
	int filler[40];
	Big(int *n) : copies(n), filler() { ++*copies; }
	Big(const Big &o) : copies(o.copies), filler() { ++*copies; }
	~Big() { --*copies; }
};

struct GameString {
	void *unused;
	char *text;
	char inline_rest[12];
	unsigned length, capacity;
};

extern "C" void *(__cdecl *game_malloc)(unsigned);
extern "C" int(__cdecl *game_file_exists)(GameString);

static __declspec(noinline) void down(int depth, int what, int *n)
{
	Counted here{n};
	if (depth) {
		down(depth - 1, what, n);
		++*n;
		return;
	}
	if (what == 0) throw 5;
	if (what == 1) throw Derived{{6}, 7};
	if (what == 2) throw "text";
	throw Big(n);
}

static __declspec(noinline) void again(int *n)
{
	try {
		Counted here{n};
		down(3, 0, n);
	} catch (...) {
		Counted there{n};
		throw;
	}
}

static __declspec(noinline) void replaced(int *n)
{
	try {
		down(2, 0, n);
	} catch (int v) {
		Counted here{n};
		throw Derived{{v}, 9};
	}
}

static __declspec(noinline) int inside_catch(int *n)
{
	try {
		down(1, 0, n);
	} catch (int v) {
		try {
			down(4, 1, n);
		} catch (const Base &b) {
			return v * 10 + b.a;
		}
	}
	return -1;
}

#define EXPECT(x) do { if (!(x)) return __LINE__; } while (0)

extern "C" int throw_round(int seed)
{
	int n = 0, caught = 0, live = 0;
	volatile int keep = seed;
	for (int i = 0; i < 10; i++) {
		try {
			down(i, 0, &n);
		} catch (const char *) {
			return __LINE__;
		} catch (int v) {
			caught += v;
		}
	}
	EXPECT(caught == 50 && n == 55 && keep == seed);
	n = 0;
	try {
		down(5, 1, &n);
		return __LINE__;
	} catch (const Base &b) {
		EXPECT(b.a == 6 && static_cast<const Derived &>(b).b == 7);
	}
	EXPECT(n == 6);
	n = 0;
	try {
		down(0, 2, &n);
		return __LINE__;
	} catch (const char *s) {
		EXPECT(s[0] == 't' && s[4] == 0);
	}
	try {
		throw Big(&live);
	} catch (Big b) {
		EXPECT(live >= 2);
	}
	EXPECT(live == 0);
	n = 0;
	try {
		again(&n);
		return __LINE__;
	} catch (int v) {
		EXPECT(v == 5 && n == 6);
	}
	n = 0;
	try {
		replaced(&n);
		return __LINE__;
	} catch (Derived d) {
		EXPECT(d.a == 5 && d.b == 9 && n == 4);
	}
	n = 0;
	EXPECT(inside_catch(&n) == 56 && n == 7 && keep == seed);
	return 0;
}

extern "C" int game_throw_round()
{
	GameString s = {};
	s.text = (char *)game_malloc(64);
	s.length = s.capacity = 0xFFFFFFF0;
	int n = 0;
	try {
		Counted here{&n};
		game_file_exists(s);
		return __LINE__;
	} catch (int) {
		return __LINE__;
	} catch (...) {
		n += 10;
	}
	EXPECT(n == 11);
	return 0;
}

extern "C" void throw_uncaught() { throw 1; }
