PUBLISH_DIR := rust/nextural-publish
PUBLISH_TOOL := $(BUILD)/tools/nextural-publish
PUBLISH_SRCS := $(shell find $(PUBLISH_DIR) rust/nxrun rust/nxfilm rust/nxmap/src rust/nxmap/Cargo.toml VERSION -type f)
PUBLISH_CARGO = cd $(PUBLISH_DIR) && $(CARGO_RUN)

$(PUBLISH_TOOL): $(PUBLISH_SRCS) $$(RUST_SRCS) mk/publish.mk
	@mkdir -p $(dir $@)
	$(PUBLISH_CARGO) build --release $(CARGO_FLAGS)
	cp $(RUST_TARGET_DIR)/release/nextural-publish $@

.PHONY: test-publish
tools: $(PUBLISH_TOOL)

test-publish:
	$(PUBLISH_CARGO) fmt --check
	$(PUBLISH_CARGO) clippy --all-targets $(CARGO_FLAGS) -- -D warnings
	$(PUBLISH_CARGO) test $(CARGO_FLAGS)
	$(PUBLISH_CARGO) clippy --target i686-pc-windows-gnu $(CARGO_FLAGS) -- -D warnings

TEST_TARGETS += test-publish
