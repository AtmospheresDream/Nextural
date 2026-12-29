COMMON_SRC := src/common/sha256.c

$(BUILD)/sha256_test: $(COMMON_SRC) src/common/nx_sha256.h tests/common/test_sha256.c
	@mkdir -p $(BUILD)
	$(CC) $(CFLAGS_NATIVE) -Isrc/common -o $@ $(COMMON_SRC) tests/common/test_sha256.c

test-common: $(BUILD)/sha256_test
	$(BUILD)/sha256_test

$(BUILD)/win32/common/%.o: src/common/%.c src/common/nx_sha256.h
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) -Isrc/common -c -o $@ $<

TEST_TARGETS += test-common
WIN32_OBJS_COMMON := $(BUILD)/win32/common/sha256.o

$(BUILD)/hand_test: src/common/nx_hand.h tests/common/test_hand.c
	@mkdir -p $(BUILD)
	$(CC) $(CFLAGS_NATIVE) -Isrc/common -o $@ tests/common/test_hand.c -lm

.PHONY: test-hand
test-common: test-hand
test-hand: $(BUILD)/hand_test
	$(BUILD)/hand_test
