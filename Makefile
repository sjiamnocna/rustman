# Rustman — common Cargo workflows (invoke from this directory).

.DEFAULT_GOAL := all

.PHONY: help all build release test test-release check clippy fmt fmt-check clean run run-release doc watch

CARGO ?= cargo
# Extra arguments after `--` for `run` / `run-release`, e.g. `make run ARGS='--map ../maps/maps.txt'`
ARGS ?=

help:
	@echo "Rustman Makefile (default: make = make all = debug build)"
	@echo ""
	@echo "  make build          Debug build"
	@echo "  make release        Release build"
	@echo "  make test           Run tests"
	@echo "  make test-release   Run tests in release mode"
	@echo "  make check          cargo check (fast compile check)"
	@echo "  make clippy         Clippy with warnings denied"
	@echo "  make fmt            Apply rustfmt"
	@echo "  make fmt-check      Verify formatting (CI-style)"
	@echo "  make clean          cargo clean"
	@echo "  make run            cargo run -- ARGS"
	@echo "  make run-release    cargo run --release -- ARGS"
	@echo "  make doc            cargo doc --no-deps"
	@echo ""
	@echo "Examples:"
	@echo "  make run ARGS='--no-monsters'"
	@echo "  make run ARGS='--map maps/maps.txt'"

all: build

run:
	$(CARGO) run -- $(ARGS)

build:
	$(CARGO) build

release:
	$(CARGO) build --release

test:
	$(CARGO) test

test-release:
	$(CARGO) test --release

check:
	$(CARGO) check

clippy:
	$(CARGO) clippy --all-targets -- -D warnings

fmt:
	$(CARGO) fmt

fmt-check:
	$(CARGO) fmt -- --check

clean:
	$(CARGO) clean


run-release:
	$(CARGO) run --release -- $(ARGS)

doc:
	$(CARGO) doc --no-deps

watch:
	@command -v cargo-watch >/dev/null 2>&1 || { echo "Install cargo-watch: cargo install cargo-watch"; exit 1; }
	cargo-watch -x check -x test
