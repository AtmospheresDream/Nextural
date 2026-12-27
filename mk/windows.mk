SHIPPED_WIN32 := $(LOADER_W32)/wsteam.dll $(STARTER) $(SDK_TOOL_WIN32) $(DIST_WIN32)

$(PROGRAM_DATA)/%.o: tools/windows/about tools/windows/about.manifest tools/windows/quarry.ico VERSION editor/Cargo.toml
	@mkdir -p $(dir $@)
	tools/windows/about $* "$(if $(filter quarry,$*),$(shell sed -n 's/^version = "\(.*\)"/\1/p' editor/Cargo.toml),$(NX_NAME))" $@

.PHONY: test-windows test-windows-wine
test-windows: $(SHIPPED_WIN32) $(PROGRAM_DATA)/nxmap.o
	tools/windows/check $(SHIPPED_WIN32)
	tests/windows/test_check.sh $(abspath $(BUILD)) $(LDFLAGS_WIN32) $(PROGRAM_DATA)/nxmap.o

test-windows-wine: $(SHIPPED_WIN32) $(DIST)/linux/nxmap
	cd rust && $(CARGO_RUN) test --no-run --target i686-pc-windows-gnu $(CARGO_FLAGS)
	for crate in nxmap nxrun nextural-publish; do (cd rust/$$crate && $(CARGO_RUN) test --no-run --target i686-pc-windows-gnu $(CARGO_FLAGS)) || exit 1; done
	tests/windows/test_programs.sh $(abspath $(BUILD))

TEST_TARGETS += test-windows
