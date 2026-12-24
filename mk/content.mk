CONTENT_HDR := src/content/nx_content.h
CONTENT_TEST := tests/content/test_content.c
CONTENT_WIN32 := $(BUILD)/win32/content/test_content.exe

.SECONDEXPANSION:
$(BUILD)/content/test_content: $(CONTENT_HDR) $(CONTENT_TEST) $$(RUST_NATIVE_LIB) mk/content.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -Isrc/content -Wl,--wrap=malloc -o $@ $(CONTENT_TEST) $(RUST_NATIVE_LDLIBS)

$(CONTENT_WIN32): $(CONTENT_HDR) $(CONTENT_TEST) $$(RUST_WIN32_LIB) mk/content.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) -Isrc/content -static -Wl,--wrap=malloc -o $@ $(CONTENT_TEST) $(RUST_WIN32_LDLIBS)

$(BUILD)/content/check_files: $(CONTENT_HDR) src/vfs/nx_vfs.h tests/content/check_files.c $$(RUST_NATIVE_LIB) mk/content.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -Isrc/content -Isrc/vfs -o $@ tests/content/check_files.c $(RUST_NATIVE_LDLIBS)

check-files: $(BUILD)/content/check_files
	$(BUILD)/content/check_files $(DIRS)

.PHONY: test-content win32-content check-files
test-content: $(BUILD)/content/test_content
	$(BUILD)/content/test_content

win32-content: $(CONTENT_WIN32)

TEST_TARGETS += test-content
WIN32_TARGETS += $(CONTENT_WIN32)
