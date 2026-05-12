# Rustman

[Bevy](https://bevy.org/) front-end to **Pampuch** grid rules: player queues and turns, monster chase logic, collisions, scoring with `speedModifier`, and multi-level map files. Pure simulation lives in the `rustman` library; the binary wires rendering and input.

## Requirements

- **Rust** toolchain recent enough for **Bevy 0.18** (see [Bevy setup](https://bevy.org/learn/quick-start/getting-started/setup/)).
- This crate is built with **Bevy `default-features = false`** and **X11** only (no Wayland or ALSA in the default dependency set), which helps on minimal Linux installs. To use full Bevy defaults (Wayland, audio, etc.), adjust `Cargo.toml` and install the matching system packages.

## Quick start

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
make run-release ARGS='--map maps/maps.txt'
make run ARGS='--no-monsters'
```

## CLI and maps

| Option / env | Meaning |
|----------------|--------|
| `--map PATH` / `-m PATH` / `--map=PATH` | Map file (multiple levels separated by `---`). |
| `RUSTMAN_MAP` | Same as `--map` if no flag is given. |
| *(default)* | Tries `maps/maps.txt`, then `../maps/maps.txt`. A `maps` symlink to a shared `maps/` directory is a convenient default. |
| `--no-monsters` | Spawn no monsters (debug / calm mode). |

**Controls:** WASD and arrow keys to steer, **Q** to quit.

## Map format

Maps use a text format with metadata lines (`name:`, `material:`, `playerStart:`, `monsterStarts`, `monsters:`, `speedModifier:`), grid rows with `O`/`o`/`0` walls, `-` dots, `P` player, `M` monsters, and levels separated by a `---` line on its own. The `rustman` `map` module implements loading and validation.

## Crate layout

| Module | Role |
|--------|------|
| `movement` | Cardinal directions and grid step deltas. |
| `map` | `GameMap` / `Cell` types and file loading + validation. |
| `actors` | `Player` and `Monster` movement on a map. |
| `gameplay` | `Game`: levels, lives, ticks, collisions, score. |

The binary (`src/main.rs`) only handles Bevy window, fixed timestep (~150 ms per tick), sprites, and keyboard input.

## License

**BSD 2-Clause** (see `../LICENSE` when this crate is part of a larger checkout).
