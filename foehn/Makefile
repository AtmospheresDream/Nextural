CXX := g++
BUILD := build
ifdef GET_TEST
BUILD := build/get-test
ONLINE_TEST := $(wildcard $(dir $(abspath $(GET_TEST)))nx_online_test.h)
endif
NX_NAME ?= $(shell cat ../VERSION)
NX_VERSION := -DNX_VERSION='"$(NX_NAME)"'
CXXFLAGS := $(NX_VERSION) -m32 -std=gnu++17 -O1 -g -fno-pie -nostdinc++ -fno-exceptions -fno-rtti -fno-threadsafe-statics -mincoming-stack-boundary=2 \
	-fno-strict-aliasing -D_FILE_OFFSET_BITS=64 -Wall -Wextra -idirafter /usr/include/x86_64-linux-gnu
OLDER_LIBC := $(foreach f,sscanf strtol strtoul strtoull,--redefine-sym __isoc23_$f=$f)
OBJS := $(patsubst src/%.cpp,$(BUILD)/%.o,$(wildcard src/*.cpp))

$(BUILD)/foehn: $(OBJS)
	gcc -m32 -no-pie -Wl,-Ttext-segment=0x24000000 -o $@ $(OBJS) -ldl -lpthread -lm

$(BUILD)/%.o: src/%.cpp $(wildcard src/*.h) $(wildcard src/*.inc) Makefile
	@mkdir -p $(BUILD)
	$(CXX) $(CXXFLAGS) -c $< -o $@
	objcopy $(OLDER_LIBC) $@

FETCH_HDR := ../src/get/nx_fetch.h ../src/get/nx_get_keys.h ../src/online/nx_call.h ../src/online/nx_online_keys.h
SIGNIN_HDR := ../src/online/nx_callback.h ../src/online/nx_signin.h ../src/online/nx_proof.h ../src/online/nx_online_keys.h
$(BUILD)/fetch.o: $(FETCH_HDR) ../VERSION
$(BUILD)/signin.o: $(SIGNIN_HDR)
STEAM_HDR := ../src/net/nx_steam.h ../src/net/steam_types.h ../src/online/nx_online_keys.h
$(BUILD)/steam.o: $(STEAM_HDR)
ifdef GET_TEST
$(BUILD)/steam.o: CXXFLAGS += $(if $(ONLINE_TEST),-DNX_ONLINE_TEST='"$(ONLINE_TEST)"')
$(BUILD)/steam.o: $(ONLINE_TEST) again
$(BUILD)/signin.o: CXXFLAGS += $(if $(ONLINE_TEST),-DNX_ONLINE_TEST='"$(ONLINE_TEST)"') -DNX_SIGN_OPENER='"$(abspath $(BUILD))/opener"'
$(BUILD)/signin.o: $(ONLINE_TEST) again
$(BUILD)/fetch.o: CXXFLAGS += -DNX_GET_TEST='"$(abspath $(GET_TEST))"'
$(BUILD)/fetch.o: CXXFLAGS += $(if $(ONLINE_TEST),-DNX_ONLINE_TEST='"$(ONLINE_TEST)"')
$(BUILD)/fetch.o: $(GET_TEST) $(ONLINE_TEST) again
.PHONY: again
endif

TEST_BASE := 0x400000
$(BUILD)/%.exe: tests/%.c tests/check.h tests/addr.h Makefile
	@mkdir -p $(BUILD)
	i686-w64-mingw32-gcc -O1 -Wall -Wextra -Wno-infinite-recursion -msse -fno-builtin -fno-omit-frame-pointer -nostdlib \
		-Wl,--image-base,$(TEST_BASE),--disable-dynamicbase,-e,_start -o $@ $(filter-out %.h Makefile,$^) -lkernel32 -lwinmm

$(BUILD)/throw.o: tests/throw.cpp Makefile
	clang --target=i686-pc-windows-msvc -std=c++17 -O1 -fcxx-exceptions -fexceptions -Wall -Wextra -c $< -o $@
	i686-w64-mingw32-objcopy -R .sxdata $@

$(BUILD)/runtime.exe: TEST_BASE := 0x10000000
$(BUILD)/runtime.exe: $(BUILD)/throw.o

TESTS := $(BUILD)/seh.exe $(BUILD)/kernel.exe $(BUILD)/close.exe $(BUILD)/files.exe $(BUILD)/load.exe $(BUILD)/fence.exe
ifneq ($(and $(GAME),$(shell command -v clang)),)
TESTS += $(BUILD)/runtime.exe
endif

$(BUILD)/dll.exe: tests/dll.c tests/part.c tests/part.def Makefile
	i686-w64-mingw32-gcc -O1 -Wall -Wextra -shared -static-libgcc -Wl,--image-base,0x400000 -o $(BUILD)/part.dll tests/part.c tests/part.def -lws2_32
	cp $(BUILD)/part.dll $(BUILD)/part2.dll
	i686-w64-mingw32-gcc -O1 -Wall -Wextra -nostdlib -Wl,--image-base,0x400000,--disable-dynamicbase,-e,_start -o $@ tests/dll.c -lkernel32

$(BUILD)/get.dll: tests/get.c tests/check.h tests/server.h ../src/get/nx_fetch.h Makefile
	i686-w64-mingw32-gcc -O1 -Wall -Wextra -shared -msse -fno-builtin -fno-omit-frame-pointer -nostdlib -Wl,-e,_start@12 -o $@ $< -lkernel32

$(BUILD)/sound.exe: tests/sound.c tests/sound.def tests/planted.c Makefile
	i686-w64-mingw32-dlltool -d tests/sound.def -l $(BUILD)/libsound.a
	i686-w64-mingw32-gcc -O1 -Wall -Wextra -nostdlib -Wl,--image-base,0x400000,--disable-dynamicbase,-e,_start -o $@ tests/sound.c $(BUILD)/libsound.a -lkernel32
	gcc -m32 -shared -fPIC -o $(BUILD)/planted.so tests/planted.c

$(BUILD)/damage: tests/damage.c
	@mkdir -p $(BUILD)
	gcc -O1 -Wall -Wextra -o $@ $<

$(BUILD)/links: tests/links.cpp src/fence.cpp src/foehn.h $(BUILD)/calls64.o Makefile
	@mkdir -p $(BUILD)
	$(CXX) $(CXXFLAGS) -c $< -o $@.o
	gcc -m32 -no-pie -o $@ $@.o $(BUILD)/calls64.o -lpthread

GET_OBJS := $(BUILD)/fetch-test.o $(BUILD)/signin-test.o $(BUILD)/steam-test.o $(BUILD)/get.o
$(BUILD)/steam-test.o: src/steam.cpp tests/get.h $(STEAM_HDR) $(wildcard src/*.h) Makefile
	$(CXX) $(CXXFLAGS) -DNX_ONLINE_TEST='"$(abspath tests/get.h)"' -c $< -o $@

PRETEND := ../tests/steam
$(BUILD)/router: $(PRETEND)/router.c $(PRETEND)/wire.h Makefile
	@mkdir -p $(BUILD)
	gcc -O1 -Wall -Wextra -o $@ $<

$(BUILD)/steamclient.so: $(PRETEND)/steamclient.cpp $(PRETEND)/steam.c $(PRETEND)/pretend.h $(PRETEND)/wire.h ../src/net/steam_types.h Makefile
	@mkdir -p $(BUILD)
	gcc -m32 -O1 -Wall -Wextra -fPIC -fvisibility=hidden -c $(PRETEND)/steam.c -o $@.o
	g++ -m32 -std=c++17 -O1 -Wall -Wextra -nostdinc++ -fPIC -fvisibility=hidden -fno-exceptions -fno-rtti -fno-threadsafe-statics -shared -nostdlib++ -o $@ $< $@.o -lpthread

STEAM_TEST := tests/steam.cpp src/steam.cpp src/fence.cpp tests/get.h $(STEAM_HDR) $(wildcard src/*.h) $(BUILD)/calls64.o $(BUILD)/fetch-test.o $(BUILD)/get.o Makefile
STEAM_TEST_FLAGS := $(filter-out -mincoming-stack-boundary=2,$(CXXFLAGS)) -D_GNU_SOURCE -DNX_ONLINE_TEST='"$(abspath tests/get.h)"'
$(BUILD)/steam: $(STEAM_TEST)
	$(CXX) $(STEAM_TEST_FLAGS) -no-pie -nostdlib++ -o $@ tests/steam.cpp src/fence.cpp $(BUILD)/calls64.o $(BUILD)/fetch-test.o $(BUILD)/get.o -ldl -lpthread

$(BUILD)/steam-strict: $(STEAM_TEST)
	$(CXX) $(STEAM_TEST_FLAGS) -no-pie -nostdlib++ -fsanitize=address,undefined -fno-sanitize-recover=all -o $@ tests/steam.cpp src/fence.cpp $(BUILD)/calls64.o $(BUILD)/fetch-test.o $(BUILD)/get.o -ldl -lpthread

$(BUILD)/signin-test.o: src/signin.cpp tests/get.h $(SIGNIN_HDR) $(wildcard src/*.h) Makefile
	$(CXX) $(CXXFLAGS) -DNX_ONLINE_TEST='"$(abspath tests/get.h)"' -c $< -o $@

$(BUILD)/fetch-test.o: src/fetch.cpp tests/get.h $(FETCH_HDR) $(wildcard src/*.h) Makefile
	$(CXX) $(CXXFLAGS) -DNX_GET_TEST='"$(abspath tests/get.h)"' -DNX_ONLINE_TEST='"$(abspath tests/get.h)"' -c $< -o $@

$(BUILD)/get.o: tests/get.cpp tests/get.h Makefile
	$(CXX) $(CXXFLAGS) -c $< -o $@

$(BUILD)/fetch: tests/fetch.cpp tests/server.h tests/get.h $(FETCH_HDR) src/foehn.h $(GET_OBJS) $(BUILD)/fence.o $(BUILD)/calls64.o Makefile
	$(CXX) $(CXXFLAGS) -D_GNU_SOURCE -c $< -o $(BUILD)/fetch-main.o
	gcc -m32 -no-pie -o $@ $(BUILD)/fetch-main.o $(GET_OBJS) $(BUILD)/fence.o $(BUILD)/calls64.o -lpthread

$(BUILD)/signin: tests/signin.cpp ../src/online/nx_signin.h src/foehn.h $(GET_OBJS) $(BUILD)/fence.o $(BUILD)/calls64.o Makefile
	$(CXX) $(CXXFLAGS) -D_GNU_SOURCE -c $< -o $(BUILD)/signin-main.o
	gcc -m32 -no-pie -o $@ $(BUILD)/signin-main.o $(GET_OBJS) $(BUILD)/fence.o $(BUILD)/calls64.o -lpthread

$(BUILD)/opener: tests/opener.c Makefile
	@mkdir -p $(BUILD)
	gcc -O1 -Wall -Wextra -o $@ $<

$(BUILD)/foehn-get: $(GET_OBJS) $(OBJS)
	gcc -m32 -no-pie -Wl,-Ttext-segment=0x24000000 -o $@ $(GET_OBJS) $(filter-out $(BUILD)/fetch.o $(BUILD)/signin.o $(BUILD)/steam.o,$(OBJS)) -ldl -lpthread -lm

$(BUILD)/server: tests/server.c tests/server.h
	@mkdir -p $(BUILD)
	gcc -O2 -Wall -Wextra -Wno-implicit-fallthrough -D_GNU_SOURCE -o $@ $<

$(BUILD)/curl: tests/curl.c Makefile
	gcc -O1 -Wall -Wextra -no-pie -DSECRET='"$(abspath $(BUILD))/curl-secret.txt"' -o $@ $<

$(BUILD)/beneath: tests/beneath.cpp $(BUILD)/beneath.o
	$(CXX) $(CXXFLAGS) -c $< -o $@-test.o
	gcc -m32 -no-pie -o $@ $@-test.o $(BUILD)/beneath.o

$(BUILD)/foehn-test: tests/drive.cpp tests/route.inc tests/keys.inc $(OBJS) $(if $(GET_TEST),$(BUILD)/opener)
	$(CXX) $(CXXFLAGS) -c $< -o $(BUILD)/drive.o
	gcc -m32 -no-pie -Wl,-Ttext-segment=0x24000000 -o $@ $(BUILD)/drive.o $(OBJS) -ldl -lpthread -lm

$(BUILD)/wave: tests/wave.cpp
	@mkdir -p $(BUILD)
	$(CXX) -std=c++17 -O3 -Wall -Wextra -o $@ $<

$(BUILD)/frames: tests/frames.cpp
	@mkdir -p $(BUILD)
	$(CXX) -std=c++17 -O2 -Wall -Wextra -o $@ $< -lX11 -lXdamage

PROTOCOLS := xdg=stable/xdg-shell/xdg-shell dmabuf=stable/linux-dmabuf/linux-dmabuf-v1 \
	relative=unstable/relative-pointer/relative-pointer-unstable-v1 constraints=unstable/pointer-constraints/pointer-constraints-unstable-v1 \
	decoration=unstable/xdg-decoration/xdg-decoration-unstable-v1
$(BUILD)/wayland: tests/wayland.c
	@mkdir -p $(BUILD)/protocols
	for p in $(PROTOCOLS); do \
		xml=$$(pkg-config --variable=pkgdatadir wayland-protocols)/$${p#*=}.xml; \
		wayland-scanner server-header $$xml $(BUILD)/protocols/$${p%%=*}.h && wayland-scanner private-code $$xml $(BUILD)/protocols/$${p%%=*}.c || exit 1; \
	done
	gcc -O2 -Wall -I$(BUILD)/protocols $$(pkg-config --cflags libdrm wayland-server xkbcommon) -o $@ $< $(BUILD)/protocols/*.c $$(pkg-config --libs wayland-server xkbcommon)

measure: $(BUILD)/foehn $(BUILD)/frames
	tools/measure "$(GAME)"

.PHONY: clean controls measure playthrough soak sound test
clean:
	rm -rf $(BUILD)

soak: $(BUILD)/foehn
	tools/soak "$(GAME)"

sound: $(BUILD)/foehn $(BUILD)/wave
	tools/sound "$(GAME)" "$(or $(SECS),60)" "$(MUSIC)"

controls: $(BUILD)/foehn-test
	tools/controls "$(GAME)"

playthrough: $(BUILD)/foehn-test $(BUILD)/wave
	tools/playthrough "$(GAME)"

test: $(BUILD)/foehn $(TESTS) $(BUILD)/dll.exe $(BUILD)/sound.exe $(BUILD)/damage $(BUILD)/links $(BUILD)/beneath $(BUILD)/fetch $(BUILD)/signin $(BUILD)/steam $(BUILD)/steam-strict $(BUILD)/router $(BUILD)/steamclient.so $(BUILD)/opener $(BUILD)/foehn-get $(BUILD)/server $(BUILD)/curl $(BUILD)/get.dll
	tests/run "$(GAME)"
