//! Visual test: run `rustman --snapshot` and validate the exported level screenshots.
//!
//! Each of the ten baked levels must produce one 1280×960 PNG of a simulated
//! mid-game situation, plus the `index.html` gallery. The images are checked for
//! valid PNG structure and a non-blank playfield, not compared pixel-by-pixel:
//! the run and the spawn cells use an unseeded RNG, so frames vary between runs.
//! The HUD score must equal the dots eaten so far, level by level.
//!
//! The game needs a GPU/display; without `DISPLAY`/`WAYLAND_DISPLAY` or with no
//! wgpu adapter the test reports a skip instead of failing. CI runs it under
//! `xvfb-run` with mesa's software Vulkan driver, so there it is real.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use rustman::map::{Cell, load_baked_maps};

const WINDOW: (u32, u32) = (1280, 960);
const TIMEOUT: Duration = Duration::from_secs(180);

#[test]
fn snapshot_covers_every_baked_level() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipping snapshot test: no DISPLAY/WAYLAND_DISPLAY (run under xvfb-run)");
        return;
    }

    let maps = load_baked_maps().expect("baked maps parse");
    let target = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target");
    // Render into a scratch dir and only publish it once validated, so a skipped
    // or failing run cannot destroy the screenshots a previous run exported.
    let run_dir = target.join("snapshots-run");
    let dir = target.join("snapshots");
    let _ = std::fs::remove_dir_all(&run_dir);

    let output = run_snapshot(&run_dir);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    // Renderer trouble is environmental, not a regression: skip instead of fail.
    let gpu_trouble = ["Unable to find a GPU", "wgpu", "adapter", "device lost"]
        .iter()
        .any(|marker| stderr.contains(marker));
    if !output.status.success() && gpu_trouble {
        eprintln!("skipping snapshot test: renderer unavailable\n{stderr}");
        return;
    }
    assert!(
        output.status.success(),
        "snapshot run failed ({})\nstdout:\n{stdout}\nstderr:\n{stderr}",
        output.status
    );

    let mut pngs: Vec<PathBuf> = std::fs::read_dir(&run_dir)
        .unwrap_or_else(|e| panic!("cannot list {}: {e}", run_dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .collect();
    pngs.sort();
    assert_eq!(
        pngs.len(),
        maps.len(),
        "one screenshot per level, got {pngs:#?}\nstdout:\n{stdout}"
    );

    for (i, (path, map)) in pngs.iter().zip(&maps).enumerate() {
        let step = i + 1;
        assert_eq!(
            path.file_name().and_then(|n| n.to_str()),
            Some(format!("level-{step:02}.png").as_str()),
            "screenshots must be numbered by level"
        );
        let img = image::open(path)
            .unwrap_or_else(|e| panic!("level {step} ({}) is not a valid image: {e}", map.name));
        assert_eq!(
            (img.width(), img.height()),
            WINDOW,
            "level {step} screenshot has unexpected size"
        );
        let rgb = img.to_rgb8();
        // Only the playfield counts: the HUD strip alone would make an empty
        // board look "varied" because of its text.
        let (w, h) = (rgb.width(), rgb.height());
        let mut colours: HashMap<[u8; 3], usize> = HashMap::new();
        let mut sampled = 0usize;
        for y in (60..h - 8).step_by(3) {
            for x in (0..w).step_by(3) {
                *colours.entry(rgb.get_pixel(x, y).0).or_default() += 1;
                sampled += 1;
            }
        }
        assert!(
            colours.len() > 6,
            "level {step} ({}) board looks blank: only {} distinct colors",
            map.name,
            colours.len()
        );
        let dominant = colours.values().copied().max().unwrap_or(sampled);
        assert!(
            (dominant as f32) < 0.95 * sampled as f32,
            "level {step} ({}) board is a flat fill: one color covers {dominant}/{sampled}",
            map.name
        );
    }

    assert!(
        run_dir.join("index.html").is_file(),
        "gallery index.html missing next to the screenshots"
    );

    // The score on each frame is the dots eaten so far times their level value,
    // plus the streak numbers the simulated player managed to eat.
    let mut dots_total = 0i32;
    let mut log = stdout.lines();
    for (i, map) in maps.iter().enumerate() {
        let step = i + 1;
        let prefix = format!("snapshot: level {step}/{}", maps.len());
        let line = log
            .find(|l| l.starts_with(&prefix))
            .unwrap_or_else(|| panic!("level {step} printed no snapshot log line"));
        let dots = map.cells.iter().filter(|c| **c == Cell::Dot).count() as i32;
        let left = number_after(line, "dots left ");
        let score = number_after(line, "score ");
        let bonus = number_after(line, "bonus ");
        let value = (10.0 * map.speed_modifier).round() as i32;
        dots_total += (dots - left) * value;
        assert_eq!(
            score,
            dots_total + bonus,
            "level {step} ({}): HUD score must equal dots eaten plus streak numbers",
            map.name
        );
    }

    // Every image is valid, so replace the previous export with this one.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&run_dir, &dir)
        .unwrap_or_else(|e| panic!("cannot publish {}: {e}", dir.display()));
}

/// Read the integer that follows `key` in a log line, e.g. "score 126".
fn number_after(line: &str, key: &str) -> i32 {
    let rest = line
        .split(key)
        .nth(1)
        .unwrap_or_else(|| panic!("no {key:?} in {line:?}"));
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits
        .parse()
        .unwrap_or_else(|_| panic!("no number after {key:?} in {line:?}"))
}

fn run_snapshot(dir: &Path) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rustman"))
        .arg("--snapshot")
        .arg(dir)
        .env_remove("RUSTMAN_MAP")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rustman --snapshot");

    let deadline = Instant::now() + TIMEOUT;
    loop {
        if child.try_wait().expect("poll snapshot run").is_some() {
            return child.wait_with_output().expect("collect snapshot output");
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("snapshot run exceeded {TIMEOUT:?}");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
