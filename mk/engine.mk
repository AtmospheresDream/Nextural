ENGINE_DIR := $(BUILD)/engine
ENGINE_HEADERS := src/loader/nx_engine.h src/loader/nx_modules.h src/loader/nx_loader.h \
	src/loader/nx_addr.h $(wildcard src/luau/*.h) src/loader/engine_platform.h \
	src/loader/engine_rules.inc src/loader/engine_beasts.inc src/loader/engine_events.inc src/loader/engine_ui.inc \
	src/loader/engine_rows.inc src/loader/engine_remote.inc src/loader/engine_breakables.inc src/loader/mod_coop_rows.h

$(ENGINE_DIR)/addr.c: tests/engine/image.tbl addr/PROVENANCE.md $(BUILD)/loader/tbl2c
	@mkdir -p $(dir $@)
	$(BUILD)/loader/tbl2c -o $@ -p addr/PROVENANCE.md $<

$(ENGINE_DIR)/test: tests/engine/test_engine.c src/loader/game_api.c src/loader/addr.c \
		src/loader/decide.c src/common/sha256.c $(ENGINE_DIR)/addr.c $(ENGINE_HEADERS)
	$(CC) $(CFLAGS_NATIVE) -Isrc/loader -Isrc/common -pthread -o $@ $(filter %.c,$^) -lm

$(BUILD)/win32/loader/rel/game_api.o $(BUILD)/win32/loader/test/game_api.o: $(ENGINE_HEADERS)

test-engine: $(ENGINE_DIR)/test
	$(ENGINE_DIR)/test

TEST_TARGETS += test-engine
