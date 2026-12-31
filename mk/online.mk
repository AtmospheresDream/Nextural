ONLINE_HDR := $(wildcard src/online/*.h)
ONLINE_WAY := src/online/code.c src/online/offer.c src/online/way.c src/online/turn.c
ONLINE_NATIVE := $(ONLINE_WAY) $(NET_SRC) src/net/sock_posix.c $(COMMON_SRC)
ONLINE_SEEDS ?= 1000
ONLINE_LIVE := src/online/call.c src/online/online.c src/online/signin.c
ONLINE_LIB := $(filter-out $(ONLINE_LIVE),$(wildcard src/online/*.c))
ONLINE_LIB_WIN32 := $(patsubst src/online/%.c,$(BUILD)/win32/online/%.o,$(ONLINE_LIB))
ONLINE_WIN32 := $(patsubst src/online/%.c,$(BUILD)/win32/online/%.o,$(wildcard src/online/*.c))
ONLINE_TEST_WIN32 := $(patsubst src/online/%.c,$(BUILD)/get-test/online/%.o,$(wildcard src/online/*.c))
ONLINE_TEST_KEY := $(abspath $(BUILD))/get-test/nx_online_test.h
ONLINE_TEST ?= $(dir $(GET_TEST))nx_online_test.h

$(BUILD)/win32/online/%.o: src/online/%.c $(ONLINE_HDR) $(wildcard src/get/*.h) $(NET_HDR) mk/online.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) -Isrc/net -c -o $@ $<

$(BUILD)/get-test/online/%.o: src/online/%.c $(ONLINE_HDR) $(wildcard src/get/*.h) $(NET_HDR) mk/online.mk $(ONLINE_TEST_KEY)
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) -Isrc/net -DNX_ONLINE_TEST='"$(ONLINE_TEST_KEY)"' -c -o $@ $<

ONLINE_TEST_NET := $(BUILD)/get-test/net/sock_win32.o
$(ONLINE_TEST_NET): src/net/sock_win32.c $(NET_HDR) mk/online.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) -DNX_ONLINE_TEST -c -o $@ $<

ifneq ($(GET_TEST),)
.PHONY: online-test-key
$(ONLINE_TEST_KEY): online-test-key
	@mkdir -p $(dir $@)
	@cmp -s $(ONLINE_TEST) $@ || cp $(ONLINE_TEST) $@
endif

$(BUILD)/online/%: tests/online/%.c tests/online/vectors.h $(ONLINE_HDR) $(ONLINE_NATIVE) $(NET_HDR) mk/online.mk $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -Isrc/online -Isrc/net -Isrc/common -Itests/online -o $@ $< $(ONLINE_NATIVE) $(RUST_NATIVE_LDLIBS)

ONLINE_LINK := src/online/proof.c src/online/link.c src/net/sock_posix.c $(COMMON_SRC)
$(BUILD)/online/test_link: tests/online/test_link.c tests/online/keys.h tests/online/vectors.h $(ONLINE_HDR) $(ONLINE_LINK) mk/online.mk $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -DNX_ONLINE_TEST='"$(CURDIR)/tests/online/keys.h"' -Isrc/online -Isrc/net -Isrc/common -Itests/online \
		-Wl,--wrap=nx_net_now_ms -o $@ $< $(ONLINE_LINK) $(RUST_NATIVE_LDLIBS)

$(BUILD)/online/test_callback: tests/online/test_callback.c tests/online/keys.h $(ONLINE_HDR) mk/online.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -DNX_ONLINE_TEST='"$(CURDIR)/tests/online/keys.h"' -Isrc/online -o $@ $<

$(BUILD)/online/test_callback.exe: tests/online/test_callback.c tests/online/keys.h $(ONLINE_HDR) mk/online.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) -D__USE_MINGW_ANSI_STDIO=1 -DNX_ONLINE_TEST='"$(CURDIR)/tests/online/keys.h"' -Isrc/online -static -o $@ $< -lws2_32

$(BUILD)/online/test_met: tests/online/test_met.c src/loader/mod_online.c $(LOADER_HDR) $(ONLINE_HDR) $(NET_HDR) mk/online.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -Isrc/loader -Isrc/common -o $@ $< -lm

$(BUILD)/online/test_online: tests/online/test_online.c tests/online/play_keys.h src/online/online.c src/online/proof.c $(ONLINE_HDR) $(ONLINE_NATIVE) $(NET_HDR) mk/online.mk $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(filter-out -fsanitize=%,$(CFLAGS_NATIVE)) -D_GNU_SOURCE -O2 -fsanitize=thread,undefined -DNX_ONLINE_TEST='"$(CURDIR)/tests/online/play_keys.h"' \
		-Isrc/online -Isrc/net -Isrc/common -Itests/online -Wl,--wrap=nxn_sock_open,--wrap=nxn_sock_send,--wrap=time,--wrap=nx_net_now_ms,--wrap=nxo_signed,--wrap=nx_steam_get,--wrap=nx_steam_why -o $@ $< src/online/online.c src/online/proof.c $(ONLINE_NATIVE) $(RUST_NATIVE_LDLIBS) -lpthread

.PHONY: test-online
test-online: $(BUILD)/online/test_formats $(BUILD)/online/test_way $(BUILD)/online/test_link $(BUILD)/online/test_callback $(BUILD)/online/test_met $(BUILD)/online/test_online $(BUILD)/online/turnd
	for part in sessions troubles codes cancels twins days mixed moves floods hidden falls steam kicked two seven; do nice -n 10 setarch -R $(BUILD)/online/test_online $$part & all="$$all $$!"; done; \
	for one in $$all; do wait $$one || exit 1; done
	for part in crowd relay cold single visits visit-relay cancel-visit cancel-relay; do nice -n 10 setarch -R $(BUILD)/online/test_online $$part || exit 1; done
	nice -n 10 $(BUILD)/online/test_link
	nice -n 10 $(BUILD)/online/test_callback
	nice -n 10 $(BUILD)/online/test_met
	nice -n 10 $(BUILD)/online/test_formats
	nice -n 10 $(BUILD)/online/test_way $(ONLINE_SEEDS)
TEST_TARGETS += test-online

$(BUILD)/online/test_call.exe: tests/online/test_call.c tests/online/call_keys.h foehn/tests/server.h src/online/call.c src/get/http.c $(ONLINE_HDR) $(wildcard src/get/*.h) mk/online.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) -D__USE_MINGW_ANSI_STDIO=1 -DNX_ONLINE_TEST='"$(CURDIR)/tests/online/call_keys.h"' -Isrc/online -static -o $@ \
		tests/online/test_call.c src/online/call.c src/get/http.c -lws2_32

.PHONY: test-online-wine
test-online-wine: $(BUILD)/online/test_call.exe $(BUILD)/online/test_callback.exe
	$(MAKE) -C foehn build/server
	$(subst $(abspath $(BUILD))/wineprefix,$(abspath $(BUILD))/online/wineprefix,$(VFS_WINE_ENV)) \
		sh tests/online/call.sh foehn/build/server $(BUILD)/online/port timeout 300 nice -n 10 $(WINE) $(BUILD)/online/test_call.exe
	$(subst $(abspath $(BUILD))/wineprefix,$(abspath $(BUILD))/online/wineprefix,$(VFS_WINE_ENV)) timeout 100 nice -n 10 $(WINE) $(BUILD)/online/test_callback.exe
