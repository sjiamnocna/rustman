# Rustman

[Bevy](https://bevy.org/) front-end to **Pampuch** grid rules: player queues and turns, monster chase logic, collisions, scoring with `speedModifier`, and multi-level maps. Pure simulation lives in the `rustman` library; the binary wires rendering and input.

Map packs live in `maps/maps.txt`. On every `cargo build`, **`build.rs` validates each level** (reachable dots, monster spacing, safe exit before first contact, matching sizes, …) and only then **bakes** the pack into the binary. Any unplayable level fails compilation — it never ships in the binary.

### Dot tokens (logos / custom pellets)

| Source | Use |
|--------|-----|
| `dotToken: tokens/logo.bmp` | Path **relative to `maps/`** — that level’s `-` cells use this file |
| `maps/tokens/default.bmp` | App-wide fallback when a level omits `dotToken` |
| (none / missing default) | Built-in yellow pellet |

Supported files: `.tok` (tiny vector), `.svg`, `.bmp`, `.png`, `.ico`. Baked at compile time to RGBA ≤32×32 with a **transparent margin** around the artwork so logos do not cover the whole cell. See `maps/tokens/README.md`.

## Requirements

- **Rust 1.100+** (see `rust-toolchain.toml`; Bevy 0.18 — [setup](https://bevy.org/learn/quick-start/getting-started/setup/)).
- Linux windowing: Bevy with **`x11` + `wayland`** (no ALSA audio in the feature set). On Debian/Ubuntu build deps include `libx11-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libudev-dev`, `pkg-config` (see [Bevy Linux deps](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md)).

## Download

Prebuilt binaries are attached to [GitHub Releases](https://github.com/sjiamnocna/rustman/releases):

| Asset | Platform |
|-------|----------|
| `rustman-x86_64-unknown-linux-gnu` (+ `.tar.gz`) | **Linux x86_64** (X11 + Wayland) — primary; needs glibc ≥ 2.35 (Ubuntu 22.04+) |
| `rustman-x86_64-pc-windows-msvc.exe` (+ `.zip`) | Windows x86_64 |
| `rustman-aarch64-apple-darwin` (+ `.tar.gz`) | macOS Apple Silicon |
| `rustman-x86_64-apple-darwin` (+ `.tar.gz`) | macOS Intel |
| `SHA256SUMS.txt` | checksums |

```bash
# Linux
chmod +x rustman-x86_64-unknown-linux-gnu
./rustman-x86_64-unknown-linux-gnu
```

**CI:**
- **QA** — fmt / clippy / tests on Linux
- **Build** — Linux + Windows + macOS on every PR / `main` push; the [`latest`](https://github.com/sjiamnocna/rustman/releases/tag/latest) release is updated **only after all three platform builds succeed**
- **Release** — `v*` tags publish a versioned [GitHub Release](https://github.com/sjiamnocna/rustman/releases) **only after** Linux + Windows + macOS builds all succeed


## Quick start (from source)

```bash
cd rustman
cargo run --release
```

Or use the **Makefile** (from this directory):

| Command | Effect |
|--------|--------|
| `make` / `make build` | Debug build |
| `make release` | Release build |
| `make test` | Run tests |
| `make check` | Fast compile check |
| `make run` | `cargo run` |
| `make run-release` | `cargo run --release` |
| `make help` | List all targets |

Pass binary flags after `ARGS`:

```bash
make run ARGS='--no-monsters'
make run-release ARGS='--map maps/maps.txt'   # optional override
```

## CLI and maps

| Option / env | Meaning |
|----------------|--------|
| *(default)* | Uses the map pack **embedded at build time** from `maps/maps.txt`. |
| `--map PATH` / `-m PATH` / `--map=PATH` | Optional override: load a map file instead of the baked pack. |
| `RUSTMAN_MAP` | Same as `--map` when no flag is given. |
| `--no-monsters` | Spawn no monsters (debug / calm mode). |

**Controls:** WASD and arrow keys to steer, **Q** to quit.

## Map format

Maps use a text format with metadata lines (`name:`, `material:`, `dotToken:`, `playerStart:`, `monsterStarts`, `monsters:`, `speedModifier:`), grid rows with `O`/`o`/`0` walls, `-` dots, `P` player, `M` monsters, and levels separated by a `---` line on its own. The `rustman` `map` module implements loading and validation.

## Crate layout

| Module | Role |
|--------|------|
| `movement` | Cardinal directions and grid step deltas. |
| `map` | `GameMap` / `Cell` types and file loading + validation. |
| `actors` | `Player` and `Monster` movement on a map. |
| `gameplay` | `Game`: levels, lives, ticks, collisions, score. |

The binary (`src/main.rs`) only handles Bevy window, fixed timestep (~310 ms per tick), sprites, and keyboard input.

## License

**MIT** — see [`LICENSE`](LICENSE).
