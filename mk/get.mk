GET_SRC := $(wildcard src/get/*.c)
GET_HDR := $(wildcard src/get/*.h)
GET_WIN32 := $(patsubst src/get/%.c,$(BUILD)/win32/get/%.o,$(GET_SRC))
GET_TEST_WIN32 := $(patsubst src/get/%.c,$(BUILD)/get-test/%.o,$(GET_SRC))
GET_TEST_KEY := $(abspath $(BUILD))/get-test/nx_get_test.h

$(BUILD)/win32/get/%.o: src/get/%.c $(GET_HDR) VERSION mk/get.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) -c -o $@ $<

$(BUILD)/get-test/%.o: src/get/%.c $(GET_HDR) VERSION mk/get.mk $(GET_TEST_KEY)
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) -DNX_GET_TEST='"$(GET_TEST_KEY)"' -c -o $@ $<

ifneq ($(GET_TEST),)
.PHONY: get-test-key
$(GET_TEST_KEY): get-test-key
	@mkdir -p $(dir $@)
	@cmp -s $(GET_TEST) $@ || cp $(GET_TEST) $@
endif

$(BUILD)/get/test_job: tests/get/test_job.c src/get/job.c $(GET_HDR) mk/get.mk
	@mkdir -p $(dir $@)
	$(CC) $(filter-out -fsanitize=%,$(CFLAGS_NATIVE)) -fsanitize=thread,undefined -DNX_GET_TEST='"$(CURDIR)/tests/get/keys.h"' \
		-Wl,--wrap=time -o $@ tests/get/test_job.c src/get/job.c -lpthread

$(BUILD)/get/test_update: OWN_VERSION := 1.1.0
$(BUILD)/get/test_update_beta: OWN_VERSION := 1.2.0-beta.1
$(BUILD)/get/test_update $(BUILD)/get/test_update_beta: tests/get/test_update.c src/get/job.c src/get/update.c $(GET_HDR) mk/get.mk
	@mkdir -p $(dir $@)
	$(CC) $(filter-out -fsanitize=% -DNX_VERSION=%,$(CFLAGS_NATIVE)) -DNX_VERSION='"$(OWN_VERSION)"' -fsanitize=thread,undefined -DNX_GET_TEST='"$(CURDIR)/tests/get/keys.h"' \
		-Wl,--wrap=time -o $@ tests/get/test_update.c src/get/job.c -lpthread

.PHONY: test-get
test-get: $(BUILD)/get/test_job $(BUILD)/get/test_update $(BUILD)/get/test_update_beta
	setarch -R $(BUILD)/get/test_job
	setarch -R $(BUILD)/get/test_update
	setarch -R $(BUILD)/get/test_update alone
	setarch -R $(BUILD)/get/test_update betas
	setarch -R $(BUILD)/get/test_update_beta betas
TEST_TARGETS += test-get
