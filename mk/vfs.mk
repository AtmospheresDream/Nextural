VFS_SRC := src/vfs/index.c
VFS_HDR := src/vfs/nx_vfs.h src/vfs/vfs_int.h
VFS_TEST := tests/vfs/test_vfs.c

$(BUILD)/vfs_test: $(VFS_SRC) src/vfs/fs_posix.c $(VFS_HDR) $(VFS_TEST) $(RUST_NATIVE_LIB)
	@mkdir -p $(BUILD)
	$(CC) $(CFLAGS_NATIVE) -Isrc/vfs -Wl,--wrap=strncmp -o $@ $(VFS_SRC) src/vfs/fs_posix.c $(VFS_TEST) $(RUST_NATIVE_LDLIBS)

test-vfs: $(BUILD)/vfs_test
	rm -rf $(BUILD)/vfs-fixture
	$(BUILD)/vfs_test $(BUILD)/vfs-fixture

$(BUILD)/win32/%.o: src/vfs/%.c $(VFS_HDR)
	@mkdir -p $(BUILD)/win32
	$(WIN32_CC) $(CFLAGS_WIN32) -Isrc/vfs -c -o $@ $<

$(BUILD)/win32/libnxvfs.a: $(BUILD)/win32/index.o $(BUILD)/win32/fs_win32.o mk/vfs.mk | $(RUST_WIN32_LIB)
	rm -f $@
	$(WIN32_AR) rcs $@ $(filter %.o,$^)

$(BUILD)/win32/vfs_test.exe: $(BUILD)/win32/libnxvfs.a $(VFS_TEST) $(RUST_WIN32_LIB)
	$(WIN32_CC) $(CFLAGS_WIN32) -Isrc/vfs -static -o $@ $(VFS_TEST) $(BUILD)/win32/libnxvfs.a $(RUST_WIN32_LDLIBS)

VFS_WINESERVER = $(wildcard $(dir $(WINE))wineserver)
VFS_WINESERVER_WAIT = $(firstword $(VFS_WINESERVER) $(wildcard \
	/usr/lib/x86_64-linux-gnu/wine/wineserver /usr/lib/wine/wineserver \
	/usr/libexec/wine/wineserver /usr/bin/wineserver))
VFS_WINE_ENV = env -u SESSION_MANAGER -u DESKTOP_AUTOSTART_ID -u DISPLAY -u WAYLAND_DISPLAY \
	WINEPREFIX=$(abspath $(BUILD)/wineprefix) WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml=" \
	$(if $(VFS_WINESERVER),WINESERVER=$(abspath $(VFS_WINESERVER)))

test-wine: $(BUILD)/vfs_test $(BUILD)/win32/vfs_test.exe
	rm -rf $(BUILD)/wineprefix $(BUILD)/wine-fixture
	$(BUILD)/vfs_test --keep $(BUILD)/wine-fixture
	$(VFS_WINE_ENV) timeout 300 nice -n 10 $(WINE) $(BUILD)/win32/vfs_test.exe \
		Z:$(abspath $(BUILD)/wine-fixture); \
	status=$$?; \
	$(if $(VFS_WINESERVER_WAIT),$(VFS_WINE_ENV) timeout 60 nice -n 10 $(VFS_WINESERVER_WAIT) -w;) \
	rm -rf $(BUILD)/wineprefix $(BUILD)/wine-fixture; \
	exit $$status

.PHONY: test-wine
TEST_TARGETS += test-vfs
WIN32_TARGETS += $(BUILD)/win32/libnxvfs.a $(BUILD)/win32/vfs_test.exe
