$(BUILD)/online/turnd: tests/online/turnd.c tests/online/relay.inc src/online/nx_way.h src/common/nx_sha256.h $(COMMON_SRC) mk/turn.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -D_GNU_SOURCE -Isrc/online -Isrc/common -o $@ $< $(COMMON_SRC)

$(BUILD)/online/test_turn: tests/online/test_turn.c tests/online/relay.inc src/online/turn.c src/online/offer.c $(ONLINE_HDR) $(NET_HDR) mk/turn.mk $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -Isrc/online -Isrc/net -Isrc/common -Itests/online -o $@ $< $(ONLINE_NATIVE) $(RUST_NATIVE_LDLIBS)

$(BUILD)/online/seek: tests/online/seek.c mk/turn.mk
	@mkdir -p $(dir $@)
	$(CC) $(filter-out -fsanitize=% -O1,$(CFLAGS_NATIVE)) -D_GNU_SOURCE -O2 -o $@ $<

.PHONY: test-turn
test-turn: $(BUILD)/online/test_turn $(BUILD)/online/turnd
	nice -n 10 $(BUILD)/online/test_turn
TEST_TARGETS += test-turn

RELAY_PLAY := $(BUILD)/get-test/relay-play

$(RELAY_PLAY)/robot.o: tests/coop/robot.c $(wildcard tests/coop/*.h tests/coop/*.inc) $$(LOADER_FEATURE_HEADERS) mk/turn.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_COOP_REC) -Dnx_session_host=play_host -Dnx_session_code=play_code -Dnx_session_join=play_join -c -o $@ $<

$(RELAY_PLAY)/play.o: tests/online/relay_play.c $$(LOADER_FEATURE_HEADERS) mk/turn.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_COOP_REC) -Isrc/net -c -o $@ $<

$(RELAY_PLAY)/wsteam.dll: NET_WIN32_OBJS = $(patsubst src/net/%.c,$(BUILD)/win32/net/%.o,$(NET_SRC)) $(ONLINE_TEST_NET)
$(RELAY_PLAY)/wsteam.dll: $(RELAY_PLAY)/robot.o $(RELAY_PLAY)/play.o $$(COOP_REC_OBJ) $$(LOADER_REL_OBJ) $$(WIN32_OBJS_COMMON) \
		$$(GET_TEST_WIN32) $$(ONLINE_TEST_WIN32) $$(ONLINE_TEST_NET) $$(LOADER_LANES) $$(FLOORS_WIN32_LIB)
	$(WIN32_CXX) -shared $(LDFLAGS_LOADER_W32) -o $@ $(RELAY_PLAY)/robot.o $(RELAY_PLAY)/play.o $(filter-out %/robot.o,$(COOP_REC_OBJ)) \
		$(filter-out $(addprefix $(LOADER_W32)/rel/,mod_coop_text.o mod_testrun.o mod_steps.o),$(LOADER_REL_OBJ)) \
		$(WIN32_OBJS_COMMON) $(GET_TEST_WIN32) $(ONLINE_TEST_WIN32) $(LOADER_DIR)/wsteam.def $(LOADER_LINK_LIBS)

.PHONY: relay-play
ifeq ($(GET_TEST),)
relay-play:
	$(MAKE) relay-play GET_TEST=$(CURDIR)/tests/get/keys.h ONLINE_TEST=$(CURDIR)/tests/online/relay_keys.h
else
relay-play: $(RELAY_PLAY)/wsteam.dll $(BUILD)/online/turnd $(BUILD)/coop/compare $(BUILD)/tools/nxmap $(BUILD)/steam/router $(BUILD)/win32/steam/wsteam_orig.dll
	$(MAKE) -C foehn GET_TEST=$(abspath $(GET_TEST)) ONLINE_TEST=$(abspath $(ONLINE_TEST)) build/get-test/foehn
	$(MAKE) -C foehn GET_TEST= build/steamclient.so
endif
