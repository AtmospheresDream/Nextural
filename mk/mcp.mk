MCP_DIR := rust/nextural-mcp
MCP_TOOL := $(BUILD)/tools/nextural-mcp
MCP_SRCS := $(shell find $(MCP_DIR) rust/nxrun rust/nxmap/src rust/nxmap/Cargo.toml docs/sdk docs/spec docs/design sdk examples VERSION -type f 2>/dev/null)
MCP_CARGO = cd $(MCP_DIR) && $(CARGO_RUN)

$(MCP_TOOL): $(MCP_SRCS) $(wildcard rust/nxmap/catalogue/*) $$(RUST_SRCS) mk/mcp.mk
	@mkdir -p $(dir $@)
	$(MCP_CARGO) build --release $(CARGO_FLAGS)
	cp $(RUST_TARGET_DIR)/release/nextural-mcp $@

.PHONY: tools test-mcp test-mcp-game
tools: $(MCP_TOOL) $(BUILD)/tools/nextural-check

test-mcp: tools
	$(MCP_CARGO) fmt --check
	$(MCP_CARGO) clippy --all-targets $(CARGO_FLAGS) -- -D warnings
	$(MCP_CARGO) test $(CARGO_FLAGS)

test-mcp-game: tools
	$(MCP_CARGO) test $(CARGO_FLAGS) --test session -- --ignored --nocapture

TEST_TARGETS += test-mcp
