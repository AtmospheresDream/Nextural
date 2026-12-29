PERFORMER_WIDE ?= 1920
PERFORMER := $(BUILD)/win32/performer$(filter-out 1920,$(PERFORMER_WIDE))

$(PERFORMER)/performer.o: tests/film/performer.c $(LOADER_DIR)/mod_steps.c $$(LOADER_FEATURE_HEADERS) mk/performer.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) $(LOADER_FEATURES) -Wno-unused-function -c -o $@ $<

$(PERFORMER)/mod_film.o: $(LOADER_DIR)/mod_film.c $$(LOADER_FEATURE_HEADERS) mk/performer.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_LOADER_W32) $(LOADER_FEATURES) -O3 -DWIDE=$(PERFORMER_WIDE) -DTALL=1080 -DWINDOW_WIDE=$(PERFORMER_WIDE) -DWINDOW_TALL=1080 -DRATE=60 -DLYING=100000 -c -o $@ $<

$(PERFORMER)/wsteam.dll: $(PERFORMER)/performer.o $(PERFORMER)/mod_film.o $$(LOADER_REL_OBJ) $$(LOADER_LANES) $$(WIN32_OBJS_COMMON) $$(GET_WIN32) $$(ONLINE_WIN32) $$(FLOORS_WIN32_LIB)
	$(WIN32_CXX) -shared $(LDFLAGS_LOADER_W32) -o $@ $(PERFORMER)/performer.o $(PERFORMER)/mod_film.o \
		$(filter-out $(LOADER_W32)/rel/mod_steps.o $(LOADER_W32)/rel/mod_film.o,$(LOADER_REL_OBJ)) \
		$(WIN32_OBJS_COMMON) $(GET_WIN32) $(ONLINE_WIN32) $(LOADER_DIR)/wsteam.def $(LOADER_LINK_LIBS)

.PHONY: performer
performer: $(PERFORMER)/wsteam.dll
