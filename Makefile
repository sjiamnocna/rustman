# Rustman — thin wrappers over the bun scripts in package.json.
# package.json is the single source of truth; the VSCode and Zed tasks call the
# same `bun run <script>` commands. You can also skip make entirely: `bun run test` etc.
#
# Extra arguments after `--` for `run` / `run-release`, e.g. `make run ARGS='--map maps/maps.txt'`

BUN ?= bun
ARGS ?=

.DEFAULT_GOAL := all

.PHONY: help all build release test test-release check clippy fmt fmt-check qa precommit precommit-install clean run run-release doc watch tag-release

help:
	@echo "Rustman Makefile — delegates to package.json scripts via bun (default: make = make all = bun run build)"
	@echo ""
	@echo "  make build              Debug build            (bun run build)"
	@echo "  make release            Release build          (bun run release)"
	@echo "  make test               Run tests              (bun run test)"
	@echo "  make test-release       Run tests in release   (bun run test-release)"
	@echo "  make check              cargo check            (bun run check)"
	@echo "  make clippy             Clippy, warnings denied (bun run clippy)"
	@echo "  make fmt                Apply rustfmt          (bun run fmt)"
	@echo "  make fmt-check          Verify formatting      (bun run fmt-check)"
	@echo "  make qa                 fmt-check + clippy + test (bun run qa)"
	@echo "  make precommit-install  Install git pre-commit hooks (bun run precommit-install)"
	@echo "  make precommit          Run pre-commit on all files   (bun run precommit)"
	@echo "  make tag-release VER=x  Create and push annotated tag vx (bun run tag-release)"
	@echo "  make clean              cargo clean            (bun run clean)"
	@echo "  make run                cargo run -- ARGS      (bun run run)"
	@echo "  make run-release        cargo run --release -- ARGS (bun run run-release)"
	@echo "  make doc                cargo doc --no-deps    (bun run doc)"
	@echo "  make watch              cargo-watch check+test (bun run watch)"
	@echo ""
	@echo "Examples:"
	@echo "  make run ARGS='--no-monsters'"
	@echo "  make run ARGS='--map maps/maps.txt'"

all: build

build:
	$(BUN) run build

release:
	$(BUN) run release

test:
	$(BUN) run test

test-release:
	$(BUN) run test-release

check:
	$(BUN) run check

clippy:
	$(BUN) run clippy

fmt:
	$(BUN) run fmt

fmt-check:
	$(BUN) run fmt-check

qa:
	$(BUN) run qa

precommit-install:
	$(BUN) run precommit-install

precommit:
	$(BUN) run precommit

clean:
	$(BUN) run clean

run:
	$(BUN) run run -- $(ARGS)

run-release:
	$(BUN) run run-release -- $(ARGS)

doc:
	$(BUN) run doc

watch:
	$(BUN) run watch

# Example: make tag-release VER=0.1.0
tag-release:
	@test -n "$(VER)" || { echo "Usage: make tag-release VER=0.1.0"; exit 1; }
	VER=$(VER) $(BUN) run tag-release
