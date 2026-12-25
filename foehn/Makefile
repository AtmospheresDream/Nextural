CXX := g++
BUILD := build
CXXFLAGS := -m32 -std=gnu++17 -O1 -g -fno-pie -nostdinc++ -fno-exceptions -fno-rtti -fno-threadsafe-statics -mincoming-stack-boundary=2 \
	-fno-strict-aliasing -D_FILE_OFFSET_BITS=64 -Wall -Wextra -idirafter /usr/include/x86_64-linux-gnu
OLDER_LIBC := $(foreach f,sscanf strtol strtoul strtoull,--redefine-sym __isoc23_$f=$f)
OBJS := $(patsubst src/%.cpp,$(BUILD)/%.o,$(wildcard src/*.cpp))

$(BUILD)/foehn: $(OBJS)
	gcc -m32 -no-pie -Wl,-Ttext-segment=0x24000000 -o $@ $(OBJS) -ldl -lpthread -lm

$(BUILD)/%.o: src/%.cpp $(wildcard src/*.h) $(wildcard src/*.inc) Makefile
	@mkdir -p $(BUILD)
	$(CXX) $(CXXFLAGS) -c $< -o $@
	objcopy $(OLDER_LIBC) $@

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

$(BUILD)/sound.exe: tests/sound.c tests/sound.def tests/planted.c Makefile
	i686-w64-mingw32-dlltool -d tests/sound.def -l $(BUILD)/libsound.a
	i686-w64-mingw32-gcc -O1 -Wall -Wextra -nostdlib -Wl,--image-base,0x400000,--disable-dynamicbase,-e,_start -o $@ tests/sound.c $(BUILD)/libsound.a -lkernel32
	gcc -m32 -shared -fPIC -o $(BUILD)/planted.so tests/planted.c

$(BUILD)/damage: tests/damage.c
	@mkdir -p $(BUILD)
	gcc -O1 -Wall -Wextra -o $@ $<

$(BUILD)/links: tests/links.cpp src/fence.cpp src/foehn.h Makefile
	@mkdir -p $(BUILD)
	$(CXX) $(CXXFLAGS) -c $< -o $@.o
	gcc -m32 -no-pie -o $@ $@.o -lpthread

$(BUILD)/beneath: tests/beneath.cpp $(BUILD)/beneath.o
	$(CXX) $(CXXFLAGS) -c $< -o $@-test.o
	gcc -m32 -no-pie -o $@ $@-test.o $(BUILD)/beneath.o

$(BUILD)/foehn-test: tests/drive.cpp tests/route.inc $(OBJS)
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

test: $(BUILD)/foehn $(TESTS) $(BUILD)/dll.exe $(BUILD)/sound.exe $(BUILD)/damage $(BUILD)/links $(BUILD)/beneath
	tests/run "$(GAME)"
