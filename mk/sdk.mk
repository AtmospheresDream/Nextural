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
test-sdk: DEEP_DIR := scripts/2/3/4/5/6/7/8/9/10/11/12/13/14/15/16
test-sdk: $(SDK_CHECKER)
	$(SDK_CHECKER) examples/ember_station examples/horde_coop examples/hello_world examples/bottomless examples/heavy_shotgun examples/ghost_race examples/recipes/shot_counter
	@mkdir -p $(BUILD)/sdk/no_such_key/gamedata
	@printf 'format = 1\nid = no_such_key\ntitle = T\nversion = 1.0.0\ngamedata = gamedata/a.gd\n' > $(BUILD)/sdk/no_such_key/mod.txt
	@printf '[nonexistent]\ndamage = 3\n' > $(BUILD)/sdk/no_such_key/gamedata/a.gd
	$(SDK_CHECKER) $(BUILD)/sdk/no_such_key 2>&1 | grep -q 'gamedata/a.gd:1: unknown section, the game has only those'
	@rm -rf $(BUILD)/sdk/control; mkdir -p $(BUILD)/sdk/control/scripts
	@printf 'format = 1\nid = control\ntitle = T\nversion = 1.0.0\n' > $(BUILD)/sdk/control/mod.txt
	@printf 'local \033]0;a\007 = 1\n' | tee $(BUILD)/sdk/control/scripts/a.luau > "`printf '$(BUILD)/sdk/control/scripts/\033[31m\302\233m\nb.luau'`"
	! $(SDK_CHECKER) $(BUILD)/sdk/control > $(BUILD)/sdk/control.log 2>&1
	grep -q "a.luau: Luau source or compile error:1: .*'?'" $(BUILD)/sdk/control.log
	grep -q 'scripts/?.31m??m?b.luau: ' $(BUILD)/sdk/control.log
	test `LC_ALL=C tr -d '\n -~' < $(BUILD)/sdk/control.log | wc -c` = 0
	@rm -rf $(BUILD)/sdk/deep_script; mkdir -p $(BUILD)/sdk/deep_script/$(DEEP_DIR)
	@printf 'format = 1\nid = deep_script\ntitle = T\nversion = 1.0.0\nscript = $(DEEP_DIR)/main.luau\n' > $(BUILD)/sdk/deep_script/mod.txt
	@printf 'return 1\n' > $(BUILD)/sdk/deep_script/$(DEEP_DIR)/main.luau
	$(SDK_CHECKER) $(BUILD)/sdk/deep_script
	@printf 'local =\n' > $(BUILD)/sdk/deep_script/$(DEEP_DIR)/main.luau
	@mkdir $(BUILD)/sdk/deep_script/$(DEEP_DIR)/17
	! $(SDK_CHECKER) $(BUILD)/sdk/deep_script > $(BUILD)/sdk/deep_script.log 2>&1
	grep -q '16/main.luau: Luau source or compile error' $(BUILD)/sdk/deep_script.log
	grep -q '16/17: cannot inspect file tree' $(BUILD)/sdk/deep_script.log
	@mkdir -p $(BUILD)/sdk/wrong_bones/assets/data
	@printf 'format = 1\nid = wrong_bones\ntitle = T\nversion = 1.0.0\n' > $(BUILD)/sdk/wrong_bones/mod.txt
	@sh tests/sdk/wrong_bones.sh $(BUILD)/sdk/wrong_bones/assets/data/thing
	! $(SDK_CHECKER) $(BUILD)/sdk/wrong_bones > $(BUILD)/sdk/wrong_bones.log 2>&1
	grep -q 'thing_anim.xska: the animation moves more bones than the skeleton has' $(BUILD)/sdk/wrong_bones.log
	test `wc -l < $(BUILD)/sdk/wrong_bones.log` = 2
	@rm -rf $(BUILD)/sdk/many_pictures; mkdir -p $(BUILD)/sdk/many_pictures/maps/map_a $(BUILD)/sdk/many_pictures/maps/map_b
	@printf 'format = 1\nid = many_pictures\ntitle = T\nversion = 1.0.0\n' > $(BUILD)/sdk/many_pictures/mod.txt
	@sh tests/sdk/large_picture.sh $(BUILD)/sdk/many_pictures/maps/map_a/1.png
	@cd $(BUILD)/sdk/many_pictures/maps; for n in a/2 a/3 a/4 b/1; do cp map_a/1.png map_$$n.png; done
	$(SDK_CHECKER) $(BUILD)/sdk/many_pictures
	@cd $(BUILD)/sdk/many_pictures/maps; cp map_a/1.png map_a/5.png
	! $(SDK_CHECKER) $(BUILD)/sdk/many_pictures > $(BUILD)/sdk/many_pictures.log 2>&1
	grep -q 'map_a/5.png: the pictures of this map unpack to more than 1 GiB together' $(BUILD)/sdk/many_pictures.log
	@rm -r $(BUILD)/sdk/many_pictures
	@mkdir -p $(BUILD)/sdk/alpha/maps/start $(BUILD)/sdk/beta/Maps/Map_A
	@printf 'format=1\nid=alpha\ntitle=Alpha\nversion=1.0.0\n[map first]\ndir=Maps/Start\n' > $(BUILD)/sdk/alpha/mod.txt
	@printf 'format=1\nid=beta\ntitle=Beta\nversion=1.0.0\n[map a]\n' > $(BUILD)/sdk/beta/mod.txt
	$(SDK_CHECKER) $(BUILD)/sdk/alpha $(BUILD)/sdk/beta
	@mkdir -p $(BUILD)/sdk/half_a_map/maps/map_a $(BUILD)/sdk/half_a_map/maps/map_b
	@printf 'format = 1\nid = half_a_map\ntitle = T\nversion = 1.0.0\nscope = campaign\n[campaign c]\ntitle = T\nepisode = e\n[episode e]\ntitle = T\nmaps = a b ending\n[map a]\ntitle = T\nbgm = @music/song\nsky = @sky/dusk\n[map b]\ntitle = T\nbgm = theirs\n' > $(BUILD)/sdk/half_a_map/mod.txt
	@printf '<vecsurf skin="unused"><mesh skin="Brick"/><mesh skin="none"/></vecsurf>\n' > $(BUILD)/sdk/half_a_map/maps/map_a/map.surf
	@mkdir -p $(BUILD)/sdk/long_episode
	@printf 'format = 1\nid = long_episode\ntitle = T\nversion = 1.0.0\n[campaign c]\ntitle = T\nepisode = e\n[episode e]\ntitle = T\nmaps = %s ending\n' "$$(seq -f m%g -s ' ' 65)" > $(BUILD)/sdk/long_episode/mod.txt
	! $(SDK_CHECKER) $(BUILD)/sdk/long_episode > $(BUILD)/sdk/long_episode.log 2>&1
	grep -q 'maps: an episode has at most 64 levels before ending' $(BUILD)/sdk/long_episode.log
	! $(SDK_CHECKER) $(BUILD)/sdk/half_a_map > $(BUILD)/sdk/half_a_map.log 2>&1
	grep -q 'map a cannot be played, maps/map_a/map.mdx4 is missing' $(BUILD)/sdk/half_a_map.log
	grep -q 'map a has no start, no things and no exit, maps/map_a/map.zone is missing' $(BUILD)/sdk/half_a_map.log
	grep -q 'map a is silent, music/song.ogg is missing' $(BUILD)/sdk/half_a_map.log
	grep -q 'map a shows another sky, sky/dusk/sky_up.png is missing' $(BUILD)/sdk/half_a_map.log
	grep -q 'map b cannot be played yet, maps/map_b holds no map' $(BUILD)/sdk/half_a_map.log
	grep -q 'the game has to have these pictures, music and skies: brick$$' $(BUILD)/sdk/half_a_map.log
	@{ echo '<surf>'; seq -f '<mesh skin="wall_%04g"/>' 420; echo '</surf>'; } > $(BUILD)/sdk/half_a_map/maps/map_a/map.surf
	! $(SDK_CHECKER) $(BUILD)/sdk/half_a_map > $(BUILD)/sdk/many_skins.log 2>&1
	@seq -f 'wall_%04g' 420 > $(BUILD)/sdk/skins.txt
	grep -o 'wall_[0-9]*' $(BUILD)/sdk/many_skins.log | diff -u $(BUILD)/sdk/skins.txt -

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
		$$(LUAU_WIN32_LIBS) $$(WIN32_OBJS_COMMON) $(BUILD)/win32/libnxvfs.a $$(RUST_WIN32_LIB) $(PROGRAM_DATA)/nextural-check.o
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) $(NXLUAU_INC) $(DATA_INC) -Isrc/mods -Isrc/content -c -o $(@:.exe=.o) $<
	$(WIN32_CXX) -municode -s -static $(LDFLAGS_WIN32) -o $@ $(@:.exe=.o) \
		-Wl,--start-group $(filter %.o %.a,$^) $(RUST_WIN32_LDLIBS) -Wl,--end-group

SDK_RECIPES := $(BUILD)/sdk/recipes

.PHONY: test-recipes
test-recipes: $(NXMAP_TOOL) $(SDK_TOOL)
	tests/sdk/recipes
	rm -rf $(SDK_RECIPES)
	mkdir -p $(dir $(SDK_RECIPES))
	cp -R examples/recipes $(SDK_RECIPES)
	@set -e; for plan in $(SDK_RECIPES)/*/maps/map_*/plan.txt; do \
		map=$${plan%/*}; \
		$(NXMAP_TOOL) build "$$plan" "$$map"; \
		result=$$($(NXMAP_TOOL) check "$$map"); \
		echo "$$result"; \
		test "$$result" = '[]'; \
	done
	$(SDK_TOOL) $(SDK_RECIPES)/*/

TEST_TARGETS += test-recipes
