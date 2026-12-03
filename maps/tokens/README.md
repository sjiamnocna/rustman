# Dot tokens

Custom collectible sprites for `-` cells.

## Map metadata

```
dotToken: tokens/logo.bmp
```

Path is **relative to `maps/`** (not a type name). Examples:

- `tokens/logo.bmp`
- `tokens/star.tok`
- `tokens/quizdo.svg`
- `branding/level1.png`

App-wide fallback when a level omits `dotToken`: `tokens/default.bmp` (or `.png` / `.tok` / `.ico` / `.svg` — bake looks for `tokens/default.bmp` by default; rename/copy as needed).

## Formats

| Extension | Notes |
|-----------|--------|
| `.tok` | Tiny vector DSL (`disk` / `rect`) — preferred, very small |
| `.svg` | Vector; rasterized at bake time with `resvg` (shapes/gradients; system fonts optional) |
| `.bmp` / `.png` / `.ico` | Bitmaps; alpha is preserved |

At **compile time** each referenced file is:

1. Decoded / rasterized
2. Centered on a **transparent** square (alpha margin around the art)
3. Embedded as RGBA ≤ 32×32 in the binary

Opaque rectangular logos therefore do not fill the whole cell.

## `.tok` format

```
size 16
disk <x> <y> <r> <R> <G> <B> <A>
rect <x> <y> <w> <h> <R> <G> <B> <A>
```

Backdrop is transparent; only drawn shapes are opaque.
