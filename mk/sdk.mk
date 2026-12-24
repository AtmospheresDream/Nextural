SDK_CHECKER := $(BUILD)/sdk/check_mod
SDK_LANE_SRC = $(MODS_SRC) $(CONTENT_SRC) $(DATA_SRC) $(VFS_SRC) src/vfs/fs_posix.c
SDK_HEADERS = $(MODS_HDR) $(CONTENT_HDR) $(DATA_HDR) $(VFS_HDR) $(NXLUAU_HDR)
SDK_LUAU_LIB := $(BUILD)/luau/libluau.a

.SECONDEXPANSION:
$(SDK_CHECKER): tests/sdk/check_mod.c mk/sdk.mk $$(SDK_LANE_SRC) $$(SDK_HEADERS) \
		$(NXLUAU_NATIVE_OBJ) $(SDK_LUAU_LIB) $(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) $(NXLUAU_INC) $(DATA_INC) -Isrc/mods -Isrc/content \
		-o $@ $< $(SDK_LANE_SRC) $(NXLUAU_NATIVE_OBJ) $(SDK_LUAU_LIB) $(RUST_NATIVE_LDLIBS) -lstdc++

.PHONY: test-sdk
test-sdk: $(SDK_CHECKER)
	$(SDK_CHECKER) examples/ember_station examples/horde_coop examples/hello_world examples/bottomless
	@mkdir -p $(BUILD)/sdk/no_such_key/gamedata
	@printf 'format = 1\nid = no_such_key\ntitle = T\nversion = 1.0.0\ngamedata = gamedata/a.gd\n' > $(BUILD)/sdk/no_such_key/mod.txt
	@printf '[gun_shotgun]\ndamage = 3\n' > $(BUILD)/sdk/no_such_key/gamedata/a.gd
	$(SDK_CHECKER) $(BUILD)/sdk/no_such_key 2>&1 | grep -q 'gamedata/a.gd:1: unknown section, the game has only those'
	@mkdir -p $(BUILD)/sdk/half_a_map/maps/map_a $(BUILD)/sdk/half_a_map/maps/map_b
	@printf 'format = 1\nid = half_a_map\ntitle = T\nversion = 1.0.0\nscope = campaign\n[campaign c]\ntitle = T\nepisode = e\n[episode e]\ntitle = T\nmaps = a b ending\n[map a]\ntitle = T\nbgm = @music/song\nsky = @sky/dusk\n[map b]\ntitle = T\nbgm = theirs\n' > $(BUILD)/sdk/half_a_map/mod.txt
	@printf '<surf><s skin="Brick"/><s skin="none"/></surf>\n' > $(BUILD)/sdk/half_a_map/maps/map_a/map.surf
	! $(SDK_CHECKER) $(BUILD)/sdk/half_a_map > $(BUILD)/sdk/half_a_map.log 2>&1
	grep -q 'map a cannot be played, maps/map_a/map.mdx4 is missing' $(BUILD)/sdk/half_a_map.log
	grep -q 'map a has no start, no things and no exit, maps/map_a/map.zone is missing' $(BUILD)/sdk/half_a_map.log
	grep -q 'map a is silent, music/song.ogg is missing' $(BUILD)/sdk/half_a_map.log
	grep -q 'map a shows another sky, sky/dusk/sky_up.png is missing' $(BUILD)/sdk/half_a_map.log
	grep -q 'map b cannot be played yet, maps/map_b holds no map' $(BUILD)/sdk/half_a_map.log
	grep -q 'the game has to have these pictures, music and skies: brick$$' $(BUILD)/sdk/half_a_map.log

TEST_TARGETS += test-sdk

SDK_TOOL := $(BUILD)/tools/nextural-check
SDK_TOOL_FLAGS := -O2 -DNDEBUG -fstack-protector-strong
SDK_TOOL_LUAU := $(patsubst $(LUAU_DIR)/%.cpp,$(BUILD)/tools/luau/%.o,$(LUAU_SRC))

$(BUILD)/tools/luau/%.o: $(LUAU_DIR)/%.cpp
	@mkdir -p $(dir $@)
	nice -n 10 $(LUAU_CXX) -std=c++17 $(SDK_TOOL_FLAGS) -w $(LUAU_DEFS) $(LUAU_INC) -c -o $@ $<

$(SDK_TOOL): tests/sdk/check_mod.c mk/sdk.mk $$(SDK_LANE_SRC) $$(SDK_HEADERS) $(NXLUAU_SRC) \
		$(SDK_TOOL_LUAU) $(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) -std=c99 -D_XOPEN_SOURCE=700 $(WARN) $(SDK_TOOL_FLAGS) $(NXLUAU_INC) $(DATA_INC) \
		-Isrc/mods -Isrc/content -s -static -o $@ $< $(SDK_LANE_SRC) $(NXLUAU_SRC) \
		$(NXLUAU_SHARED) $(SDK_TOOL_LUAU) $(RUST_NATIVE_LIB) -lstdc++ -lgcc_eh -lm

SDK_TOOL_WIN32 := $(BUILD)/win32/tools/nextural-check.exe

$(SDK_TOOL_WIN32): tests/sdk/check_mod.c mk/sdk.mk $$(SDK_HEADERS) $$(MODS_WIN32) $$(DATA_WIN32_OBJ) \
		$$(LUAU_WIN32_LIBS) $$(WIN32_OBJS_COMMON) $(BUILD)/win32/libnxvfs.a $$(RUST_WIN32_LIB)
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) $(NXLUAU_INC) $(DATA_INC) -Isrc/mods -Isrc/content -c -o $(@:.exe=.o) $<
	$(WIN32_CXX) -municode -s -static -Wl,--no-insert-timestamp -o $@ $(@:.exe=.o) \
		-Wl,--start-group $(filter %.o %.a,$^) $(RUST_WIN32_LDLIBS) -Wl,--end-group
