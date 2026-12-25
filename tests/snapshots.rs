//! Visual test: run `rustman --snapshot` and validate the exported level screenshots.
//!
//! Each of the ten baked levels must produce one 1280×960 PNG of its opening
//! board, plus the `index.html` gallery. The images are checked for valid PNG
//! structure and a non-blank frame, not compared pixel-by-pixel: monster start
//! cells come from an unseeded RNG, so the exact pixels vary between runs.
//!
//! The game needs a GPU/display; without `DISPLAY`/`WAYLAND_DISPLAY` or with no
//! wgpu adapter the test reports a skip instead of failing. CI runs it under
//! `xvfb-run` with mesa's software Vulkan driver, so there it is real.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use rustman::map::load_baked_maps;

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
    if !output.status.success() && stderr.contains("Unable to find a GPU") {
        eprintln!("skipping snapshot test: no usable GPU (wgpu found no adapter)");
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
        let (w, h) = (rgb.width() as usize, rgb.height() as usize);
        let distinct: HashSet<[u8; 3]> = (0..w * h)
            .step_by(101)
            .map(|i| rgb.get_pixel((i % w) as u32, (i / w) as u32).0)
            .collect();
        assert!(
            distinct.len() > 8,
            "level {step} ({}) looks blank: only {} distinct colors",
            map.name,
            distinct.len()
        );
    }

    assert!(
        run_dir.join("index.html").is_file(),
        "gallery index.html missing next to the screenshots"
    );

    // Every image is valid, so replace the previous export with this one.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&run_dir, &dir)
        .unwrap_or_else(|e| panic!("cannot publish {}: {e}", dir.display()));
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
