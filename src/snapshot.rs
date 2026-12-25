//! `--snapshot [DIR]` — visual test mode: render every level's opening board to PNG.
//!
//! Time is paused so fixed ticks cannot move the board between captures; each
//! level is captured one frame after its board is rebuilt. Monster start cells
//! come from an unseeded RNG, so images are visually comparable across runs but
//! not pixel-identical. `tests/snapshots.rs` runs this mode and validates the PNGs.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::{PrimaryWindow, WindowResolution};
use rustman::map::GameMap;

use crate::board::rebuild_board;
use crate::components::BoardEntity;
use crate::layout::compute_tile_for_window;
use crate::resources::{BoardAssets, BoardLayout, GameRes, PacmanMouthCache, PlayerMotion};

pub const DEFAULT_DIR: &str = "target/snapshots";

/// Fixed capture size (physical pixels) so snapshots are comparable between runs.
pub const WINDOW_SIZE: (u32, u32) = (1280, 960);

/// Frames rendered before the first capture, to let pipelines and fonts settle.
const WARMUP_FRAMES: u8 = 3;
/// Frames between rebuilding a board and capturing it. The first frames after a
/// rebuild can still be missing textured tiles (their materials and textures are
/// prepared a frame or two behind the plain sprite pipeline), so give them time.
const SETTLE_FRAMES: u8 = 5;
/// Bail out instead of hanging when a screenshot never arrives.
const MAX_WAIT_FRAMES: u32 = 600;

/// Parse `--snapshot`, `--snapshot=DIR`, or `--snapshot DIR` from argv.
pub fn dir_from_args() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--snapshot" {
            return Some(
                args.next()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from(DEFAULT_DIR)),
            );
        }
        if let Some(rest) = a.strip_prefix("--snapshot=") {
            return Some(PathBuf::from(rest));
        }
    }
    None
}

/// Window used in snapshot mode: fixed, unresizable, DPI-independent.
pub fn window() -> Window {
    Window {
        title: "Rustman — snapshot".into(),
        resolution: WindowResolution::new(WINDOW_SIZE.0, WINDOW_SIZE.1)
            .with_scale_factor_override(1.0),
        resizable: false,
        ..default()
    }
}

pub struct SnapshotPlugin {
    dir: PathBuf,
}

impl SnapshotPlugin {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Nothing requested yet; the next step rebuilds the next level.
    Idle,
    /// Board rebuilt; capture it on the following frame.
    Built,
    /// Screenshot requested; waiting for [`ScreenshotCaptured`].
    Waiting,
}

#[derive(Resource)]
struct SnapshotRun {
    dir: PathBuf,
    next_level: usize,
    phase: Phase,
    warmup: u8,
    settle: u8,
    frames_waiting: u32,
    written: Vec<PathBuf>,
}

impl Plugin for SnapshotPlugin {
    fn build(&self, app: &mut App) {
        let dir = self.dir.clone();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            panic!("snapshot: cannot create {}: {e}", dir.display());
        }
        app.insert_resource(SnapshotRun {
            dir,
            next_level: 0,
            phase: Phase::Idle,
            warmup: WARMUP_FRAMES,
            settle: 0,
            frames_waiting: 0,
            written: Vec::new(),
        })
        .add_systems(Startup, freeze_time)
        .add_systems(Update, drive_snapshots);
    }
}

/// Pause virtual time: the fixed clock feeds on it, so no game ticks advance.
fn freeze_time(mut time: ResMut<Time<Virtual>>) {
    time.pause();
}

#[allow(clippy::too_many_arguments)]
fn drive_snapshots(
    mut commands: Commands,
    mut run: ResMut<SnapshotRun>,
    mut game: ResMut<GameRes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut board_assets: ResMut<BoardAssets>,
    mut layout: ResMut<BoardLayout>,
    mut motion: ResMut<PlayerMotion>,
    mut mouth_cache: ResMut<PacmanMouthCache>,
    q_board: Query<Entity, With<BoardEntity>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
) {
    if run.warmup > 0 {
        run.warmup -= 1;
        return;
    }

    match run.phase {
        Phase::Waiting => {
            run.frames_waiting += 1;
            assert!(
                run.frames_waiting <= MAX_WAIT_FRAMES,
                "snapshot: screenshot never arrived for level {}",
                run.next_level
            );
        }
        Phase::Idle => {
            if run.next_level >= game.0.maps.len() {
                write_index(&run.dir, &game.0.maps);
                println!(
                    "snapshot: {} image(s) in {}",
                    run.written.len(),
                    run.dir.display()
                );
                exit.write(AppExit::Success);
                return;
            }
            let level = run.next_level;
            game.0.load_level(level);
            if let Ok(window) = windows.single() {
                layout.tile = compute_tile_for_window(
                    window,
                    game.0.current_map.width,
                    game.0.current_map.height,
                );
            }
            let tile = layout.tile;
            rebuild_board(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut board_assets,
                &game.0,
                tile,
                &q_board,
                &mut motion,
                &mut mouth_cache,
            );
            run.settle = SETTLE_FRAMES;
            run.phase = Phase::Built;
        }
        Phase::Built => {
            if run.settle > 0 {
                run.settle -= 1;
                return;
            }
            let level = run.next_level;
            let path = run.dir.join(format!("level-{:02}.png", level + 1));
            println!("snapshot: level {} -> {}", level + 1, path.display());
            run.written.push(path.clone());
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path.clone()))
                .observe(on_captured());
            run.next_level += 1;
            run.frames_waiting = 0;
            run.phase = Phase::Waiting;
        }
    }
}

/// Advance to the next level once the renderer hands the image to `save_to_disk`.
fn on_captured() -> impl FnMut(On<ScreenshotCaptured>, ResMut<SnapshotRun>) {
    move |_captured, mut run| {
        run.phase = Phase::Idle;
        run.frames_waiting = 0;
    }
}

/// Self-contained gallery so the exported PNGs are browsable without a tool.
fn write_index(dir: &Path, maps: &[GameMap]) {
    let mut html = String::from(
        "<!doctype html>\n<meta charset=\"utf-8\">\n<title>Rustman snapshots</title>\n\
         <style>body{background:#111;color:#eee;font-family:system-ui,sans-serif;margin:2rem}\
         figure{margin:0 0 2rem}img{max-width:100%;border:1px solid #333}\
         figcaption{margin-top:.4rem;color:#9cf}</style>\n\
         <h1>Rustman — level snapshots</h1>\n",
    );
    for (i, map) in maps.iter().enumerate() {
        html.push_str(&format!(
            "<figure><img src=\"level-{n:02}.png\" alt=\"level {n}\">\
             <figcaption>{n}. {name}</figcaption></figure>\n",
            n = i + 1,
            name = escape_html(&map.name),
        ));
    }
    let path = dir.join("index.html");
    if let Err(e) = std::fs::write(&path, html) {
        eprintln!("snapshot: cannot write {}: {e}", path.display());
    }
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
