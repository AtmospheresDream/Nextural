LOADER_DIR := src/loader
LOADER_NAT := $(BUILD)/loader
LOADER_W32 := $(BUILD)/win32/loader
LOADER_HDR := $(wildcard src/loader/mod_*.h src/loader/nx_*.h src/loader/*.inc src/luau/*.h src/net/nx_net.h) \
	$(LOADER_DIR)/nx_addr.h $(LOADER_DIR)/nx_loader.h $(LOADER_DIR)/nx_modules.h $(LOADER_DIR)/nx_engine.h \
	src/common/nx_sha256.h src/common/nx_hand.h VERSION $(wildcard src/get/*.h src/get/*.inc src/online/*.h src/online/*.inc)
LOADER_REAL_TBL := $(filter-out addr/test.tbl,$(sort $(wildcard addr/*.tbl)))
LOADER_TEST_TBL := tests/loader/test_a.tbl tests/loader/test_b.tbl tests/loader/test_c.tbl tests/loader/test_d.tbl
.SECONDEXPANSION:

LOADER_PORTABLE := $(LOADER_DIR)/decide.c $(LOADER_DIR)/addr.c
LOADER_FEATURES := $(addprefix -DNX_HAVE_,MODS VFS FILTER CAMPAIGN GAMEDATA MENU LUAU NET)
LOADER_TEST_DEFS := -DNX_TEST_BUILD $(LOADER_FEATURES)
LOADER_MODULE_SRC := $(wildcard $(LOADER_DIR)/mod_*.c $(LOADER_DIR)/menu_*.c)
CFLAGS_LOADER_W32 := $(CFLAGS_WIN32) -mincoming-stack-boundary=2 -I$(LOADER_DIR) -Isrc/common
LDFLAGS_LOADER_W32 := -s -static -static-libgcc $(LDFLAGS_WIN32)
LOADER_OBJ_NAMES := proxy.o startup.o detour.o decide.o addr.o call32.o game_api.o
LOADER_REL_OBJ := $(patsubst $(LOADER_DIR)/%.c,$(LOADER_W32)/rel/%.o,$(LOADER_MODULE_SRC)) $(addprefix $(LOADER_W32)/rel/,$(LOADER_OBJ_NAMES) addr_real.o)
LOADER_TST_OBJ := $(addprefix $(LOADER_W32)/test/,$(LOADER_OBJ_NAMES) addr_test.o test_modules.o)
LOADER_LANES = $(MODS_WIN32) $(WIN32_OBJS_CONTENT) $(DATA_WIN32) $(DATA_WIN32_OBJ) $(NET_WIN32_OBJS) $(LUAU_WIN32_LIBS) $(BUILD)/win32/libnxvfs.a
LOADER_NATIVE_SRC = $(filter-out $(LOADER_DIR)/mod_files.c $(LOADER_DIR)/mod_textures.c $(LOADER_DIR)/mod_early.c $(LOADER_DIR)/mod_testrun.c $(LOADER_DIR)/mod_steps.c $(LOADER_DIR)/mod_film.c $(LOADER_DIR)/mod_screen.c,$(LOADER_MODULE_SRC)) $(MODS_SRC) $(VFS_SRC) \
    $(CONTENT_SRC) $(DATA_SRC) $(NET_SRC) src/vfs/fs_posix.c src/net/sock_posix.c src/get/place.c $(ONLINE_LIB)
LOADER_FEATURE_HEADERS = $(MODS_HDR) $(VFS_HDR) $(CONTENT_HDR) $(DATA_HDR) $(NET_HDR) $(NXLUAU_HDR) $(LOADER_HDR)
LOADER_LINK_LIBS = -Wl,--start-group $(LOADER_LANES) -lbcrypt -lopengl32 -lgdi32 $(FLOORS_WIN32_LDLIBS) -Wl,--end-group
LOADER_WIN32_OUT := $(LOADER_W32)/wsteam.dll $(LOADER_W32)/wsteam_t.dll \
	$(LOADER_W32)/fake_orig.dll $(LOADER_W32)/loader_test.exe $(LOADER_W32)/features.exe

$(LOADER_NAT)/tbl2c: tools/tbl2c.c
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -o $@ $< -lm

$(LOADER_NAT)/addr_real.c: $(LOADER_NAT)/tbl2c $(LOADER_REAL_TBL) $(wildcard addr/PROVENANCE.md)
	$(LOADER_NAT)/tbl2c -o $@ -p addr/PROVENANCE.md $(LOADER_REAL_TBL)

$(LOADER_NAT)/addr_test.c: $(LOADER_NAT)/tbl2c $(LOADER_TEST_TBL) tests/loader/test-provenance.md
	$(LOADER_NAT)/tbl2c -o $@ -p tests/loader/test-provenance.md $(LOADER_TEST_TBL)

$(LOADER_NAT)/loader_test: tests/loader/test_loader.c tools/tbl2c.c $(LOADER_PORTABLE) \
		$(LOADER_NAT)/addr_test.c src/common/sha256.c $(LOADER_HDR) tests/loader/victims.h
	$(CC) $(CFLAGS_NATIVE) -DTBL2C_NO_MAIN -I$(LOADER_DIR) -Isrc/common -Itools -Itests/loader \
		-o $@ tests/loader/test_loader.c $(LOADER_PORTABLE) $(LOADER_NAT)/addr_test.c \
		src/common/sha256.c -lm

test-loader: $(LOADER_NAT)/loader_test $(LOADER_NAT)/addr_real.c
	$(LOADER_NAT)/loader_test
	bash tests/loader/play-logs.sh $(LOADER_NAT)

$(LOADER_W32)/rel/%.o: $(LOADER_DIR)/%.c $$(LOADER_FEATURE_HEADERS) mk/loader.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) $(LOADER_FEATURES) -c -o $@ $<

$(LOADER_W32)/test/%.o: $(LOADER_DIR)/%.c $(LOADER_HDR) mk/loader.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) $(LOADER_TEST_DEFS) -c -o $@ $<

$(LOADER_W32)/%/call32.o: $(LOADER_DIR)/call32.S
	@mkdir -p $(dir $@)
	$(WIN32_CC) -c -o $@ $<

$(LOADER_W32)/rel/addr_real.o: $(LOADER_NAT)/addr_real.c $(LOADER_DIR)/nx_addr.h
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) -c -o $@ $<

$(LOADER_W32)/test/addr_test.o: $(LOADER_NAT)/addr_test.c $(LOADER_DIR)/nx_addr.h
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) -c -o $@ $<

$(LOADER_W32)/test/test_modules.o: tests/loader/test_modules.c $(LOADER_HDR)
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) $(LOADER_TEST_DEFS) -c -o $@ $<

$(LOADER_W32)/wsteam.dll: $$(GET_WIN32) $$(ONLINE_WIN32)
$(BUILD)/get-test/wsteam.dll: $$(GET_TEST_WIN32) $$(ONLINE_TEST_WIN32) $$(ONLINE_TEST_NET)
$(BUILD)/get-test/wsteam.dll: NET_WIN32_OBJS = $(patsubst src/net/%.c,$(BUILD)/win32/net/%.o,$(NET_SRC)) $(ONLINE_TEST_NET)
$(LOADER_W32)/wsteam.dll $(BUILD)/get-test/wsteam.dll: $(LOADER_REL_OBJ) $(WIN32_OBJS_COMMON) $(LOADER_DIR)/wsteam.def \
		$$(LOADER_LANES) $$(FLOORS_WIN32_LIB)
	$(WIN32_CXX) -shared $(LDFLAGS_LOADER_W32) -o $@ $(LOADER_REL_OBJ) $(WIN32_OBJS_COMMON) \
		$(filter $(GET_WIN32) $(GET_TEST_WIN32) $(ONLINE_WIN32) $(ONLINE_TEST_WIN32),$^) $(LOADER_DIR)/wsteam.def $(LOADER_LINK_LIBS)

$(LOADER_W32)/wsteam_t.dll: $(LOADER_TST_OBJ) $(WIN32_OBJS_COMMON) $(LOADER_DIR)/wsteam.def \
		$(BUILD)/win32/libnxvfs.a $$(RUST_WIN32_LIB)
	$(WIN32_CC) -shared $(LDFLAGS_LOADER_W32) -o $@ $(LOADER_TST_OBJ) $(WIN32_OBJS_COMMON) \
		$(LOADER_DIR)/wsteam.def $(BUILD)/win32/libnxvfs.a $(RUST_WIN32_LDLIBS)

$(LOADER_W32)/fake_orig.dll: tests/loader/fake_orig.c $(LOADER_DIR)/wsteam.def
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) -shared $(LDFLAGS_LOADER_W32) -o $@ $< $(LOADER_DIR)/wsteam.def

$(LOADER_W32)/loader_test.exe: tests/loader/test_win.c tests/loader/victims.h $(LOADER_HDR) \
		$(LOADER_W32)/rel/detour.o $(LOADER_W32)/rel/decide.o $(LOADER_W32)/rel/call32.o \
		$(WIN32_OBJS_COMMON)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) -Itests/loader $(LDFLAGS_LOADER_W32) -o $@ $< \
		$(LOADER_W32)/rel/detour.o $(LOADER_W32)/rel/decide.o $(LOADER_W32)/rel/call32.o \
		$(WIN32_OBJS_COMMON)

LOADER_TEST_SOCKETS := -Wl,--wrap=socket,--wrap=bind,--wrap=connect,--wrap=getsockname,--wrap=sendto,--wrap=recvfrom,--wrap=close
LOADER_TEST_SESSION := -Wl,--wrap=nx_session_state,--wrap=nx_session_players,--wrap=nx_session_note,--wrap=nx_session_behind,--wrap=nx_session_bans,--wrap=nx_session_code,--wrap=nx_net_way,--wrap=nx_net_now_ms,--wrap=malloc

$(LOADER_NAT)/features: tests/loader/features.c tests/loader/match.inc tests/loader/datagrams.c tests/get/pages.inc tests/online/pages.inc $$(LOADER_NATIVE_SRC) $$(LOADER_FEATURE_HEADERS) \
        $$(NXLUAU_NATIVE_OBJ) $(BUILD)/luau/libluau.a $$(FLOORS_NATIVE_LIB) mk/loader.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -no-pie -I$(LOADER_DIR) -Isrc/common -Isrc/net $(DATA_INC) \
	    -DNX_TEST_DATAGRAMS $(LOADER_TEST_SOCKETS) $(LOADER_TEST_SESSION) -o $@ $< tests/loader/datagrams.c $(LOADER_NATIVE_SRC) $(NXLUAU_NATIVE_OBJ) $(BUILD)/luau/libluau.a -lstdc++ $(FLOORS_NATIVE_LDLIBS)

$(LOADER_W32)/features.o: tests/loader/features.c tests/loader/match.inc tests/get/pages.inc tests/online/pages.inc $$(LOADER_FEATURE_HEADERS)
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) -Isrc/net -c -o $@ $<

$(LOADER_W32)/features.exe: $(LOADER_W32)/features.o $(BUILD)/win32/get/place.o \
        $(patsubst $(LOADER_DIR)/%.c,$(LOADER_W32)/rel/%.o,$(filter-out $(LOADER_DIR)/mod_testrun.c $(LOADER_DIR)/mod_steps.c $(LOADER_DIR)/mod_film.c $(LOADER_DIR)/mod_screen.c,$(LOADER_MODULE_SRC))) \
        $(addprefix $(LOADER_W32)/rel/,detour.o decide.o call32.o) $(WIN32_OBJS_COMMON) $$(ONLINE_LIB_WIN32) $$(LOADER_LANES) $$(FLOORS_WIN32_LIB)
	$(WIN32_CXX) $(LDFLAGS_LOADER_W32) $(LOADER_TEST_SESSION) -o $@ $(filter %.o,$^) -Wl,--start-group $(filter %.a,$(LOADER_LANES)) \
	    -lbcrypt -lopengl32 -lgdi32 $(FLOORS_WIN32_LDLIBS) -Wl,--end-group

$(LOADER_NAT)/coop: tests/loader/coop.c $(wildcard tests/loader/coop_*.inc) $(wildcard $(LOADER_DIR)/mod_coop*.c) $(LOADER_HDR) mk/loader.mk $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -no-pie -I$(LOADER_DIR) -Isrc/common -o $@ $(filter %.c,$^) $(RUST_NATIVE_LDLIBS)

.PHONY: test-loader-coop
test-loader: test-loader-coop
test-loader-coop: $(LOADER_NAT)/coop $(LOADER_NAT)/rows
	$(LOADER_NAT)/coop
	$(LOADER_NAT)/rows

$(LOADER_NAT)/rows: tests/loader/rows.c $(LOADER_DIR)/mod_rows.c src/common/sha256.c $(LOADER_HDR) mk/loader.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -no-pie -I$(LOADER_DIR) -Isrc/common -o $@ $(filter %.c,$^)

$(LOADER_NAT)/coop_time: tests/loader/coop_time.c $(LOADER_DIR)/mod_coop_time.c $(LOADER_DIR)/mod_coop_time.h mk/loader.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -I$(LOADER_DIR) -o $@ $(filter %.c,$^) -lm

.PHONY: test-loader-coop-time
test-loader: test-loader-coop-time
test-loader-coop-time: $(LOADER_NAT)/coop_time
	$(LOADER_NAT)/coop_time

$(LOADER_NAT)/firm: tests/loader/firm.c $(LOADER_DIR)/steps_firm.inc mk/loader.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -I$(LOADER_DIR) -o $@ $< -lm

.PHONY: test-loader-firm
test-loader: test-loader-firm
test-loader-firm: $(LOADER_NAT)/firm
	$(LOADER_NAT)/firm

$(LOADER_NAT)/round: tests/loader/round.c $(LOADER_DIR)/steps_round.inc mk/loader.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -I$(LOADER_DIR) -o $@ $< -lm

.PHONY: test-loader-round
test-loader: test-loader-round
test-loader-round: $(LOADER_NAT)/round
	$(LOADER_NAT)/round

$(LOADER_NAT)/edges: tests/loader/edges.c $(LOADER_DIR)/mod_coop_text.c $(LOADER_DIR)/mod_coop_view.c $(LOADER_DIR)/engine_ui.inc $(LOADER_HDR) mk/loader.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -no-pie -I$(LOADER_DIR) -Isrc/common -o $@ $(filter %.c,$^) -lm

.PHONY: test-loader-edges
test-loader: test-loader-edges
test-loader-edges: $(LOADER_NAT)/edges
	$(LOADER_NAT)/edges

$(LOADER_NAT)/screen: tests/loader/screen.c $(LOADER_DIR)/mod_screen.c $(LOADER_HDR) mk/loader.mk
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -no-pie -ffunction-sections -Wl,--gc-sections -I$(LOADER_DIR) -Isrc/common -o $@ $< -lm

.PHONY: test-loader-screen
test-loader: test-loader-screen
test-loader-screen: $(LOADER_NAT)/screen
	$(LOADER_NAT)/screen

$(LOADER_NAT)/runs: tests/loader/runs.c $(LOADER_DIR)/mod_runs.c src/vfs/index.c src/common/sha256.c src/vfs/fs_posix.c $(LOADER_HDR) mk/loader.mk $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -no-pie -I$(LOADER_DIR) -Isrc/common -o $@ $(filter %.c,$^) $(RUST_NATIVE_LDLIBS) -lm

.PHONY: test-loader-runs
test-loader: test-loader-runs
test-loader-runs: $(LOADER_NAT)/runs
	@set -e; d=$$(mktemp -d "$(abspath $(LOADER_NAT))/runs.XXXXXX"); \
	    trap 'rm -r "$$d"' EXIT; cd "$$d"; "$(abspath $(LOADER_NAT))/runs"

.PHONY: test-loader-features
test-loader: test-loader-features
test-loader-features: $(LOADER_NAT)/features
	@set -e; d=$$(mktemp -d "$(abspath $(LOADER_NAT))/fixture.XXXXXX"); \
	    trap 'rm -rf "$$d"' EXIT; cd "$$d"; "$(abspath $(LOADER_NAT))/features"; \
	    mkdir floors author match longest; cd floors; "$(abspath $(LOADER_NAT))/features" --floors; \
	    cd ../author; "$(abspath $(LOADER_NAT))/features" --author; \
	    cd ../match; "$(abspath $(LOADER_NAT))/features" --match; \
	    cd ../longest; "$(abspath $(LOADER_NAT))/features" --longest

.PHONY: test-loader-foehn
test-loader: test-loader-foehn
test-loader-foehn: $(LOADER_W32)/wsteam.dll
	@i686-w64-mingw32-nm -u $(LOADER_REL_OBJ) $(WIN32_OBJS_COMMON) $(filter %.o,$(LOADER_LANES)) $(GET_WIN32) $(ONLINE_WIN32) | \
	    sed -n 's/^ *U __imp__\{0,1\}\([A-Za-z0-9_]*\).*/\1/p' > $(BUILD)/loader-calls.txt
	@i686-w64-mingw32-objdump -p $< | awk '/DLL Name:/ {crt = tolower($$3) == "msvcrt.dll"} \
	    NF == 3 && $$1 ~ /^[0-9a-f]+$$/ && $$2 ~ /^[0-9]+$$/ {print $$3, crt}' > $(BUILD)/loader-imports.txt
	@test -s $(BUILD)/loader-calls.txt && test -s $(BUILD)/loader-imports.txt; missing=; while read -r name crt; do \
	    [ $$crt = 1 ] || grep -qx "$$name" $(BUILD)/loader-calls.txt || continue; \
	    grep -qE "[(\"]$$name[)\",]" foehn/src/*.cpp foehn/src/*.inc || missing="$$missing $$name"; done < $(BUILD)/loader-imports.txt; \
	    [ -z "$$missing" ] || { echo "Foehn does not have what the loader calls:$$missing"; exit 1; }
	@i686-w64-mingw32-objdump -p $< | awk '/DLL Name:/ {name = tolower($$3); sub(/\.dll$$/, "", name); print name}' > $(BUILD)/loader-dlls.txt
	@test -s $(BUILD)/loader-dlls.txt; missing=; while read -r name; do \
	    grep -q "\"$$name\"" foehn/src/modules.cpp || missing="$$missing $$name"; done < $(BUILD)/loader-dlls.txt; \
	    [ -z "$$missing" ] || { echo "Foehn does not have these DLLs, so the loader would not start there:$$missing"; exit 1; }

$(LOADER_W32)/links.exe: tests/loader/links.c $(LOADER_W32)/rel/mod_files.o $(LOADER_W32)/rel/mod_testrun.o $$(LOADER_LANES) $(WIN32_OBJS_COMMON) \
		$$(LOADER_FEATURE_HEADERS) $$(RUST_WIN32_LIB)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) $(LDFLAGS_LOADER_W32) -o $@ $< $(LOADER_W32)/rel/mod_files.o $(LOADER_W32)/rel/mod_testrun.o \
	    -Wl,--start-group $(MODS_WIN32) $(DATA_WIN32) $(DATA_WIN32_OBJ) $(BUILD)/win32/libnxvfs.a $(WIN32_OBJS_COMMON) \
	    $(RUST_WIN32_LDLIBS) -Wl,--end-group -lopengl32

.PHONY: test-loader-links
test-loader-wine: test-loader-links
test-loader-links: $(LOADER_W32)/links.exe
	@set -e; mkdir -p $(BUILD)/loader-links; d=$$(mktemp -d "$(abspath $(BUILD))/loader-links/XXXXXX"); cd "$$d"; \
	    mkdir -p outside Игры/save Игры/mods/evil Игры/modsaves/evil/ember Игры/mods/folder Игры/mods/nowhere; \
	    printf ORIGINAL | tee outside/victim.txt outside/store.dat outside/hard.txt outside/slot5.sav outside/slot6.sav Игры/mods/evil/target.txt > Игры/save/slot1.sav; \
	    cd Игры/mods; \
	    ln -s ../../../outside/victim.txt evil/log.txt; ln -s log.txt evil/chain.txt; \
	    ln -s ../../../outside/made.txt evil/dangling.txt; ln -s ../../../outside/victim.txt evil/upper.TXT; \
	    ln -s target.txt evil/inside.txt; ln -s ../../../outside folder/save; ln -s ../../../outside/made nowhere/save; \
	    ln -s ../../outside whole; ln -s ../../outside/victim.txt bans.txt; ln -s ../../outside/victim.txt conflicts.log; \
	    ln -s ../../../save/slot1.sav ../modsaves/evil/ember/slot1.sav; \
	    ln -s ../../../../outside/made.txt ../modsaves/evil/ember/slot2.sav; \
	    ln ../../outside/hard.txt evil/hard.txt; \
	    ln ../../outside/slot5.sav ../modsaves/evil/ember/slot5.sav; ln ../../outside/slot6.sav ../modsaves/evil/ember/slot6.sav; cd ..; \
	    env -u SESSION_MANAGER -u DESKTOP_AUTOSTART_ID -u DISPLAY -u WAYLAND_DISPLAY LC_ALL=C.UTF-8 WINEDEBUG=-all \
	    WINEPREFIX=$(abspath $(BUILD)/loader-links/prefix) WINEDLLOVERRIDES="mscoree,mshtml=" \
	    timeout 300 nice -n 10 $(WINE) $(abspath $(LOADER_W32)/links.exe); \
	    [ "$$(stat -c %a online/token)" = 600 ] || { echo "others can read online/token"; exit 1; }

.PHONY: test-loader-wine

test-loader-wine: $(LOADER_WIN32_OUT)
	rm -rf $(BUILD)/loader-wine
	mkdir -p $(BUILD)/loader-wine/fx
	cp $(LOADER_W32)/loader_test.exe $(LOADER_W32)/wsteam.dll $(LOADER_W32)/wsteam_t.dll \
		$(LOADER_W32)/features.exe $(BUILD)/loader-wine/fx/
	cp $(LOADER_W32)/fake_orig.dll $(BUILD)/loader-wine/fx/wsteam_orig.dll
	cd $(BUILD)/loader-wine/fx && env -u SESSION_MANAGER -u DESKTOP_AUTOSTART_ID -u DISPLAY \
		-u WAYLAND_DISPLAY WINEPREFIX=$(abspath $(BUILD)/loader-wine/prefix) WINEDEBUG=-all \
		WINEDLLOVERRIDES="mscoree,mshtml=" \
		timeout 300 nice -n 10 $(WINE) loader_test.exe && \
	{ test ! -e mods || mv mods suite-mods; } && mkdir mods && touch mods/nxtest_enabled && \
	echo previous > mods/loader.log && touch -d '2026-12-24 10:20:30Z' mods/loader.log && \
	echo earlier > mods/loader-20261224-102030Z.log && \
	printf KEPT > kept && ln -s ../kept mods/loader-19990101-000000Z.log && \
	for d in 01 02 03 04 05 06 07 08 09 10 11; do echo $$d > mods/loader-200001$$d-000000Z.log; done && \
	chmod a-w mods/loader-20000101-000000Z.log && touch mods/loader-00000000-00000xZ.log mods/loader-00000000-000000z.log && \
	env -u SESSION_MANAGER -u DESKTOP_AUTOSTART_ID -u DISPLAY -u WAYLAND_DISPLAY \
	    WINEPREFIX=$(abspath $(BUILD)/loader-wine/prefix) WINEDEBUG=-all \
	    timeout 90 nice -n 10 $(WINE) loader_test.exe child wsteam_t.dll A && \
	test "$$(cat mods/loader-20261224-102030Z.log)" = earlier && test "$$(cat mods/loader-20261224-102030Z.log.01)" = previous && grep -q '^Nextural ' mods/loader.log && \
	test -L mods/loader-19990101-000000Z.log && test "$$(cat kept)" = KEPT && \
	test -f mods/loader-00000000-00000xZ.log && test -f mods/loader-00000000-000000z.log && \
	test "$$(find mods -name 'loader-20*Z.log*' -type f | wc -l)" = 9 && test ! -e mods/loader-20000103-000000Z.log && \
	test ! -e mods/loader-20000104-000000Z.log && test -e mods/loader-20000105-000000Z.log && echo "old logs: ten starts kept" && \
	rm -rf mods && mkdir mods outside && touch mods/nxtest_enabled && ln -s ../outside mods/startup.lock && \
	printf ORIGINAL > victim && ln -s ../victim mods/loader.log && ln -s ../made mods/loader-2.log && \
	env -u SESSION_MANAGER -u DESKTOP_AUTOSTART_ID -u DISPLAY -u WAYLAND_DISPLAY \
	    WINEPREFIX=$(abspath $(BUILD)/loader-wine/prefix) WINEDEBUG=-all \
	    timeout 90 nice -n 10 $(WINE) loader_test.exe child wsteam_t.dll A && \
	test -d outside && test -L mods/startup.lock && grep "notice: .*startup.lock is in the way" mods/loader-3.log && \
	test "$$(cat victim)" = ORIGINAL && test ! -e made && test -L mods/loader.log && test -L mods/loader-2.log && \
	mv mods lock-fixture && mkdir -p elsewhere/startup.lock && touch elsewhere/nxtest_enabled && \
	printf ORIGINAL | tee elsewhere/loader.log > /dev/null && ln -s elsewhere mods && \
	env -u SESSION_MANAGER -u DESKTOP_AUTOSTART_ID -u DISPLAY -u WAYLAND_DISPLAY \
	    WINEPREFIX=$(abspath $(BUILD)/loader-wine/prefix) WINEDEBUG=-all \
	    timeout 90 nice -n 10 $(WINE) loader_test.exe child wsteam_t.dll A && \
	test "$$(cat elsewhere/loader.log)" = ORIGINAL && test "$$(ls elsewhere | xargs)" = "loader.log nxtest_enabled startup.lock" && \
	mkdir feature-fixture && cd feature-fixture && \
	env -u SESSION_MANAGER -u DESKTOP_AUTOSTART_ID -u DISPLAY -u WAYLAND_DISPLAY \
	    WINEPREFIX=$(abspath $(BUILD)/loader-wine/prefix) WINEDEBUG=-all \
	    timeout 90 nice -n 10 $(WINE) ../features.exe && \
	mkdir author && cd author && \
	env -u SESSION_MANAGER -u DESKTOP_AUTOSTART_ID -u DISPLAY -u WAYLAND_DISPLAY \
	    WINEPREFIX=$(abspath $(BUILD)/loader-wine/prefix) WINEDEBUG=-all \
	    timeout 90 nice -n 10 $(WINE) ../../features.exe --author; \
	status=$$?; \
	rm -rf $(abspath $(BUILD)/loader-wine); \
	exit $$status

TEST_TARGETS += test-loader
WIN32_TARGETS += $(LOADER_WIN32_OUT)

$(LOADER_NAT)/world-pages: tests/loader/world_pages.c $(LOADER_DIR)/world_pages.inc
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -I$(LOADER_DIR) -o $@ $<

.PHONY: test-world-pages
test-world-pages: $(LOADER_NAT)/world-pages
	$<

test-loader: test-world-pages
