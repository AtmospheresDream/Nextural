CC := gcc
WIN32_CC ?= i686-w64-mingw32-gcc
WIN32_AR ?= i686-w64-mingw32-ar
WINE ?= wine

BUILD := build
VFS_SRC := src/vfs/path.c src/vfs/index.c
VFS_HDR := src/vfs/nx_vfs.h src/vfs/vfs_int.h
VFS_TEST := tests/vfs/test_vfs.c

WARN := -Wall -Wextra -Wpedantic -Wshadow -Wconversion -Wno-sign-conversion -Werror
CFLAGS_NATIVE := -std=c99 -D_XOPEN_SOURCE=700 $(WARN) -O1 -g \
	-fsanitize=address,undefined -fno-omit-frame-pointer -fno-sanitize-recover=all
CFLAGS_WIN32 := -std=c99 -D_WIN32_WINNT=0x0601 -DWIN32_LEAN_AND_MEAN $(WARN) -O2 \
	-fno-strict-aliasing

.PHONY: all test win32 test-wine clean

all: test win32

$(BUILD)/vfs_test: $(VFS_SRC) src/vfs/fs_posix.c $(VFS_HDR) $(VFS_TEST)
	@mkdir -p $(BUILD)
	$(CC) $(CFLAGS_NATIVE) -Isrc/vfs -o $@ $(VFS_SRC) src/vfs/fs_posix.c $(VFS_TEST)

test: $(BUILD)/vfs_test
	rm -rf $(BUILD)/vfs-fixture
	$(BUILD)/vfs_test $(BUILD)/vfs-fixture

$(BUILD)/win32/%.o: src/vfs/%.c $(VFS_HDR)
	@mkdir -p $(BUILD)/win32
	$(WIN32_CC) $(CFLAGS_WIN32) -Isrc/vfs -c -o $@ $<

$(BUILD)/win32/libnxvfs.a: $(BUILD)/win32/path.o $(BUILD)/win32/index.o $(BUILD)/win32/fs_win32.o
	rm -f $@
	$(WIN32_AR) rcs $@ $^

$(BUILD)/win32/vfs_test.exe: $(BUILD)/win32/libnxvfs.a $(VFS_TEST)
	$(WIN32_CC) $(CFLAGS_WIN32) -Isrc/vfs -static -o $@ $(VFS_TEST) $(BUILD)/win32/libnxvfs.a

win32: $(BUILD)/win32/libnxvfs.a $(BUILD)/win32/vfs_test.exe

test-wine: $(BUILD)/vfs_test $(BUILD)/win32/vfs_test.exe
	rm -rf $(BUILD)/wine-fixture
	$(BUILD)/vfs_test --keep $(BUILD)/wine-fixture
	env -u SESSION_MANAGER -u DESKTOP_AUTOSTART_ID -u DISPLAY -u WAYLAND_DISPLAY \
		WINEPREFIX=$(abspath $(BUILD)/wineprefix) WINEDEBUG=-all \
		WINEDLLOVERRIDES="mscoree,mshtml=" \
		timeout 300 nice -n 10 $(WINE) $(BUILD)/win32/vfs_test.exe \
		Z:$(abspath $(BUILD)/wine-fixture); \
	status=$$?; \
	rm -rf $(BUILD)/wineprefix $(BUILD)/wine-fixture; \
	exit $$status

clean:
	rm -rf $(BUILD)
