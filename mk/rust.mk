CARGO ?= cargo
RUST_TARGET_DIR := $(abspath $(BUILD))/rust
RUST_SRCS := $(shell find rust/src third_party/ed25519-compact -name '*.rs') third_party/ed25519-compact/Cargo.toml rust/Cargo.toml rust/Cargo.lock rust/rust-toolchain.toml
RUST_NATIVE_LIB := $(RUST_TARGET_DIR)/release/libnxparse.a
RUST_WIN32_LIB := $(RUST_TARGET_DIR)/i686-pc-windows-gnu/release/libnxparse.a
RUST_NATIVE_LDLIBS := $(RUST_NATIVE_LIB) -lgcc_s -lutil -lrt -lpthread -lm -ldl
RUST_WIN32_LDLIBS := $(RUST_WIN32_LIB) -lkernel32 -lntdll -luserenv -lws2_32 -lbcrypt -ldbghelp
CARGO_FLAGS := --offline --locked --target-dir $(RUST_TARGET_DIR)
RUST_REMAP := --remap-path-prefix=$(HOME)=home --remap-path-prefix=$(or $(CARGO_HOME),$(HOME)/.cargo)/registry/src=crates --remap-path-prefix=$(CURDIR)=nextural
CARGO_RUN := RUSTFLAGS="$(RUST_REMAP)" nice -n 10 $(CARGO)
CARGO_STATIC := RUSTFLAGS="$(RUST_REMAP) -Ctarget-feature=+crt-static" nice -n 10 $(CARGO)
CARGO_WIN32 = RUSTFLAGS="$(RUST_REMAP) -Clink-arg=$(LDFLAGS_WIN32) -Clink-arg=$(1)$(PROGRAM_DATA)/$(2).o" nice -n 10 $(CARGO)

$(RUST_NATIVE_LIB): $(RUST_SRCS)
	cd rust && $(CARGO_RUN) build --release $(CARGO_FLAGS)

$(RUST_WIN32_LIB): $(RUST_SRCS)
	cd rust && $(CARGO_RUN) build --release --target i686-pc-windows-gnu $(CARGO_FLAGS)

FLOORS_SRCS := $(RUST_SRCS) $(shell find rust/nxmap/src -name '*.rs') rust/nxmap/Cargo.toml rust/nxmap/Cargo.lock
FLOORS_NATIVE_LIB := $(RUST_TARGET_DIR)/release/libnxmap.a
FLOORS_WIN32_LIB := $(RUST_TARGET_DIR)/i686-pc-windows-gnu/release/libnxmap.a
FLOORS_NATIVE_LDLIBS := $(subst $(RUST_NATIVE_LIB),$(FLOORS_NATIVE_LIB),$(RUST_NATIVE_LDLIBS))
FLOORS_WIN32_LDLIBS := $(subst $(RUST_WIN32_LIB),$(FLOORS_WIN32_LIB),$(RUST_WIN32_LDLIBS))
FLOORS_CARGO = cd rust/nxmap && CARGO_PROFILE_RELEASE_PANIC=abort $(CARGO_RUN) rustc --release --lib --crate-type staticlib $(CARGO_FLAGS)

$(FLOORS_NATIVE_LIB): $(FLOORS_SRCS)
	$(FLOORS_CARGO)

$(FLOORS_WIN32_LIB): $(FLOORS_SRCS)
	$(FLOORS_CARGO) --target i686-pc-windows-gnu

test-rust: $(RUST_NATIVE_LIB) $(RUST_WIN32_LIB)
	cd rust && $(CARGO_RUN) fmt --check
	cd rust && $(CARGO_RUN) clippy --all-targets $(CARGO_FLAGS) -- -D warnings
	cd rust && $(CARGO_RUN) test $(CARGO_FLAGS)
	cd rust && $(CARGO_RUN) clippy --target i686-pc-windows-gnu $(CARGO_FLAGS) -- -D warnings

TEST_TARGETS += test-rust
WIN32_TARGETS += $(RUST_WIN32_LIB)
