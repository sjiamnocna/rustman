//! `.tok` procedural token rasterizer (build-time only).

use super::{MAX_TOKEN_EDGE, put};

enum TokOp {
    Disk {
        x: i32,
        y: i32,
        r: i32,
        rgba: [u8; 4],
    },
    Rect {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        rgba: [u8; 4],
    },
}

pub fn rasterize_tok(text: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let mut size = 16u32;
    let mut ops: Vec<TokOp> = Vec::new();
    for (lineno, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let cmd = parts.next().unwrap_or("");
        if cmd.eq_ignore_ascii_case("rustman-token") || cmd == "size" {
            let s: u32 = parts
                .next()
                .ok_or_else(|| format!(".tok line {}: missing size", lineno + 1))?
                .parse()
                .map_err(|_| format!(".tok line {}: bad size", lineno + 1))?;
            if !(1..=MAX_TOKEN_EDGE).contains(&s) {
                return Err(format!(".tok size {s} out of range 1..={MAX_TOKEN_EDGE}"));
            }
            size = s;
            continue;
        }
        if cmd.eq_ignore_ascii_case("disk") {
            let nums = parse_nums(parts, 7, lineno + 1)?;
            ops.push(TokOp::Disk {
                x: nums[0],
                y: nums[1],
                r: nums[2],
                rgba: [nums[3] as u8, nums[4] as u8, nums[5] as u8, nums[6] as u8],
            });
            continue;
        }
        if cmd.eq_ignore_ascii_case("rect") {
            let nums = parse_nums(parts, 8, lineno + 1)?;
            ops.push(TokOp::Rect {
                x: nums[0],
                y: nums[1],
                w: nums[2],
                h: nums[3],
                rgba: [nums[4] as u8, nums[5] as u8, nums[6] as u8, nums[7] as u8],
            });
            continue;
        }
        return Err(format!(
            ".tok line {}: unknown command {cmd:?} (use disk/rect/size)",
            lineno + 1
        ));
    }

    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for op in ops {
        match op {
            TokOp::Disk { x, y, r, rgba: c } => {
                let r2 = r * r;
                for py in 0..size as i32 {
                    for px in 0..size as i32 {
                        let dx = px - x;
                        let dy = py - y;
                        if dx * dx + dy * dy <= r2 {
                            put(&mut rgba, size, px as u32, py as u32, c);
                        }
                    }
                }
            }
            TokOp::Rect {
                x,
                y,
                w,
                h,
                rgba: c,
            } => {
                for py in y..y + h {
                    for px in x..x + w {
                        if px >= 0 && py >= 0 && (px as u32) < size && (py as u32) < size {
                            put(&mut rgba, size, px as u32, py as u32, c);
                        }
                    }
                }
            }
        }
    }
    Ok((size, size, rgba))
}

fn parse_nums<'a>(
    parts: impl Iterator<Item = &'a str>,
    n: usize,
    line: usize,
) -> Result<Vec<i32>, String> {
    let mut out = Vec::with_capacity(n);
    for p in parts {
        out.push(
            p.parse()
                .map_err(|_| format!(".tok line {line}: bad number {p:?}"))?,
        );
    }
    if out.len() != n {
        return Err(format!(
            ".tok line {line}: expected {n} numbers, got {}",
            out.len()
        ));
    }
    Ok(out)
}
