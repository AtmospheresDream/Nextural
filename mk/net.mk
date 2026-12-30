NET_SRC := src/net/wire.c src/net/registry.c src/net/session.c src/net/upload.c src/net/reader.c src/net/bans.c src/net/steam.c src/net/steam_way.c src/net/lines.c src/net/sync.c
NET_HDR := src/net/nx_net.h src/net/net_int.h src/net/net_decode.h src/net/steam.h src/net/nx_steam.h src/net/steam_types.h src/common/nx_sha256.h
NET_TEST_HDR := $(NET_HDR) tests/net/harness.h
NET_COOP := src/loader/mod_coop_wire.c src/loader/mod_coop_wire.h src/loader/mod_coop.h
NET_FUZZ_ITERS ?= 200000
NET_FUZZ_SEED ?= 1
NET_WIN32_LDLIBS = -lws2_32 -lbcrypt $(RUST_WIN32_LDLIBS)

.SECONDEXPANSION:

$(BUILD)/net/net_test: $(NET_SRC) src/net/sock_posix.c $(COMMON_SRC) $(NET_TEST_HDR) tests/net/test_net.c mk/net.mk \
		$(NET_COOP) src/loader/mod_coop_breakables.h $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -Isrc/net -Isrc/common -Itests/net -o $@ \
		$(NET_SRC) src/net/sock_posix.c $(COMMON_SRC) src/loader/mod_coop_wire.c tests/net/test_net.c $(RUST_NATIVE_LDLIBS)

$(BUILD)/net/net_fuzz: $(NET_SRC) src/net/sock_posix.c $(COMMON_SRC) $(NET_TEST_HDR) $(NET_COOP) tests/net/fuzz_net.c mk/net.mk $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -Isrc/net -Isrc/common -Itests/net -o $@ \
		$(NET_SRC) src/net/sock_posix.c $(COMMON_SRC) src/loader/mod_coop_wire.c tests/net/fuzz_net.c $(RUST_NATIVE_LDLIBS)

$(BUILD)/net/net_lines: $(NET_SRC) src/net/sock_posix.c $(COMMON_SRC) $(NET_TEST_HDR) tests/net/test_lines.c mk/net.mk $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -Isrc/net -Isrc/common -Itests/net -o $@ \
		$(NET_SRC) src/net/sock_posix.c $(COMMON_SRC) tests/net/test_lines.c $(RUST_NATIVE_LDLIBS)

test-net: $(BUILD)/net/net_test $(BUILD)/net/net_fuzz $(BUILD)/net/net_lines
	nice -n 10 $(BUILD)/net/net_lines
	nice -n 10 $(BUILD)/net/net_test $(NET_TEST_ARGS)
	nice -n 10 $(BUILD)/net/net_fuzz $(NET_FUZZ_ITERS) $(NET_FUZZ_SEED)

NET_WIN32_OBJS := $(patsubst src/net/%.c,$(BUILD)/win32/net/%.o,$(NET_SRC) src/net/sock_win32.c)

$(BUILD)/win32/net/%.o: src/net/%.c $(NET_HDR)
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) -Isrc/net -Isrc/common -c -o $@ $<

$(BUILD)/win32/net/libnxnet.a: $(NET_WIN32_OBJS) mk/net.mk $$(RUST_WIN32_LIB)
	rm -f $@
	printf "%s\n" "create $@" $(foreach obj,$(filter %.o,$^),"addmod $(obj)") "addlib $(RUST_WIN32_LIB)" "save" "end" | $(WIN32_AR) -M

test-net-decoders: $(BUILD)/net/net_test
	nice -n 10 $(BUILD)/net/net_test --decoders-only

$(BUILD)/win32/net/net_link.exe: tests/net/win32_link.c $(BUILD)/win32/net/libnxnet.a $(WIN32_OBJS_COMMON) mk/net.mk
	$(WIN32_CC) $(CFLAGS_WIN32) -Isrc/net -Isrc/common -o $@ tests/net/win32_link.c $(BUILD)/win32/net/libnxnet.a $(WIN32_OBJS_COMMON) $(NET_WIN32_LDLIBS)

test-loader-wine: test-net-wine
test-net-wine: $(BUILD)/win32/net/net_link.exe
	mkdir -p $(BUILD)/net-wine && cd $(BUILD)/net-wine && env -u SESSION_MANAGER -u DESKTOP_AUTOSTART_ID -u DISPLAY \
	    -u WAYLAND_DISPLAY LC_ALL=C.UTF-8 WINEDEBUG=-all WINEPREFIX=$(abspath $(BUILD)/net-wine/prefix) \
	    WINEDLLOVERRIDES="mscoree,mshtml=" timeout 300 nice -n 10 $(WINE) $(abspath $<)

.PHONY: test-net-decoders test-net-wine

TEST_TARGETS += test-net
WIN32_TARGETS += $(BUILD)/win32/net/libnxnet.a $(BUILD)/win32/net/net_link.exe
