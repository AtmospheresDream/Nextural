NXRUN_CARGO = cd rust/nxrun && $(CARGO_RUN)

.PHONY: test-nxrun
test-nxrun:
	$(NXRUN_CARGO) fmt --check
	$(NXRUN_CARGO) clippy --all-targets $(CARGO_FLAGS) -- -D warnings
	$(NXRUN_CARGO) test $(CARGO_FLAGS)
	$(NXRUN_CARGO) clippy --target i686-pc-windows-gnu $(CARGO_FLAGS) -- -D warnings

TEST_TARGETS += test-nxrun
