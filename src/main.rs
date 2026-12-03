//! Bevy binary: window, sprites, input. Systems take many params by design.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::path::PathBuf;
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::input::InputSystems;
use bevy::math::primitives::CircularSector;
use bevy::mesh::{Indices, Meshable};
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;
use bevy::ui::widget::Text as UiText;
use bevy::window::PrimaryWindow;
use bevy::winit::{UpdateMode, WinitSettings};
use rustman::{
    dot_tokens::{resolve_dot_token, solid_pellet_material, token_material},
    gameplay::Game,
    map::{Cell, GameMap, load_baked_maps, load_maps_from_file},
    movement::Direction,
    wall_materials::wall_material_handle,
};

/// Tunables (frame pacing, etc.).
mod settings {
    /// Rough maximum updates per second when the window is **not** focused (`WinitSettings::unfocused_mode`).
    /// Focused play uses `UpdateMode::Continuous`.
    pub const TARGET_FPS: f32 = 30.0;
}

/// Mesh sizes are authored as if one cell = this many world units; runtime `BoardLayout::tile` scales sprites.
const REF_TILE: f32 = 20.0;
/// Grid simulation step (seconds).
const TICK_SECS: f32 = 0.31;
/// Small top margin when fitting the maze; the status bar is UI overlay, not world-space.
const HUD_TOP_RESERVE: f32 = 16.0;

/// Pac-Man body radius in authored mesh units (`REF_TILE` space).
const PACMAN_MESH_RADIUS: f32 = REF_TILE * 0.35;
/// Mouth opening oscillates around ~30° (user request) with this amplitude (degrees).
const PACMAN_MOUTH_SWING_RAD: f32 = 22.0 * (PI / 180.0);
const PACMAN_MOUTH_CENTER_RAD: f32 = 30.0 * (PI / 180.0);
const PACMAN_CHEW_HZ: f32 = 7.0;
const PACMAN_ARC_RESOLUTION: u32 = 28;
/// Wedge angle (radians) when not eating a dot on the current slide — almost closed.
const PACMAN_MOUTH_CLOSED_RAD: f32 = 0.11;
/// Quantize mouth rebuilds so we don't upload a new mesh every frame.
const PACMAN_MOUTH_QUANT: f32 = 0.04;

/// Default pellet size in authored mesh units (`REF_TILE` space).
const DOT_PELLET_SIZE: f32 = REF_TILE * 0.2;
/// Textured / logo tokens are larger so artwork stays readable.
const DOT_TOKEN_SIZE: f32 = REF_TILE * 0.55;

/// Monster body square (mesh units).
const MONSTER_BODY_SIZE: f32 = REF_TILE * 0.72;
/// Horizontal mouth strip: sweep speed (steps per second along the 6 cells, left → right).
const MONSTER_MOUTH_SWEEP_HZ: f32 = 7.0;
/// Mouth row uses this fraction of body width (padding left/right).
const MONSTER_MOUTH_INSET_FRAC: f32 = 0.88;
/// Fillet radius for the two top corners of the monster body mesh.
const MONSTER_TOP_CORNER_R: f32 = REF_TILE * 0.1;
const MONSTER_BODY_TOP_ARC_SEGMENTS: u32 = 10;

#[derive(Resource)]
struct BoardLayout {
    tile: f32,
}

#[derive(Component, Clone, Copy)]
struct GridPos {
    x: i32,
    y: i32,
}

#[derive(Component)]
struct WallTile;

/// Decorative maze frame: same look as walls, not part of map collision.
#[derive(Component)]
struct BorderBrick;

#[derive(Component)]
struct DotTile;

#[derive(Component)]
struct PlayerSprite;

#[derive(Component)]
struct MonsterSprite;

/// One of six mouth pixels on the bottom edge of a monster: index 0 = left … 5 = right.
#[derive(Component, Clone, Copy)]
struct MonsterMouthCell(u8);

/// Grid endpoints for the current slide; `progress` 0..1 is advanced in `Update` for smooth motion.
#[derive(Resource)]
struct PlayerMotion {
    from: (i32, i32),
    to: (i32, i32),
    progress: f32,
    /// Dot at this cell was eaten when entering `to`; keep sprite until `progress` reaches 1.
    pending_dot_hide: Option<(i32, i32)>,
}

#[derive(Resource)]
struct GameRes(pub Game);

#[derive(Resource, Default)]
struct LevelPauseTicks(u8);

#[derive(Component)]
struct BoardEntity;

#[derive(Component)]
struct MainCamera;

/// Top screen-space status bar (lives, score, hints).
#[derive(Component)]
struct GameStatusBar;

#[derive(Resource)]
struct BoardView {
    player: Entity,
    monsters: Vec<Entity>,
}

#[derive(Resource)]
struct StatusHudRoot(Entity);

/// Shared white/black materials for monster mouth pixels (swap handles instead of mutating colors).
#[derive(Resource)]
struct MonsterMouthPalette {
    lit: Handle<ColorMaterial>,
    dim: Handle<ColorMaterial>,
    last_lit: u8,
}

#[derive(Resource, Default)]
struct PacmanMouthCache {
    last_quant: Option<i32>,
}

#[derive(Resource, Default)]
struct HudTextCache(String);

/// Mesh/material/image handles owned by the current board; removed on rebuild to avoid leaks.
#[derive(Resource, Default)]
struct BoardAssets {
    meshes: Vec<Handle<Mesh>>,
    materials: Vec<Handle<ColorMaterial>>,
    images: Vec<Handle<Image>>,
}

/// F2: first press asks to restart; second F2 or Y confirms; Esc/N cancels. Enter only restarts after game over.
#[derive(Resource, Default)]
struct RestartConfirmPending(pub bool);

fn main() {
    let no_monsters = std::env::args().any(|a| a == "--no-monsters");
    let maps = load_game_maps();
    let game = Game::new(maps, no_monsters).expect("non-empty maps");
    let px = game.player.x;
    let py = game.player.y;

    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Rustman — Bevy (Gopucha logic)".into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::reactive_low_power(Duration::from_secs_f32(
                1.0 / settings::TARGET_FPS,
            )),
        })
        .insert_resource(GameRes(game))
        .insert_resource(BoardLayout { tile: REF_TILE })
        .insert_resource(PlayerMotion {
            from: (px, py),
            to: (px, py),
            progress: 1.0,
            pending_dot_hide: None,
        })
        .insert_resource(LevelPauseTicks::default())
        .insert_resource(RestartConfirmPending::default())
        .insert_resource(PacmanMouthCache::default())
        .insert_resource(HudTextCache::default())
        .insert_resource(BoardAssets::default())
        .insert_resource(Time::<Fixed>::from_seconds(TICK_SECS as f64))
        .add_systems(
            Startup,
            (spawn_camera, setup_scene, spawn_status_hud).chain(),
        )
        .add_systems(PreUpdate, keyboard_input.after(InputSystems))
        .add_systems(FixedUpdate, game_fixed_tick)
        .add_systems(
            Update,
            (
                update_board_layout,
                sync_static_tiles
                    .run_if(resource_changed::<BoardLayout>)
                    .after(update_board_layout),
                sync_dynamic_sprites.after(update_board_layout),
                interpolate_player.after(sync_dynamic_sprites),
                update_pacman_mouth.after(interpolate_player),
                blink_monster_mouths.after(update_pacman_mouth),
                update_status_hud.after(update_board_layout),
            ),
        )
        .run();
}

/// Default: maps baked into the binary by `build.rs`. Optional `--map` / `RUSTMAN_MAP` for local overrides.
fn load_game_maps() -> Vec<GameMap> {
    if let Some(path) = resolve_map_override() {
        return load_maps_from_file(&path).unwrap_or_else(|e| {
            eprintln!("rustman: could not load map file {path:?}: {e}");
            std::process::exit(1);
        });
    }
    load_baked_maps().unwrap_or_else(|e| {
        eprintln!("rustman: baked maps failed to parse: {e}");
        std::process::exit(1);
    })
}

fn resolve_map_override() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--map" || a == "-m" {
            return args.next().map(PathBuf::from);
        }
        if let Some(rest) = a.strip_prefix("--map=") {
            return Some(PathBuf::from(rest));
        }
    }
    std::env::var_os("RUSTMAN_MAP").map(PathBuf::from)
}

fn compute_tile_for_window(window: &Window, map_w: usize, map_h: usize) -> f32 {
    let vw = window.resolution.width().max(1.0);
    let vh = (window.resolution.height() - HUD_TOP_RESERVE).max(64.0);
    let wf = map_w as f32;
    let hf = map_h as f32;
    // Square cells: fit the full grid in the window (width and height). When the maze is tall,
    // height limits `tile` so the last row stays in view; wide windows may show horizontal margin.
    (vw / wf).min(vh / hf).max(2.0)
}

fn grid_to_world(x: i32, y: i32, w: usize, h: usize, tile: f32) -> Vec2 {
    let wf = w as f32;
    let hf = h as f32;
    let px = (x as f32 - wf * 0.5 + 0.5) * tile;
    let py = -(y as f32 - hf * 0.5 + 0.5) * tile;
    Vec2::new(px, py)
}

/// Border bricks only where the playfield edge is **not** already a wall (no double frame on walls).
fn border_bricks_exposed(map: &GameMap) -> Vec<(i32, i32)> {
    let wi = map.width as i32;
    let hi = map.height as i32;
    let mut out = Vec::with_capacity((map.width + 2) * 2 + map.height * 2);
    for x in -1..=wi {
        let (ix, iy) = border_inner_neighbor(wi, hi, x, -1);
        if !map.is_wall(ix, iy) {
            out.push((x, -1));
        }
        let (ix, iy) = border_inner_neighbor(wi, hi, x, hi);
        if !map.is_wall(ix, iy) {
            out.push((x, hi));
        }
    }
    for y in 0..hi {
        let (ix, iy) = border_inner_neighbor(wi, hi, -1, y);
        if !map.is_wall(ix, iy) {
            out.push((-1, y));
        }
        let (ix, iy) = border_inner_neighbor(wi, hi, wi, y);
        if !map.is_wall(ix, iy) {
            out.push((wi, y));
        }
    }
    out
}

/// In-bounds cell adjacent to a border tile (shares an edge with the playfield).
fn border_inner_neighbor(wi: i32, hi: i32, bx: i32, by: i32) -> (i32, i32) {
    if bx < 0 {
        (0, by.clamp(0, hi - 1))
    } else if bx >= wi {
        (wi - 1, by.clamp(0, hi - 1))
    } else if by < 0 {
        (bx.clamp(0, wi - 1), 0)
    } else {
        (bx.clamp(0, wi - 1), hi - 1)
    }
}

fn layout_scale(tile: f32) -> Vec3 {
    Vec3::splat(tile / REF_TILE)
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `CircularSector` mesh opens on −Y; rotate so the gap points in `direction` (grid / world).
fn mouth_rotation_z(direction: Direction) -> f32 {
    let move_angle = match direction {
        Direction::Right => 0.0,
        Direction::Up => FRAC_PI_2,
        Direction::Left => PI,
        Direction::Down => -FRAC_PI_2,
    };
    move_angle + FRAC_PI_2
}

/// Cell size and gap for the six mouth squares, chosen so the strip fits inside [`MONSTER_BODY_SIZE`].
fn monster_mouth_strip_dims() -> (f32, f32) {
    let inner = MONSTER_BODY_SIZE * MONSTER_MOUTH_INSET_FRAC;
    let g = (REF_TILE * 0.012).clamp(0.4, inner * 0.06);
    let cs = ((inner - 5.0 * g) / 6.0).max(REF_TILE * 0.06);
    (cs, g)
}

/// Local offsets for six mouth squares: one row along the **bottom** of the body, left to right.
fn monster_mouth_cell_local(idx: u8, cs: f32, g: f32) -> Vec2 {
    debug_assert!(idx < 6);
    let half_b = MONSTER_BODY_SIZE * 0.5;
    // Slight inset from the bottom edge so the strip stays fully inside the body square.
    let y = -half_b + cs * 0.5 + MONSTER_BODY_SIZE * 0.035;
    let total_w = 6.0 * cs + 5.0 * g;
    let x0 = -total_w * 0.5 + cs * 0.5;
    let x = x0 + idx as f32 * (cs + g);
    Vec2::new(x, y)
}

fn blink_monster_mouths(
    time: Res<Time>,
    palette: Option<ResMut<MonsterMouthPalette>>,
    mut q: Query<(&MonsterMouthCell, &mut MeshMaterial2d<ColorMaterial>)>,
) {
    let Some(mut palette) = palette else {
        return;
    };
    let step = (time.elapsed_secs() * MONSTER_MOUTH_SWEEP_HZ).floor() as i32;
    let lit = step.rem_euclid(6) as u8;
    if lit == palette.last_lit {
        // Still rewrite handles only when the lit cell changes — materials stay shared.
        return;
    }
    palette.last_lit = lit;
    let lit_h = palette.lit.clone();
    let dim_h = palette.dim.clone();
    for (cell, mut mat) in &mut q {
        mat.0 = if cell.0 == lit {
            lit_h.clone()
        } else {
            dim_h.clone()
        };
    }
}

fn pacman_mesh(mouth_open_rad: f32) -> Mesh {
    let fill = (TAU - mouth_open_rad.clamp(0.08, TAU * 0.95)).max(0.15);
    CircularSector::from_radians(PACMAN_MESH_RADIUS, fill)
        .mesh()
        .resolution(PACMAN_ARC_RESOLUTION)
        .build()
}

/// Sharp bottom corners; top-left and top-right rounded with radius `MONSTER_TOP_CORNER_R`.
fn monster_body_rounded_top_mesh() -> Mesh {
    let hw = MONSTER_BODY_SIZE * 0.5;
    let hh = MONSTER_BODY_SIZE * 0.5;
    let r = MONSTER_TOP_CORNER_R.min(hw * 0.42).min(hh * 0.42).max(1.0);
    let segs = MONSTER_BODY_TOP_ARC_SEGMENTS.max(3);

    let mut ring: Vec<Vec2> = Vec::new();
    ring.push(Vec2::new(-hw, -hh));
    ring.push(Vec2::new(hw, -hh));
    ring.push(Vec2::new(hw, hh - r));

    let ctr_tr = Vec2::new(hw - r, hh - r);
    for i in 1..=segs {
        let t = i as f32 / segs as f32 * FRAC_PI_2;
        ring.push(ctr_tr + r * Vec2::from_angle(t));
    }

    let ctr_tl = Vec2::new(-hw + r, hh - r);
    for i in 0..=segs {
        let t = FRAC_PI_2 + i as f32 / segs as f32 * FRAC_PI_2;
        ring.push(ctr_tl + r * Vec2::from_angle(t));
    }

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(ring.len() + 1);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(ring.len() + 1);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(ring.len() + 1);

    positions.push([0.0, 0.0, 0.0]);
    normals.push([0.0, 0.0, 1.0]);
    uvs.push([0.5, 0.5]);

    let denom = (hw.max(hh) * 2.0).max(1.0);
    for p in &ring {
        positions.push([p.x, p.y, 0.0]);
        normals.push([0.0, 0.0, 1.0]);
        uvs.push([
            (p.x / denom + 0.5).clamp(0.02, 0.98),
            (p.y / denom + 0.5).clamp(0.02, 0.98),
        ]);
    }

    let n = ring.len() as u32;
    let mut tri: Vec<u32> = Vec::with_capacity(ring.len() * 3);
    for i in 0..n {
        tri.extend_from_slice(&[0, 1 + i, 1 + (i + 1) % n]);
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(tri))
}

/// Facing for the sprite: along the current slide, else last committed move direction
/// (not [`Player::desired`], which updates on keypress before the turn is legal).
fn player_facing(game: &Game, motion: &PlayerMotion) -> Direction {
    let dx = motion.to.0 - motion.from.0;
    let dy = motion.to.1 - motion.from.1;
    match (dx.signum(), dy.signum()) {
        (1, 0) => Direction::Right,
        (-1, 0) => Direction::Left,
        (0, -1) => Direction::Up,
        (0, 1) => Direction::Down,
        _ => game.player.direction,
    }
}

fn update_pacman_mouth(
    time: Res<Time>,
    game: Res<GameRes>,
    motion: Res<PlayerMotion>,
    mut cache: ResMut<PacmanMouthCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<(&Mesh2d, &mut Transform), With<PlayerSprite>>,
) {
    // Chew only while sliding into a cell where a dot was just eaten — never on empty tiles.
    let chomping_dot = motion.from != motion.to
        && motion
            .pending_dot_hide
            .is_some_and(|(x, y)| x == motion.to.0 && y == motion.to.1);

    let mouth_open = if chomping_dot {
        let chew = (time.elapsed_secs() * PACMAN_CHEW_HZ * TAU).sin();
        PACMAN_MOUTH_CENTER_RAD + PACMAN_MOUTH_SWING_RAD * chew
    } else {
        PACMAN_MOUTH_CLOSED_RAD
    };

    let Ok((mesh2d, mut tf)) = q.single_mut() else {
        return;
    };

    let quant = (mouth_open / PACMAN_MOUTH_QUANT).round() as i32;
    if cache.last_quant != Some(quant) {
        if let Some(m) = meshes.get_mut(&mesh2d.0) {
            *m = pacman_mesh(mouth_open);
        }
        cache.last_quant = Some(quant);
    }
    tf.rotation = Quat::from_rotation_z(mouth_rotation_z(player_facing(&game.0, &motion)));
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((Camera2d, MainCamera));
}

fn spawn_status_hud(mut commands: Commands) {
    let e = commands
        .spawn((
            GameStatusBar,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0),
                left: Val::Px(0.0),
                width: Val::Percent(100.0),
                min_height: Val::Px(44.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(10.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_direction: FlexDirection::Row,
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.06, 0.12, 0.92)),
            UiText::new(""),
            TextFont {
                font_size: 17.0,
                ..default()
            },
            TextColor(Color::srgb(0.94, 0.94, 0.98)),
        ))
        .id();
    commands.insert_resource(StatusHudRoot(e));
}

fn format_status_hud(game: &Game, restart_prompt: bool) -> String {
    let hearts = "♥".repeat(game.lives.max(0) as usize);
    if restart_prompt {
        if game.won {
            return "You won. Start a new session? F2 or Y — Esc or N to cancel.".to_string();
        }
        if game.game_over {
            return "Game over. Start a new session? F2 or Y — Esc or N to cancel.".to_string();
        }
        return format!(
            "{}  |  {}  |  Level {}/{}  |  Score {}  |  Dots {}  |  RESTART? F2 or Y — Esc or N to cancel",
            hearts,
            game.current_map.name,
            game.current_level + 1,
            game.maps.len(),
            game.score,
            game.current_map.count_dots(),
        );
    }
    if game.won {
        return "You won — all levels cleared.  Press Enter or an arrow key to play again."
            .to_string();
    }
    if game.game_over {
        return "Game over.  Press Enter or an arrow key to play again.".to_string();
    }
    format!(
        "{}  |  {}  |  Level {}/{}  |  Score {}  |  Dots {}  |  WASD / arrows  |  Q quit  |  F2 restart (confirm)",
        hearts,
        game.current_map.name,
        game.current_level + 1,
        game.maps.len(),
        game.score,
        game.current_map.count_dots(),
    )
}

fn update_status_hud(
    game: Res<GameRes>,
    restart_prompt: Res<RestartConfirmPending>,
    root: Option<Res<StatusHudRoot>>,
    mut cache: ResMut<HudTextCache>,
    mut q: Query<&mut UiText, With<GameStatusBar>>,
) {
    let Some(root) = root else {
        return;
    };
    let Ok(mut text) = q.get_mut(root.0) else {
        return;
    };
    let s = format_status_hud(&game.0, restart_prompt.0);
    if cache.0 == s {
        return;
    }
    cache.0.clone_from(&s);
    *text = UiText::new(s);
}

fn update_board_layout(
    windows: Query<&Window, With<PrimaryWindow>>,
    game: Res<GameRes>,
    mut layout: ResMut<BoardLayout>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let w = game.0.current_map.width;
    let h = game.0.current_map.height;
    let tile = compute_tile_for_window(window, w, h);
    if (layout.tile - tile).abs() > f32::EPSILON {
        layout.tile = tile;
    }
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut board_assets: ResMut<BoardAssets>,
    windows: Query<&Window, With<PrimaryWindow>>,
    game: Res<GameRes>,
    mut layout: ResMut<BoardLayout>,
    mut motion: ResMut<PlayerMotion>,
) {
    if let Ok(window) = windows.single() {
        layout.tile =
            compute_tile_for_window(window, game.0.current_map.width, game.0.current_map.height);
    }
    let tile = layout.tile;
    let px = game.0.player.x;
    let py = game.0.player.y;
    motion.from = (px, py);
    motion.to = (px, py);
    motion.progress = 1.0;
    motion.pending_dot_hide = None;
    spawn_board_entities(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut board_assets,
        &game.0,
        tile,
    );
}

fn clear_board_assets(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    images: &mut Assets<Image>,
    board_assets: &mut BoardAssets,
) {
    for h in board_assets.meshes.drain(..) {
        meshes.remove(&h);
    }
    for h in board_assets.materials.drain(..) {
        materials.remove(&h);
    }
    for h in board_assets.images.drain(..) {
        images.remove(&h);
    }
}

fn rebuild_board(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    images: &mut ResMut<Assets<Image>>,
    board_assets: &mut BoardAssets,
    game: &Game,
    tile: f32,
    q_board: &Query<Entity, With<BoardEntity>>,
    motion: &mut PlayerMotion,
    mouth_cache: &mut PacmanMouthCache,
) {
    for e in q_board.iter() {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<BoardView>();
    commands.remove_resource::<MonsterMouthPalette>();
    clear_board_assets(meshes, materials, images, board_assets);
    mouth_cache.last_quant = None;
    spawn_board_entities(
        commands,
        meshes,
        materials,
        images,
        board_assets,
        game,
        tile,
    );
    let px = game.player.x;
    let py = game.player.y;
    motion.from = (px, py);
    motion.to = (px, py);
    motion.progress = 1.0;
    motion.pending_dot_hide = None;
}

fn spawn_board_entities(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    images: &mut ResMut<Assets<Image>>,
    board_assets: &mut BoardAssets,
    game: &Game,
    tile: f32,
) {
    let w = game.current_map.width;
    let h = game.current_map.height;
    let s = layout_scale(tile);

    let wall_mesh: Handle<Mesh> = meshes.add(Rectangle::new(REF_TILE * 0.95, REF_TILE * 0.95));
    board_assets.meshes.push(wall_mesh.clone());
    let (wall_mat, wall_img) = wall_material_handle(&game.current_map.material, images, materials);
    board_assets.materials.push(wall_mat.clone());
    board_assets.images.push(wall_img);

    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if game.current_map.cells[i] != Cell::Wall {
                continue;
            }
            let pos = grid_to_world(x as i32, y as i32, w, h, tile);
            commands.spawn((
                BoardEntity,
                WallTile,
                GridPos {
                    x: x as i32,
                    y: y as i32,
                },
                Mesh2d(wall_mesh.clone()),
                MeshMaterial2d(wall_mat.clone()),
                Transform {
                    translation: Vec3::new(pos.x, pos.y, 0.0),
                    scale: s,
                    ..default()
                },
            ));
        }
    }

    for (bx, by) in border_bricks_exposed(&game.current_map) {
        let pos = grid_to_world(bx, by, w, h, tile);
        commands.spawn((
            BoardEntity,
            BorderBrick,
            GridPos { x: bx, y: by },
            Mesh2d(wall_mesh.clone()),
            MeshMaterial2d(wall_mat.clone()),
            Transform {
                translation: Vec3::new(pos.x, pos.y, -0.12),
                scale: s,
                ..default()
            },
        ));
    }

    let (dot_size, dot_mat) = if let Some(token) = resolve_dot_token(&game.current_map.dot_token) {
        let (mat, img) = token_material(token, images, materials);
        board_assets.materials.push(mat.clone());
        board_assets.images.push(img);
        (DOT_TOKEN_SIZE, mat)
    } else {
        let mat = solid_pellet_material(materials);
        board_assets.materials.push(mat.clone());
        (DOT_PELLET_SIZE, mat)
    };
    let dot_mesh: Handle<Mesh> = meshes.add(Rectangle::new(dot_size, dot_size));
    board_assets.meshes.push(dot_mesh.clone());

    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if game.current_map.cells[i] != Cell::Dot {
                continue;
            }
            let pos = grid_to_world(x as i32, y as i32, w, h, tile);
            commands.spawn((
                BoardEntity,
                DotTile,
                GridPos {
                    x: x as i32,
                    y: y as i32,
                },
                Mesh2d(dot_mesh.clone()),
                MeshMaterial2d(dot_mat.clone()),
                Transform {
                    translation: Vec3::new(pos.x, pos.y, 1.0),
                    scale: s,
                    ..default()
                },
                Visibility::Visible,
            ));
        }
    }

    let mouth_start = PACMAN_MOUTH_CLOSED_RAD;
    let player_mesh = meshes.add(pacman_mesh(mouth_start));
    board_assets.meshes.push(player_mesh.clone());
    let player_mat = materials.add(ColorMaterial::from_color(Color::srgb(1.0, 0.85, 0.1)));
    board_assets.materials.push(player_mat.clone());
    let pp = grid_to_world(game.player.x, game.player.y, w, h, tile);
    let player = commands
        .spawn((
            BoardEntity,
            PlayerSprite,
            Mesh2d(player_mesh),
            MeshMaterial2d(player_mat),
            Transform {
                translation: Vec3::new(pp.x, pp.y, 3.0),
                rotation: Quat::from_rotation_z(mouth_rotation_z(game.player.direction)),
                scale: s,
            },
        ))
        .id();

    let monster_body_mesh = meshes.add(monster_body_rounded_top_mesh());
    board_assets.meshes.push(monster_body_mesh.clone());
    let monster_body_mat = materials.add(ColorMaterial::from_color(Color::srgb(0.85, 0.12, 0.2)));
    board_assets.materials.push(monster_body_mat.clone());
    let (mouth_cs, mouth_g) = monster_mouth_strip_dims();
    let monster_mouth_mesh = meshes.add(Rectangle::new(mouth_cs, mouth_cs));
    board_assets.meshes.push(monster_mouth_mesh.clone());
    let mouth_lit = materials.add(ColorMaterial::from_color(Color::WHITE));
    let mouth_dim = materials.add(ColorMaterial::from_color(Color::BLACK));
    board_assets.materials.push(mouth_lit.clone());
    board_assets.materials.push(mouth_dim.clone());
    commands.insert_resource(MonsterMouthPalette {
        lit: mouth_lit.clone(),
        dim: mouth_dim.clone(),
        last_lit: 255, // force first blink update
    });

    let mut monsters = Vec::new();
    for m in &game.monsters {
        let p = grid_to_world(m.x, m.y, w, h, tile);
        let root = commands
            .spawn((
                BoardEntity,
                MonsterSprite,
                Transform {
                    translation: Vec3::new(p.x, p.y, 2.0),
                    scale: s,
                    ..default()
                },
                Visibility::default(),
            ))
            .with_children(|parent| {
                parent.spawn((
                    Mesh2d(monster_body_mesh.clone()),
                    MeshMaterial2d(monster_body_mat.clone()),
                    Transform::from_translation(Vec3::new(0.0, 0.0, 0.05)),
                ));
                for mouth_i in 0u8..6u8 {
                    let o = monster_mouth_cell_local(mouth_i, mouth_cs, mouth_g);
                    parent.spawn((
                        Mesh2d(monster_mouth_mesh.clone()),
                        MeshMaterial2d(mouth_lit.clone()),
                        Transform::from_translation(Vec3::new(o.x, o.y, 0.12)),
                        MonsterMouthCell(mouth_i),
                    ));
                }
            })
            .id();
        monsters.push(root);
    }

    commands.insert_resource(BoardView { player, monsters });
}

fn game_fixed_tick(
    mut commands: Commands,
    mut game: ResMut<GameRes>,
    mut pause: ResMut<LevelPauseTicks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut board_assets: ResMut<BoardAssets>,
    mut mouth_cache: ResMut<PacmanMouthCache>,
    layout: Res<BoardLayout>,
    mut motion: ResMut<PlayerMotion>,
    q_board: Query<Entity, With<BoardEntity>>,
) {
    let now = std::time::Instant::now();

    if pause.0 > 0 {
        pause.0 -= 1;
        if pause.0 == 0 {
            let next = game.0.current_level + 1;
            game.0.load_level(next);
            rebuild_board(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut board_assets,
                &game.0,
                layout.tile,
                &q_board,
                &mut motion,
                &mut mouth_cache,
            );
        }
        return;
    }

    if game.0.game_over || game.0.won {
        return;
    }

    let prev_x = game.0.player.x;
    let prev_y = game.0.player.y;

    game.0.update(now);

    let cx = game.0.player.x;
    let cy = game.0.player.y;
    let manhattan = (cx - prev_x).abs() + (cy - prev_y).abs();
    if manhattan > 1 {
        motion.pending_dot_hide = None;
        motion.from = (cx, cy);
        motion.to = (cx, cy);
        motion.progress = 1.0;
    } else if cx != prev_x || cy != prev_y {
        motion.from = (prev_x, prev_y);
        motion.to = (cx, cy);
        motion.progress = 0.0;
        motion.pending_dot_hide = if game.0.dot_eaten {
            Some((cx, cy))
        } else {
            None
        };
    } else {
        motion.pending_dot_hide = None;
        motion.from = (cx, cy);
        motion.to = (cx, cy);
        motion.progress = 1.0;
    }

    if game.0.level_completed {
        game.0.level_completed = false;
        if game.0.current_level + 1 >= game.0.maps.len() {
            game.0.won = true;
        } else {
            pause.0 = 2;
        }
    }
}

fn sync_static_tiles(
    game: Res<GameRes>,
    layout: Res<BoardLayout>,
    mut q: Query<(&GridPos, &mut Transform), Or<(With<WallTile>, With<BorderBrick>)>>,
) {
    let w = game.0.current_map.width;
    let h = game.0.current_map.height;
    let tile = layout.tile;
    let s = layout_scale(tile);

    for (grid, mut tf) in &mut q {
        let p = grid_to_world(grid.x, grid.y, w, h, tile);
        tf.translation = Vec3::new(p.x, p.y, tf.translation.z);
        tf.scale = s;
    }
}

fn sync_dynamic_sprites(
    game: Res<GameRes>,
    layout: Res<BoardLayout>,
    motion: Res<PlayerMotion>,
    board: Option<Res<BoardView>>,
    mut sprites: ParamSet<(
        Query<(&GridPos, &mut Transform, &mut Visibility), With<DotTile>>,
        Query<&mut Transform, With<MonsterSprite>>,
    )>,
) {
    let Some(board) = board.as_ref() else {
        return;
    };
    let w = game.0.current_map.width;
    let h = game.0.current_map.height;
    let tile = layout.tile;
    let s = layout_scale(tile);

    for (grid, mut tf, mut vis) in sprites.p0().iter_mut() {
        let linger_until_arrival = motion
            .pending_dot_hide
            .is_some_and(|(dx, dy)| dx == grid.x && dy == grid.y && motion.progress < 1.0);
        let visible = game.0.current_map.has_dot(grid.x, grid.y) || linger_until_arrival;
        *vis = if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if visible {
            let p = grid_to_world(grid.x, grid.y, w, h, tile);
            tf.translation = Vec3::new(p.x, p.y, tf.translation.z);
            tf.scale = s;
        }
    }

    for (i, e) in board.monsters.iter().enumerate() {
        if let Some(m) = game.0.monsters.get(i)
            && let Ok(mut t) = sprites.p1().get_mut(*e)
        {
            let p = grid_to_world(m.x, m.y, w, h, tile);
            t.translation = Vec3::new(p.x, p.y, 2.0);
            t.scale = s;
        }
    }
}

fn interpolate_player(
    time: Res<Time>,
    game: Res<GameRes>,
    layout: Res<BoardLayout>,
    board: Option<Res<BoardView>>,
    mut motion: ResMut<PlayerMotion>,
    mut q_player: Query<&mut Transform, With<PlayerSprite>>,
) {
    let Some(board) = board.as_ref() else {
        return;
    };
    let w = game.0.current_map.width;
    let h = game.0.current_map.height;
    let tile = layout.tile;
    let s = layout_scale(tile);

    motion.progress = (motion.progress + time.delta_secs() / TICK_SECS).min(1.0);
    if motion.progress >= 1.0 {
        motion.pending_dot_hide = None;
    }
    let u = smoothstep(motion.progress);

    let p0 = grid_to_world(motion.from.0, motion.from.1, w, h, tile);
    let p1 = grid_to_world(motion.to.0, motion.to.1, w, h, tile);
    let p = p0.lerp(p1, u);

    if let Ok(mut t) = q_player.get_mut(board.player) {
        t.translation = Vec3::new(p.x, p.y, 3.0);
        t.scale = s;
    }
}

fn keyboard_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut game: ResMut<GameRes>,
    mut pause: ResMut<LevelPauseTicks>,
    mut restart_prompt: ResMut<RestartConfirmPending>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut board_assets: ResMut<BoardAssets>,
    mut mouth_cache: ResMut<PacmanMouthCache>,
    layout: Res<BoardLayout>,
    mut motion: ResMut<PlayerMotion>,
    q_board: Query<Entity, With<BoardEntity>>,
) {
    use KeyCode::*;

    let ended = game.0.game_over || game.0.won;

    if ended {
        let quick_restart = keys.just_pressed(Enter)
            || keys.just_pressed(ArrowUp)
            || keys.just_pressed(ArrowDown)
            || keys.just_pressed(ArrowLeft)
            || keys.just_pressed(ArrowRight);
        if quick_restart {
            restart_prompt.0 = false;
            game.0.reset_session();
            pause.0 = 0;
            rebuild_board(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut board_assets,
                &game.0,
                layout.tile,
                &q_board,
                &mut motion,
                &mut mouth_cache,
            );
            return;
        }
    }

    if restart_prompt.0 {
        if keys.just_pressed(KeyY) || keys.just_pressed(F2) {
            restart_prompt.0 = false;
            game.0.reset_session();
            pause.0 = 0;
            rebuild_board(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut board_assets,
                &game.0,
                layout.tile,
                &q_board,
                &mut motion,
                &mut mouth_cache,
            );
            return;
        }
        if keys.just_pressed(Escape) || keys.just_pressed(KeyN) {
            restart_prompt.0 = false;
            return;
        }
        return;
    }

    if keys.just_pressed(F2) {
        restart_prompt.0 = true;
        return;
    }

    if ended {
        return;
    }

    if keys.pressed(KeyW) || keys.pressed(ArrowUp) {
        game.0.player.set_direction(Direction::Up);
    }
    if keys.pressed(KeyS) || keys.pressed(ArrowDown) {
        game.0.player.set_direction(Direction::Down);
    }
    if keys.pressed(KeyA) || keys.pressed(ArrowLeft) {
        game.0.player.set_direction(Direction::Left);
    }
    if keys.pressed(KeyD) || keys.pressed(ArrowRight) {
        game.0.player.set_direction(Direction::Right);
    }
    if keys.just_pressed(KeyQ) {
        game.0.game_over = true;
    }
}
