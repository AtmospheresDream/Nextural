ACCEPT_WIN32 := $(BUILD)/win32/accept/exports.exe
ACCEPT_FLOOD := $(BUILD)/accept/flood
ACCEPT_NET_SRC = src/loader/mod_coop_wire.c $(NET_SRC) src/net/sock_posix.c $(MODS_SRC) $(VFS_SRC) src/vfs/fs_posix.c \
	$(COMMON_SRC)

.SECONDEXPANSION:
$(ACCEPT_WIN32): $(BUILD)/win32/accept/%.exe: tests/accept/%.c mk/accept.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) -O1 -s -nostdlib -Wl,--no-insert-timestamp,-e,_start -o $@ $< -lkernel32

$(ACCEPT_FLOOD) $(BUILD)/accept/crowd: $(BUILD)/accept/%: tests/accept/%.c $$(ACCEPT_NET_SRC) $$(NET_HDR) $$(MODS_HDR) $$(VFS_HDR) src/loader/mod_coop.h mk/accept.mk $$(RUST_NATIVE_LIB)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) -Isrc/net -Isrc/common -Isrc/mods -Isrc/loader -o $@ $< $(ACCEPT_NET_SRC) $(RUST_NATIVE_LDLIBS)

test-flood: $(ACCEPT_FLOOD)
	nice -n 10 $(ACCEPT_FLOOD)

.PHONY: test-flood
TEST_TARGETS += test-flood
WIN32_TARGETS += $(ACCEPT_WIN32)
