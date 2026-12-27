DIST := $(BUILD)/dist
DIST_LINUX := $(addprefix $(DIST)/linux/,nxmap nextural-mcp nextural-publish)
DIST_WIN32 := $(addprefix $(DIST)/windows/,nxmap.exe nextural-mcp.exe nextural-publish.exe)
DIST_SRCS := $(sort $(NXMAP_SRCS) $(MCP_SRCS) $(PUBLISH_SRCS) $(RUST_SRCS)) mk/tools.mk mk/rust.mk
DIST_BUILD = build -j4 --release --offline --locked --target-dir $(RUST_TARGET_DIR)/$(notdir $@) --target

$(DIST_LINUX): $(DIST)/linux/%: $(DIST_SRCS)
	@mkdir -p $(dir $@)
	cd rust/$* && $(CARGO_STATIC) $(DIST_BUILD) x86_64-unknown-linux-gnu
	cp $(RUST_TARGET_DIR)/$*/x86_64-unknown-linux-gnu/release/$* $@

$(DIST_WIN32): $(DIST)/windows/%.exe: $(DIST_SRCS) $(PROGRAM_DATA)/%.o
	@mkdir -p $(dir $@)
	cd rust/$* && $(call CARGO_WIN32,../../,$*) $(DIST_BUILD) i686-pc-windows-gnu
	cp $(RUST_TARGET_DIR)/$*.exe/i686-pc-windows-gnu/release/$*.exe $@

.PHONY: win32-tools package-programs foehn
win32-tools: $(DIST_WIN32) $(SDK_TOOL_WIN32)
foehn:
	$(MAKE) -C foehn build/foehn
package-programs: $(LOADER_W32)/wsteam.dll $(STARTER) win32-tools $(DIST_LINUX) $(SDK_TOOL) foehn
WIN32_TARGETS += win32-tools
