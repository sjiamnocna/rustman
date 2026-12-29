//! `--snapshot [DIR]` — visual test mode: play each level a little, then render it.
//!
//! Every level is fast-forwarded through a short random run (the player steers at
//! random into open lanes, the monsters chase) so the capture shows a real
//! mid-game situation: eaten dots, a non-zero score, wandering actors. Time is
//! paused while capturing so fixed ticks cannot move the board again. Spawn
//! cells and the run itself use an unseeded RNG, so images differ between runs;
//! `tests/snapshots.rs` runs this mode and validates the PNGs structurally.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::time::Real;
use bevy::window::{PrimaryWindow, WindowResolution};
use rand::RngExt;
use rustman::gameplay::Game;
use rustman::map::{Cell, GameMap};
use rustman::movement::{ALL_CARDINALS, Direction, direction_delta};

use crate::board::rebuild_board;
use crate::components::BoardEntity;
use crate::constants::TICK_SECS;
use crate::layout::compute_tile_for_window;
use crate::resources::{BoardAssets, BoardLayout, GameRes, PacmanMouthCache, PlayerMotion};

pub const DEFAULT_DIR: &str = "target/snapshots";

/// Fixed capture size (physical pixels) so snapshots are comparable between runs.
pub const WINDOW_SIZE: (u32, u32) = (1280, 960);

/// Frames rendered before the first capture, to let pipelines and fonts settle.
const WARMUP_FRAMES: u8 = 3;
/// Real seconds between rebuilding a board and capturing it. Textured tiles are
/// prepared a frame or two behind the plain sprite pipeline, and a streak's bolt
/// needs its sweep plus its drain (up to ~1.5 s) before the number has landed and
/// the trail is gone; both must be done first.
const SETTLE_SECS: f32 = 1.7;
/// Bail out instead of hanging when a screenshot never arrives.
const MAX_WAIT_FRAMES: u32 = 600;

/// Ticks played before each capture: enough for dots to be eaten, the score to
/// rise and the monsters to spread out; short enough that no level is cleared.
const SIM_MIN_TICKS: u32 = 14;
const SIM_MAX_TICKS: u32 = 44;
/// Chance (in tenths) of taking a new open lane on a given tick.
const SIM_TURN_TENTHS: u32 = 4;
/// Steps of the greedy dot walk used when a level shows no streak number.
const SIM_STREAK_STEPS: i32 = 16;
/// How far from the closest monster a dot pocket should be to be worth walking.
const SIM_SAFE_THREAT: i32 = 5;
/// Shortest run the demo must produce before it settles for a frame.
const SIM_STREAK_MIN: usize = 6;
/// How often the streak demo may reposition and retry.
const SIM_STREAK_ATTEMPTS: u8 = 6;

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
    /// Real-time deadline (seconds) before the built board may be captured.
    settle_at: f32,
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
            settle_at: 0.0,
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

/// Fast-forward the level through a short random run, so the capture is a real
/// mid-game frame (dots eaten, score earned, actors wandering) instead of the
/// pristine opening board.
///
/// The run may lose lives but must never hit game over: that would reload the
/// level and reset its dots, and then the HUD score would no longer equal the
/// dots eaten across the levels played so far.
fn simulate_level(game: &mut Game) {
    let shown_lives = game.lives;
    let mut rng = rand::rng();
    let ticks = rng.random_range(SIM_MIN_TICKS..=SIM_MAX_TICKS);
    let mut now = Instant::now();
    game.lives = 99;
    for _ in 0..ticks {
        // Steer now and then, otherwise the run just hugs one wall.
        if rng.random_range(0..10) < SIM_TURN_TENTHS {
            steer_smartly(game, &mut rng);
        }
        game.update(now);
        now += Duration::from_secs_f32(TICK_SECS);
        if game.bust_paused {
            // Skip the one-second bust pause: never photograph a frozen death.
            now += Duration::from_secs(1);
        }
    }
    ensure_streak(game, &mut now);
    // Settle a respawn that was still pending when the ticks ran out.
    if game.bust_paused || game.life_lost {
        now += Duration::from_secs(1);
        game.update(now);
    }
    let lost = 99 - game.lives;
    game.lives = (shown_lives - lost).clamp(1, shown_lives);
}

/// Make sure the level shows the streak feature: if no run is waiting for its
/// bolt, walk a greedy dot trail and end it, so its number lands when the bolt
/// strikes, and step aside so the frame shows the number instead of the player
/// standing on it.
fn ensure_streak(game: &mut Game, now: &mut Instant) {
    if !game.finished_streaks.is_empty() {
        return;
    }
    walk_streak(game, now);
    if game.finished_streaks.is_empty() {
        walk_streak_alone(game, now);
    }

    let Some((x, y)) = game
        .finished_streaks
        .last()
        .and_then(|run| run.cells.last().copied())
    else {
        return;
    };
    if (x, y) != (game.player.x, game.player.y) {
        return;
    }
    // The number lands under the player, who would swallow it at once; step
    // aside so it stays on the board for the screenshot.
    for dir in ALL_CARDINALS {
        let (dx, dy) = direction_delta(dir);
        let (nx, ny) = (game.player.x + dx, game.player.y + dy);
        if !game.current_map.is_wall(nx, ny) && (nx, ny) != (x, y) {
            game.player.set_direction(dir);
            step(game, now);
            return;
        }
    }
}

/// Fallback for levels whose monsters keep cutting the run short: walk the same
/// trail with the monsters off the board, then put them back where they stood.
fn walk_streak_alone(game: &mut Game, now: &mut Instant) {
    let saved = std::mem::take(&mut game.monsters);
    game.disable_monsters = true;
    // Flush a pending respawn, so it cannot place the monsters again mid-run.
    *now += Duration::from_secs(2);
    game.update(*now);
    *now += Duration::from_secs_f32(TICK_SECS);
    walk_streak(game, now);
    game.disable_monsters = false;
    game.monsters = saved;
    // A monster back on the player or on a number about to land would hide the
    // very things the frame is meant to show.
    let mut avoid: Vec<(i32, i32)> = game
        .finished_streaks
        .iter()
        .filter_map(|run| run.cells.last().copied())
        .collect();
    avoid.push((game.player.x, game.player.y));
    for i in 0..game.monsters.len() {
        if avoid.contains(&(game.monsters[i].x, game.monsters[i].y)) {
            nudge_monster(game, i, &avoid);
        }
    }
}

/// Move one monster to a free neighbouring lane it is not meant to stand on.
fn nudge_monster(game: &mut Game, i: usize, avoid: &[(i32, i32)]) {
    let (mx, my) = (game.monsters[i].x, game.monsters[i].y);
    for dir in ALL_CARDINALS {
        let (dx, dy) = direction_delta(dir);
        let (nx, ny) = (mx + dx, my + dy);
        if game.current_map.is_wall(nx, ny) || avoid.contains(&(nx, ny)) {
            continue;
        }
        game.monsters[i].x = nx;
        game.monsters[i].y = ny;
        return;
    }
}

/// Try to produce one finished streak with a number on the board.
fn walk_streak(game: &mut Game, now: &mut Instant) {
    for _ in 0..SIM_STREAK_ATTEMPTS {
        // Walk to the next dot pocket if this one is eaten out.
        let mut hops = 0;
        while next_dot_step(game).is_none() && hops < 40 {
            let Some(dir) = toward_safe_dot(game) else {
                break;
            };
            game.player.set_direction(dir);
            step(game, now);
            hops += 1;
        }
        let mut steps = 0;
        while steps < SIM_STREAK_STEPS {
            let Some(dir) = next_dot_step(game) else {
                break;
            };
            game.player.set_direction(dir);
            step(game, now);
            steps += 1;
        }
        if game.streak_cells.len() >= SIM_STREAK_MIN {
            // A run ends on the first tick without a dot: that drops the number.
            // Step onto a dot-free lane first, so the ending tick really ends it.
            let mut guard = 0;
            while !game.streak_cells.is_empty() && guard < 6 {
                if let Some(dir) = next_plain_step(game) {
                    game.player.set_direction(dir);
                }
                step(game, now);
                guard += 1;
            }
            break;
        }
        // Too short: hop towards the next pocket and try again.
        let Some(dir) = toward_safe_dot(game) else {
            break;
        };
        game.player.set_direction(dir);
        step(game, now);
    }
}

/// Advance one simulation tick, skipping the one-second bust pause so a death
/// does not eat the demo's step budget.
fn step(game: &mut Game, now: &mut Instant) {
    game.update(*now);
    *now += Duration::from_secs_f32(TICK_SECS);
    if game.bust_paused {
        *now += Duration::from_secs(1);
    }
}

/// First step towards the nearest dot that is at least [`SIM_SAFE_THREAT`] cells
/// away from every monster; falls back to the nearest dot when the board is too
/// crowded for that, so the run has a chance to reach [`SIM_STREAK_MIN`] dots.
fn toward_safe_dot(game: &Game) -> Option<Direction> {
    toward_dot(game, SIM_SAFE_THREAT).or_else(|| toward_nearest_dot(game))
}

/// First step of the shortest path from the player to a dot at least `min_threat`
/// cells away from the closest monster.
fn toward_dot(game: &Game, min_threat: i32) -> Option<Direction> {
    let (w, h) = (
        game.current_map.width as i32,
        game.current_map.height as i32,
    );
    let start = (game.player.x, game.player.y);
    let mut queue = VecDeque::from([start]);
    let mut seen = HashSet::from([start]);
    let mut first_step: HashMap<(i32, i32), Direction> = HashMap::new();
    while let Some((x, y)) = queue.pop_front() {
        for dir in ALL_CARDINALS {
            let (dx, dy) = direction_delta(dir);
            let next = (x + dx, y + dy);
            if seen.contains(&next) || next.0 < 0 || next.1 < 0 || next.0 >= w || next.1 >= h {
                continue;
            }
            if game.current_map.is_wall(next.0, next.1) {
                continue;
            }
            seen.insert(next);
            let step = if (x, y) == start {
                dir
            } else {
                first_step[&(x, y)]
            };
            first_step.insert(next, step);
            let is_dot = game
                .current_map
                .idx(next.0, next.1)
                .is_some_and(|i| game.current_map.cells[i] == Cell::Dot);
            if is_dot && threat_of(game, next) >= min_threat {
                return Some(step);
            }
            queue.push_back(next);
        }
    }
    None
}

/// Manhattan distance from `cell` to the closest monster.
fn threat_of(game: &Game, cell: (i32, i32)) -> i32 {
    game.monsters
        .iter()
        .map(|m| (m.x - cell.0).abs() + (m.y - cell.1).abs())
        .min()
        .unwrap_or(i32::MAX)
}

/// First step of the shortest path from the player to any remaining dot.
fn toward_nearest_dot(game: &Game) -> Option<Direction> {
    let (w, h) = (
        game.current_map.width as i32,
        game.current_map.height as i32,
    );
    let start = (game.player.x, game.player.y);
    let mut queue = VecDeque::from([start]);
    let mut seen = HashSet::from([start]);
    let mut first_step: HashMap<(i32, i32), Direction> = HashMap::new();
    while let Some((x, y)) = queue.pop_front() {
        for dir in ALL_CARDINALS {
            let (dx, dy) = direction_delta(dir);
            let next = (x + dx, y + dy);
            if seen.contains(&next) || next.0 < 0 || next.1 < 0 || next.0 >= w || next.1 >= h {
                continue;
            }
            if game.current_map.is_wall(next.0, next.1) {
                continue;
            }
            seen.insert(next);
            let step = if (x, y) == start {
                dir
            } else {
                first_step[&(x, y)]
            };
            first_step.insert(next, step);
            if game
                .current_map
                .idx(next.0, next.1)
                .is_some_and(|i| game.current_map.cells[i] == Cell::Dot)
            {
                return Some(step);
            }
            queue.push_back(next);
        }
    }
    None
}

/// An open neighbouring lane with no dot left on it (ends a run).
fn next_plain_step(game: &Game) -> Option<Direction> {
    ALL_CARDINALS.into_iter().find(|dir| {
        let (dx, dy) = direction_delta(*dir);
        let (nx, ny) = (game.player.x + dx, game.player.y + dy);
        !game.current_map.is_wall(nx, ny)
            && !game
                .current_map
                .idx(nx, ny)
                .is_some_and(|i| game.current_map.cells[i] == Cell::Dot)
    })
}

/// An open neighbouring lane that still holds a dot, preferring the one farthest
/// from the monsters so the demo run is not cut short by a death.
fn next_dot_step(game: &Game) -> Option<Direction> {
    let mut best: Option<(i32, Direction)> = None;
    for dir in ALL_CARDINALS {
        let (dx, dy) = direction_delta(dir);
        let (nx, ny) = (game.player.x + dx, game.player.y + dy);
        if game.current_map.is_wall(nx, ny)
            || !game
                .current_map
                .idx(nx, ny)
                .is_some_and(|i| game.current_map.cells[i] == Cell::Dot)
        {
            continue;
        }
        let threat = threat_of(game, (nx, ny));
        if best.is_none_or(|(best_threat, _)| threat > best_threat) {
            best = Some((threat, dir));
        }
    }
    best.map(|(_, dir)| dir)
}

/// Pick the next lane: prefer cells that are still dots (so long runs happen),
/// stay away from monsters when possible, and break ties at random.
fn steer_smartly(game: &mut Game, rng: &mut impl RngExt) {
    let (x, y) = (game.player.x, game.player.y);
    let mut options: Vec<(Direction, i32, bool)> = Vec::new();
    for dir in ALL_CARDINALS {
        let (dx, dy) = direction_delta(dir);
        let (nx, ny) = (x + dx, y + dy);
        if game.current_map.is_wall(nx, ny) {
            continue;
        }
        let threat = threat_of(game, (nx, ny));
        let is_dot = game
            .current_map
            .idx(nx, ny)
            .is_some_and(|i| game.current_map.cells[i] == Cell::Dot);
        options.push((dir, threat, is_dot));
    }
    if options.is_empty() {
        return;
    }
    // Prefer safe cells first, then dots, then whatever is left.
    let safe: Vec<(Direction, i32, bool)> = options.iter().copied().filter(|o| o.1 >= 2).collect();
    let pool = if safe.is_empty() { &options } else { &safe };
    let with_dot: Vec<(Direction, i32, bool)> = pool.iter().copied().filter(|o| o.2).collect();
    let pick_from = if with_dot.is_empty() { pool } else { &with_dot };
    let pick = pick_from[rng.random_range(0..pick_from.len())];
    game.player.set_direction(pick.0);
}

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
    real: Res<Time<Real>>,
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
            // One continuous session across levels: the score is the sum of the
            // dots eaten in every level played so far, exactly like a real run.
            game.0.load_level(level);
            simulate_level(&mut game.0);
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
            run.settle_at = real.elapsed_secs() + SETTLE_SECS;
            run.phase = Phase::Built;
        }
        Phase::Built => {
            if real.elapsed_secs() < run.settle_at {
                return;
            }
            let level = run.next_level;
            let path = run.dir.join(format!("level-{:02}.png", level + 1));
            println!(
                "snapshot: level {}/{} -> {} (score {}, bonus {}, dots left {}, rewards {})",
                level + 1,
                game.0.maps.len(),
                path.display(),
                game.0.score,
                game.0.bonus_score,
                game.0.current_map.dots_remaining,
                game.0.rewards.len()
            );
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
