MODS_SRC := src/mods/platform.c src/mods/conflicts.c src/mods/maps.c
MODS_HDR := src/mods/nx_mods.h src/mods/mods_int.h
MODS_WIN32 := $(patsubst src/mods/%.c,$(BUILD)/win32/mods/%.o,$(MODS_SRC))

.SECONDEXPANSION:
$(BUILD)/mods/test_mods: $(MODS_SRC) $(MODS_HDR) tests/mods/test_mods.c $$(VFS_SRC) $$(VFS_HDR) src/vfs/fs_posix.c src/common/sha256.c src/common/nx_sha256.h $$(RUST_NATIVE_LIB) mk/mods.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -Isrc/mods -o $@ $(MODS_SRC) $(VFS_SRC) src/vfs/fs_posix.c src/common/sha256.c tests/mods/test_mods.c $(RUST_NATIVE_LDLIBS)

.PHONY: test-mods win32-mods
test-mods: $(BUILD)/mods/test_mods
	$(BUILD)/mods/test_mods

$(BUILD)/win32/mods/%.o: src/mods/%.c $(MODS_HDR) src/vfs/nx_vfs.h
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) -Isrc/mods -c -o $@ $<

$(BUILD)/win32/mods/test_mods.exe: tests/mods/test_mods.c $(MODS_HDR) $(MODS_WIN32) $(BUILD)/win32/libnxvfs.a $$(RUST_WIN32_LIB) mk/mods.mk
	$(WIN32_CC) $(CFLAGS_WIN32) -Isrc/mods -static -o $@ $< $(MODS_WIN32) -Wl,--start-group $(BUILD)/win32/libnxvfs.a $(RUST_WIN32_LDLIBS) -Wl,--end-group

win32-mods: $(BUILD)/win32/mods/test_mods.exe

$(BUILD)/win32/mods/menu.dll: tests/mods/menu.c src/loader/menu_model.c $(LOADER_HDR) $(MODS_HDR) $(MODS_WIN32) $(BUILD)/win32/libnxvfs.a $$(RUST_WIN32_LIB) mk/mods.mk
	$(WIN32_CC) $(CFLAGS_LOADER_W32) -shared -static -o $@ $(filter %.c %.o,$^) \
	    -Wl,--start-group $(BUILD)/win32/libnxvfs.a $(RUST_WIN32_LDLIBS) -Wl,--end-group

.PHONY: test-mods-foehn
test-mods-foehn: $(BUILD)/win32/mods/menu.dll
	$(MAKE) -C foehn build/foehn build/load.exe
	sh tests/mods/foehn.sh $< $(BUILD)/win32/mods

TEST_TARGETS += test-mods
WIN32_TARGETS += $(BUILD)/win32/mods/test_mods.exe
