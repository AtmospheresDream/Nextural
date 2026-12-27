NXFILM_CARGO = cd rust/nxfilm && $(CARGO_RUN)

.PHONY: test-nxfilm
test-nxfilm:
	$(NXFILM_CARGO) fmt --check
	$(NXFILM_CARGO) clippy --all-targets $(CARGO_FLAGS) -- -D warnings
	$(NXFILM_CARGO) test $(CARGO_FLAGS)
	$(NXFILM_CARGO) clippy --target i686-pc-windows-gnu $(CARGO_FLAGS) -- -D warnings

TEST_TARGETS += test-nxfilm
