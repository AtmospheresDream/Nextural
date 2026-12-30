COOP_REC := $(BUILD)/win32/coop
COOP_REC_OBJ := $(addprefix $(COOP_REC)/,mod_coop_text.o mod_testrun.o robot.o record.o)
CFLAGS_COOP_REC := $(CFLAGS_LOADER_W32) $(LOADER_FEATURES) -DNX_COOP_RECORD
CFLAGS_COOP_TOOL := -std=c11 -O2 -Wall -Wextra -Wshadow -Werror

$(COOP_REC)/mod_coop_text.o: $(LOADER_DIR)/mod_coop_text.c $$(LOADER_FEATURE_HEADERS) mk/test_coop.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_COOP_REC) -c -o $@ $<

$(COOP_REC)/mod_testrun.o: $(LOADER_DIR)/mod_testrun.c $$(LOADER_FEATURE_HEADERS) mk/test_coop.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_COOP_REC) -Dnx_menu_start=coop_test_start -Dnx_film_open=coop_test_film -c -o $@ $<

$(COOP_REC)/%.o: tests/coop/%.c $(wildcard tests/coop/*.h tests/coop/*.inc) $(LOADER_DIR)/mod_steps.c $$(LOADER_FEATURE_HEADERS) mk/test_coop.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_COOP_REC) -c -o $@ $<

$(COOP_REC)/wsteam.dll: $(COOP_REC_OBJ) $(LOADER_W32)/wsteam.dll $$(GET_WIN32) $$(ONLINE_WIN32)
	$(WIN32_CXX) -shared $(LDFLAGS_LOADER_W32) -o $@ $(COOP_REC_OBJ) \
		$(filter-out $(addprefix $(LOADER_W32)/rel/,mod_coop_text.o mod_testrun.o mod_steps.o),$(LOADER_REL_OBJ)) \
		$(WIN32_OBJS_COMMON) $(GET_WIN32) $(ONLINE_WIN32) $(LOADER_DIR)/wsteam.def $(LOADER_LINK_LIBS)

$(BUILD)/coop/compare: src/net/nx_net.h src/net/nx_steam.h
$(BUILD)/coop/%: tests/coop/%.c tests/coop/record.h mk/test_coop.mk
	@mkdir -p $(dir $@)
	gcc $(CFLAGS_COOP_TOOL) -o $@ $< -lm

.PHONY: coop-rig test-coop-tools
coop-rig: $(COOP_REC)/wsteam.dll $(BUILD)/coop/relay $(BUILD)/coop/compare $(BUILD)/tools/nxmap
	$(MAKE) -C foehn build/foehn

test-coop-tools: $(BUILD)/coop/relay $(BUILD)/coop/compare
	$(BUILD)/coop/compare --check
	bash tests/coop/share_check
	bash tests/coop/relay_check $(BUILD)/coop/relay
	bash tests/coop/run_check $(BUILD)/coop/compare
