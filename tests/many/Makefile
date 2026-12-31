include Makefile

MANY := $(BUILD)/many
MANY_SRC := $(ACCEPT_NET_SRC) tests/many/guests.c
MANY_OBJ := $(filter-out $(LOADER_W32)/rel/startup.o $(LOADER_W32)/rel/mod_net.o $(addprefix $(LOADER_W32)/rel/,mod_coop_text.o mod_testrun.o mod_steps.o),$(LOADER_REL_OBJ))

.PHONY: many test-many
test-many: $(MANY)/bodies
	tests/many/test $<

many: $(MANY)/bodies $(MANY)/wsteam.dll $(MANY)/guests $(BUILD)/coop/relay $(BUILD)/tools/nxmap
	$(MAKE) -C foehn build/foehn

$(MANY)/guests: $(MANY_SRC) $(NET_HDR) $(MODS_HDR) $(VFS_HDR) $(LOADER_FEATURE_HEADERS) $(RUST_NATIVE_LIB) tests/many/Makefile
	@mkdir -p $(@D)
	$(CC) -std=c99 -D_XOPEN_SOURCE=700 $(NX_VERSION) $(WARN) -O2 -Isrc/net -Isrc/common -Isrc/mods -Isrc/loader -o $@ $(MANY_SRC) $(RUST_NATIVE_LDLIBS)

$(MANY)/startup.o: src/loader/startup.c tests/many/meter.h $(LOADER_FEATURE_HEADERS) tests/many/Makefile
	@mkdir -p $(@D)
	sed '/^static void frame_all(int in_map)/i #include "meter.h"' $< | sed 's/g_mods\[mi\]->frame(\&g_ctx, in_map);/measure(mi, in_map);/' > $(@D)/startup.c
	$(WIN32_CC) $(CFLAGS_COOP_REC) -DNX_LUAU_NET_NAMESPACED -Itests/many -c -o $@ $(@D)/startup.c

$(MANY)/wsteam.dll: $(MANY)/startup.o $(MANY)/mod_net.o $(COOP_REC_OBJ) $(LOADER_W32)/wsteam.dll $(GET_WIN32) $(ONLINE_WIN32)
	$(WIN32_CXX) -shared $(LDFLAGS_LOADER_W32) -o $@ $< $(MANY)/mod_net.o $(COOP_REC_OBJ) $(MANY_OBJ) \
		$(WIN32_OBJS_COMMON) $(GET_WIN32) $(ONLINE_WIN32) $(LOADER_DIR)/wsteam.def $(LOADER_LINK_LIBS)

$(MANY)/bodies: tests/many/bodies.c tests/coop/record.h
	@mkdir -p $(@D)
	$(CC) $(CFLAGS_COOP_TOOL) -o $@ $<

$(MANY)/mod_net.o: src/loader/mod_net.c $(LOADER_FEATURE_HEADERS) tests/many/Makefile
	@mkdir -p $(@D)
	$(WIN32_CC) $(CFLAGS_COOP_REC) -Dnx_net_poll=many_poll -Dnx_net_flush=many_flush -Dnx_coop_frame=many_coop -c -o $@ $<
