PLACE_SRC := src/get/place.c tests/get/test_place.c
PLACE_DEPS := $(PLACE_SRC) src/get/nx_get.h src/mods/nx_mods.h mk/place.mk $(wildcard tests/get/data/* tests/get/data/open/* tests/get/data/open/refused/*)
PLACE_DATA := tests/get/data
PLACE_RUN = sh tests/get/place.sh $(PLACE_DATA) $(BUILD)/get
PLACE_WIN32_LIBS = -Wl,--start-group $(BUILD)/win32/libnxvfs.a $(RUST_WIN32_LDLIBS) -Wl,--end-group

.SECONDEXPANSION:
$(BUILD)/get/test_place: $(PLACE_DEPS) $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -o $@ $(PLACE_SRC) $(RUST_NATIVE_LDLIBS)

$(BUILD)/win32/get/test_place.exe: $(PLACE_DEPS) $$(BUILD)/win32/libnxvfs.a $$(RUST_WIN32_LIB)
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) -static -Wl,--wrap=nx_vfs_unlinked -o $@ $(PLACE_SRC) $(PLACE_WIN32_LIBS)

$(BUILD)/win32/get/place.dll: $(PLACE_DEPS) $$(BUILD)/win32/libnxvfs.a $$(RUST_WIN32_LIB)
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) -mincoming-stack-boundary=2 -DNX_PLACE_DLL -shared -static -static-libgcc -Wl,--wrap=nx_vfs_unlinked -o $@ $(PLACE_SRC) $(PLACE_WIN32_LIBS)

.PHONY: test-place test-place-wine test-place-foehn
test-place: $(BUILD)/get/test_place
	$(PLACE_RUN) $(BUILD)/get/test_place

test-place-wine: $(BUILD)/win32/get/test_place.exe
	$(subst $(abspath $(BUILD))/wineprefix,$(abspath $(BUILD))/get/wineprefix,$(VFS_WINE_ENV)) \
		$(PLACE_RUN) timeout 600 nice -n 10 $(WINE) $(BUILD)/win32/get/test_place.exe

test-place-foehn: $(BUILD)/win32/get/place.dll $(BUILD)/get/test_place
	sh tests/get/foehn.sh $^ $(BUILD)/get

TEST_TARGETS += test-place
WIN32_TARGETS += $(BUILD)/win32/get/test_place.exe
