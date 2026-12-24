DATA_INC := -Isrc/gamedata -Isrc/campaign -Isrc/vfs
DATA_SRC := src/campaign/campaign.c
DATA_HDR := $(wildcard src/gamedata/*.h src/campaign/*.h) src/vfs/nx_vfs.h
DATA_TEST := tests/data/test_data.c
DATA_WIN32_OBJ := $(BUILD)/win32/data/campaign/campaign.o
DATA_WIN32_LIB := $(BUILD)/win32/data/libnxdata.a

.SECONDEXPANSION:

$(BUILD)/data/data_test: $(DATA_SRC) $(DATA_HDR) $(DATA_TEST) mk/data.mk $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) $(DATA_INC) -o $@ $(DATA_SRC) $(DATA_TEST) $(RUST_NATIVE_LDLIBS)

$(DATA_WIN32_OBJ): $(DATA_SRC) $(DATA_HDR) mk/data.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) $(DATA_INC) -c -o $@ $<

$(DATA_WIN32_LIB): $(DATA_WIN32_OBJ) mk/data.mk $$(RUST_WIN32_LIB)
	printf '%s\n' 'create $@' 'addmod $(DATA_WIN32_OBJ)' 'addlib $(RUST_WIN32_LIB)' 'save' 'end' | $(WIN32_AR) -M

$(BUILD)/win32/data/data_test.exe: $(DATA_WIN32_LIB) $(DATA_HDR) $(DATA_TEST) mk/data.mk
	$(WIN32_CC) $(CFLAGS_WIN32) $(DATA_INC) -static -o $@ $(DATA_TEST) $(DATA_WIN32_LIB) $(RUST_WIN32_LDLIBS)

.PHONY: test-data win32-data
test-data: $(BUILD)/data/data_test
	$(BUILD)/data/data_test

win32-data: $(BUILD)/win32/data/data_test.exe

TEST_TARGETS += test-data
WIN32_TARGETS += $(BUILD)/win32/data/data_test.exe
