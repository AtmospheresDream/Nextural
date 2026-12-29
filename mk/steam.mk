STEAM_WIRE := tests/steam/wire.h tests/steam/pretend.h src/net/steam_types.h mk/steam.mk

$(BUILD)/steam/router: tests/steam/router.c $(STEAM_WIRE)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -o $@ $<

$(BUILD)/steam/test_pretend: tests/steam/test_pretend.c tests/steam/steam.c $(STEAM_WIRE)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -o $@ tests/steam/test_pretend.c tests/steam/steam.c -lpthread

$(BUILD)/win32/steam/steam_api.dll: tests/steam/steam_api.c tests/steam/steam.c tests/steam/steam_api.def src/net/steam.h $(STEAM_WIRE)
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) $(LDFLAGS_WIN32) -shared -static-libgcc -o $@ $(filter %.c %.def,$^) -lws2_32

.PHONY: test-steam
test-steam: $(BUILD)/steam/router $(BUILD)/steam/test_pretend
	nice -n 10 $(BUILD)/steam/test_pretend $(BUILD)/steam/router

TEST_TARGETS += test-steam
WIN32_TARGETS += $(BUILD)/win32/steam/steam_api.dll

$(BUILD)/win32/steam/wsteam_orig.dll: tests/steam/orig.c src/loader/wsteam.def $(BUILD)/win32/steam/steam_api.dll
	$(WIN32_CC) $(CFLAGS_WIN32) $(LDFLAGS_WIN32) -shared -static-libgcc -o $@ $^

$(BUILD)/win32/steam/test_way.exe: tests/steam/test_way.c $(BUILD)/win32/net/steam_way.o src/net/nx_steam.h src/net/steam_types.h mk/steam.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) $(LDFLAGS_WIN32) -static-libgcc -o $@ $(filter %.c %.o,$^)

.PHONY: test-steam-wine
test-loader-wine: test-steam-wine
test-steam-wine: $(BUILD)/steam/router $(BUILD)/win32/steam/wsteam_orig.dll $(BUILD)/win32/steam/test_way.exe
	nice -n 10 tests/steam/test_way.sh $(abspath $(BUILD))

WIN32_TARGETS += $(BUILD)/win32/steam/wsteam_orig.dll $(BUILD)/win32/steam/test_way.exe

DUO := $(BUILD)/win32/duo
DUO_NAMES := -Dnx_session_host=duo_host -Dnx_session_code=duo_code -Dnx_session_join=duo_join

$(DUO)/robot.o: tests/coop/robot.c $(wildcard tests/coop/*.h tests/coop/*.inc) $$(LOADER_FEATURE_HEADERS) mk/steam.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_COOP_REC) $(DUO_NAMES) -c -o $@ $<

$(DUO)/duo.o: tests/steam/duo.c $$(LOADER_FEATURE_HEADERS) src/net/nx_steam.h mk/steam.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_COOP_REC) -Isrc/net -c -o $@ $<

$(DUO)/wsteam.dll: $(DUO)/robot.o $(DUO)/duo.o $$(COOP_REC)/wsteam.dll
	$(WIN32_CXX) -shared $(LDFLAGS_LOADER_W32) -o $@ $(DUO)/robot.o $(DUO)/duo.o $(filter-out %/robot.o,$(COOP_REC_OBJ)) \
		$(filter-out $(addprefix $(LOADER_W32)/rel/,mod_coop_text.o mod_testrun.o mod_steps.o),$(LOADER_REL_OBJ)) \
		$(WIN32_OBJS_COMMON) $(GET_WIN32) $(ONLINE_WIN32) $(LOADER_DIR)/wsteam.def $(LOADER_LINK_LIBS)

.PHONY: steam-duo
steam-duo: $(DUO)/wsteam.dll $(BUILD)/steam/router $(BUILD)/win32/steam/wsteam_orig.dll $(BUILD)/coop/compare
