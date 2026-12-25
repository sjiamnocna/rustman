# Rustman

Pac-Man–style maze game in [Bevy](https://bevy.org/). Grid rules follow classic **Pampuch** (Zoner): steer, chase, collide, clear dots, next level.

Maps are validated and **baked into the binary** at compile time. Unplayable levels fail the build.

## Play

- Downloads: [GitHub Releases](https://github.com/sjiamnocna/rustman/releases) (`latest` or a `v*` tag)
- Linux needs glibc ≥ 2.35 (Ubuntu 22.04+)
- **WASD** / arrows — move · **Q** — quit · **F2** — restart (confirm)

```bash
chmod +x rustman-x86_64-unknown-linux-gnu
./rustman-x86_64-unknown-linux-gnu
```

Optional flags: `--no-monsters` · `--map path/to/maps.txt`

## Build from source

- Rust **1.100+** (see `rust-toolchain.toml`)
- Linux deps: `pkg-config libx11-dev libwayland-dev libxkbcommon-dev libudev-dev`

```bash
bun run run-release
# or: cargo run --release
```

Useful: `bun run test` · `bun run qa` · `bun run run -- --no-monsters`

## Maps & tokens

- Levels: `maps/maps.txt` (`---` between levels)
- Grid: `O` wall · `-` dot · `P` player · `M` monster
- Optional headers: `name:` · `material:` · `dotToken:` · `speedModifier:`
- Dot art (`dotToken:`): `.svg` · `.tok` · `.bmp` · `.png` · `.ico` under `maps/` — details in `maps/tokens/README.md`

## License

MIT — see [`LICENSE`](LICENSE).
