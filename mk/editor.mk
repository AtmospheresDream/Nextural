EDITOR_DIR := editor
EDITOR_SRCS := $(shell find $(EDITOR_DIR) rust/nxmap rust/nxrun rust/src third_party/ed25519-compact third_party/luau -type f) sdk/nextural.d.luau
EDITOR_CARGO = cd $(EDITOR_DIR) && $(CARGO_RUN)
SDL3_DIR ?= $(abspath $(BUILD))/sdl3
export SDL3_DIR

$(BUILD)/editor/quarry: $(EDITOR_SRCS) mk/editor.mk $(SDL3_DIR)/linux/libSDL3.a
	@mkdir -p $(dir $@)
	$(EDITOR_CARGO) build --release $(CARGO_FLAGS)
	$(EDITOR_DIR)/tests/links $(RUST_TARGET_DIR)/release/quarry
	cp $(RUST_TARGET_DIR)/release/quarry $@

$(BUILD)/editor/quarry.exe: $(EDITOR_SRCS) mk/editor.mk $(SDL3_DIR)/windows32/lib/libSDL3.a $(PROGRAM_DATA)/quarry.o
	@mkdir -p $(dir $@)
	cd $(EDITOR_DIR) && $(call CARGO_WIN32,../,quarry) build --release --target i686-pc-windows-gnu $(CARGO_FLAGS)
	tools/windows/check $(RUST_TARGET_DIR)/i686-pc-windows-gnu/release/quarry.exe
	cp $(RUST_TARGET_DIR)/i686-pc-windows-gnu/release/quarry.exe $@

$(SDL3_DIR)/linux/libSDL3.a:
	$(EDITOR_DIR)/sdl3/build linux

$(SDL3_DIR)/windows32/lib/libSDL3.a:
	$(EDITOR_DIR)/sdl3/build windows32

.PHONY: editor editor-windows test-editor test-editor-window test-editor-wake
editor: $(BUILD)/editor/quarry
editor-windows: $(BUILD)/editor/quarry.exe

test-editor: $(SDL3_DIR)/linux/libSDL3.a
	$(EDITOR_CARGO) fmt --check
	$(EDITOR_CARGO) clippy --all-targets $(CARGO_FLAGS) -- -D warnings
	$(EDITOR_CARGO) test --release $(CARGO_FLAGS)

test-editor-wake: $(SDL3_DIR)/linux/libSDL3.a
	$(EDITOR_CARGO) test --release $(CARGO_FLAGS) --lib --config 'target."cfg(unix)".runner = ["./tests/stage", "1280x720"]' -- --ignored --exact window::tests::threads_may_wake_a_window_that_closes

test-editor-window: $(BUILD)/editor/quarry test-editor-wake
	$(EDITOR_DIR)/tests/run $<
