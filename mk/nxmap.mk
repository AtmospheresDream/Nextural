NXMAP_DIR := rust/nxmap
NXMAP_TOOL := $(BUILD)/tools/nxmap
NXMAP_SRCS := $(shell find $(NXMAP_DIR) -type f)
NXMAP_CARGO = cd $(NXMAP_DIR) && $(CARGO_RUN)

$(NXMAP_TOOL): $(NXMAP_SRCS) $$(RUST_SRCS) mk/nxmap.mk
	@mkdir -p $(dir $@)
	$(NXMAP_CARGO) build --release $(CARGO_FLAGS)
	cp $(RUST_TARGET_DIR)/release/nxmap $@

.PHONY: nxmap test-nxmap
nxmap: $(NXMAP_TOOL)

test-nxmap: $(NXMAP_TOOL)
	$(NXMAP_CARGO) fmt --check
	$(NXMAP_CARGO) clippy --all-targets $(CARGO_FLAGS) -- -D warnings
	$(NXMAP_CARGO) test --release $(CARGO_FLAGS)

TEST_TARGETS += test-nxmap
