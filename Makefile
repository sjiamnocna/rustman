# Rustman — common Cargo workflows (invoke from this directory).

.DEFAULT_GOAL := all

.PHONY: help all build release test test-release check clippy fmt fmt-check qa precommit precommit-install clean run run-release doc watch tag-release

CARGO ?= cargo
# Extra arguments after `--` for `run` / `run-release`, e.g. `make run ARGS='--map maps/maps.txt'`
ARGS ?=

help:
	@echo "Rustman Makefile (default: make = make all = debug build)"
	@echo ""
	@echo "  make build              Debug build"
	@echo "  make release            Release build"
	@echo "  make test               Run tests"
	@echo "  make test-release       Run tests in release mode"
	@echo "  make check              cargo check (fast compile check)"
	@echo "  make clippy             Clippy with warnings denied"
	@echo "  make fmt                Apply rustfmt"
	@echo "  make fmt-check          Verify formatting (CI-style)"
	@echo "  make qa                 fmt-check + clippy + test"
	@echo "  make precommit-install  Install git pre-commit hooks"
	@echo "  make precommit          Run pre-commit on all files"
	@echo "  make tag-release VER=x  Create and push annotated tag vVER (Linux/Windows/macOS release assets)"
	@echo "  make clean              cargo clean"
	@echo "  make run                cargo run -- ARGS"
	@echo "  make run-release        cargo run --release -- ARGS"
	@echo "  make doc                cargo doc --no-deps"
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
	$(CARGO) fmt --all

fmt-check:
	$(CARGO) fmt --all -- --check

qa: fmt-check clippy test

precommit-install:
	@command -v pre-commit >/dev/null 2>&1 || { echo "Install pre-commit: pipx install pre-commit / apt install pre-commit"; exit 1; }
	pre-commit install

precommit:
	@command -v pre-commit >/dev/null 2>&1 || { echo "Install pre-commit: pipx install pre-commit / apt install pre-commit"; exit 1; }
	pre-commit run --all-files

# Example: make tag-release VER=0.1.0
tag-release:
	@test -n "$(VER)" || { echo "Usage: make tag-release VER=0.1.0"; exit 1; }
	git tag -a "v$(VER)" -m "Release v$(VER)"
	git push origin "v$(VER)"

clean:
	$(CARGO) clean


run-release:
	$(CARGO) run --release -- $(ARGS)

doc:
	$(CARGO) doc --no-deps

watch:
	@command -v cargo-watch >/dev/null 2>&1 || { echo "Install cargo-watch: cargo install cargo-watch"; exit 1; }
	cargo-watch -x check -x test
