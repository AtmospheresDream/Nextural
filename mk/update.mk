UPDATE_TOOL := $(BUILD)/tools/nextural-update
UPDATE_TOOL_SRC := tools/update/nextural-update.c src/get/place.c
UPDATE_TOOL_BUILD = $(CC) -std=c99 -D_XOPEN_SOURCE=700 $(NX_VERSION) $(WARN) $(SDK_TOOL_FLAGS) -s -static -Wl,--gc-sections
UPDATE_TOOL_LIBS := $(RUST_NATIVE_LIB) -lgcc_eh -lm

$(UPDATE_TOOL): $(UPDATE_TOOL_SRC) $(wildcard src/get/*.h) $(RUST_NATIVE_LIB) VERSION mk/update.mk
	@mkdir -p $(dir $@)
	$(UPDATE_TOOL_BUILD) -o $@ $(UPDATE_TOOL_SRC) $(UPDATE_TOOL_LIBS)

$(BUILD)/get-test/nextural-update: $(UPDATE_TOOL_SRC) $(wildcard src/get/*.h) $(RUST_NATIVE_LIB) VERSION mk/update.mk $(GET_TEST_KEY)
	@mkdir -p $(dir $@)
	$(UPDATE_TOOL_BUILD) -DNX_GET_TEST='"$(GET_TEST_KEY)"' -o $@ $(UPDATE_TOOL_SRC) $(UPDATE_TOOL_LIBS)

package-programs: $(UPDATE_TOOL)

.PHONY: test-update-foehn
test-update-foehn: foehn $(RUST_NATIVE_LIB)
	tests/update/test_update.sh $(BUILD)/update-test foehn/build/foehn
