use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::path::PathBuf;
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, Meshable};
use bevy::prelude::*;
use bevy::input::InputSystems;
use bevy::render::render_resource::PrimitiveTopology;
use bevy::ui::widget::Text as UiText;
use bevy::window::PrimaryWindow;
use bevy::winit::{UpdateMode, WinitSettings};
use bevy::math::primitives::CircularSector;
use rustman::{
    gameplay::Game,
    map::{load_maps_from_file, Cell, GameMap},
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
/// Grid simulation step (seconds). Slightly faster than the original 150 ms UI default for snappier play.
const TICK_SECS: f32 = 0.11;
/// Small top margin when fitting the maze; the status bar is UI overlay, not world-space.
const HUD_TOP_RESERVE: f32 = 16.0;

/// Pac-Man body radius in authored mesh units (`REF_TILE` space).
const PACMAN_MESH_RADIUS: f32 = REF_TILE * 0.35;
/// Mouth opening oscillates around ~30° (user request) with this amplitude (degrees).
const PACMAN_MOUTH_SWING_DEG: f32 = 22.0;
const PACMAN_MOUTH_CENTER_DEG: f32 = 30.0;
const PACMAN_CHEW_HZ: f32 = 7.0;
const PACMAN_ARC_RESOLUTION: u32 = 28;
/// Wedge angle (radians) when not eating a dot on the current slide — almost closed.
const PACMAN_MOUTH_CLOSED_RAD: f32 = 0.11;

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

/// F2: first press asks to restart; second F2 or Y confirms; Esc/N cancels. Enter only restarts after game over.
#[derive(Resource, Default)]
struct RestartConfirmPending(pub bool);

fn main() {
    let map_path = resolve_map_path();
    let no_monsters = std::env::args().any(|a| a == "--no-monsters");
    let maps = load_maps_from_file(&map_path).unwrap_or_else(|e| {
        eprintln!("rustman: could not load map file {map_path:?}: {e}");
        std::process::exit(1);
    });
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
        .insert_resource(Time::<Fixed>::from_seconds(TICK_SECS as f64))
        .add_systems(Startup, (spawn_camera, setup_scene, spawn_status_hud).chain())
        .add_systems(PreUpdate, keyboard_input.after(InputSystems))
        .add_systems(FixedUpdate, game_fixed_tick)
        .add_systems(
            Update,
            (
                update_board_layout,
                sync_sprites.after(update_board_layout),
                interpolate_player.after(sync_sprites),
                update_pacman_mouth.after(interpolate_player),
                blink_monster_mouths.after(update_pacman_mouth),
                update_status_hud.after(update_board_layout),
            ),
        )
        .run();
}

fn resolve_map_path() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--map" || a == "-m" {
            if let Some(p) = args.next() {
                return PathBuf::from(p);
            }
        } else if let Some(rest) = a.strip_prefix("--map=") {
            return PathBuf::from(rest);
        }
    }
    if let Ok(p) = std::env::var("RUSTMAN_MAP") {
        return PathBuf::from(p);
    }
    for candidate in ["maps/maps.txt", "../maps/maps.txt"] {
        let p = PathBuf::from(candidate);
        if p.exists() {
            return p;
        }
    }
    PathBuf::from("maps/maps.txt")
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

/// Outer frame one cell outside the playable grid (for `grid_to_world` use map `w` × `h`).
fn border_cell_coords(w: usize, h: usize) -> Vec<(i32, i32)> {
    let wi = w as i32;
    let hi = h as i32;
    let mut out = Vec::with_capacity((wi as usize + 2) * 2 + h * 2);
    for x in -1..=wi {
        out.push((x, -1));
    }
    for x in -1..=wi {
        out.push((x, hi));
    }
    for y in 0..hi {
        out.push((-1, y));
        out.push((wi, y));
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

/// Border bricks only where the playfield edge is **not** already a wall (no double frame on walls).
fn border_bricks_exposed(map: &GameMap) -> Vec<(i32, i32)> {
    let wi = map.width as i32;
    let hi = map.height as i32;
    border_cell_coords(map.width, map.height)
        .into_iter()
        .filter(|&(bx, by)| {
            let (ix, iy) = border_inner_neighbor(wi, hi, bx, by);
            !map.is_wall(ix, iy)
        })
        .collect()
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
    mut materials: ResMut<Assets<ColorMaterial>>,
    q: Query<(&MonsterMouthCell, &MeshMaterial2d<ColorMaterial>)>,
) {
    let step = (time.elapsed_secs() * MONSTER_MOUTH_SWEEP_HZ).floor() as i32;
    let lit = step.rem_euclid(6) as u8;
    for (cell, mat) in &q {
        let white = cell.0 == lit;
        if let Some(m) = materials.get_mut(&mat.0) {
            m.color = if white {
                Color::WHITE
            } else {
                Color::BLACK
            };
        }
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
    let r = MONSTER_TOP_CORNER_R
        .min(hw * 0.42)
        .min(hh * 0.42)
        .max(1.0);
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

fn update_pacman_mouth(
    time: Res<Time>,
    game: Res<GameRes>,
    motion: Res<PlayerMotion>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<(&Mesh2d, &mut Transform), With<PlayerSprite>>,
) {
    let sliding = motion.from != motion.to;
    let chomping_dot = sliding
        && motion
            .pending_dot_hide
            .is_some_and(|(x, y)| x == motion.to.0 && y == motion.to.1);

    let chew = (time.elapsed_secs() * PACMAN_CHEW_HZ * TAU).sin();
    let mouth_open = if chomping_dot {
        PACMAN_MOUTH_CENTER_DEG.to_radians() + PACMAN_MOUTH_SWING_DEG.to_radians() * chew
    } else {
        PACMAN_MOUTH_CLOSED_RAD
    };

    let Ok((mesh2d, mut tf)) = q.single_mut() else {
        return;
    };

    if let Some(m) = meshes.get_mut(&mesh2d.0) {
        *m = pacman_mesh(mouth_open);
    }
    tf.rotation = Quat::from_rotation_z(mouth_rotation_z(game.0.player.desired));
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
        return "You won — all levels cleared.  Press Enter or an arrow key to play again.".to_string();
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
    mut q: Query<&mut UiText, With<GameStatusBar>>,
) {
    let Some(root) = root else {
        return;
    };
    let Ok(mut text) = q.get_mut(root.0) else {
        return;
    };
    let s = format_status_hud(&game.0, restart_prompt.0);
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
    layout.tile = compute_tile_for_window(window, w, h);
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    game: Res<GameRes>,
    mut layout: ResMut<BoardLayout>,
    mut motion: ResMut<PlayerMotion>,
) {
    if let Ok(window) = windows.single() {
        layout.tile = compute_tile_for_window(
            window,
            game.0.current_map.width,
            game.0.current_map.height,
        );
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
        &game.0,
        tile,
    );
}

fn rebuild_board(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    images: &mut ResMut<Assets<Image>>,
    game: &Game,
    tile: f32,
    q_board: &Query<Entity, With<BoardEntity>>,
    motion: &mut PlayerMotion,
) {
    let to_despawn: Vec<Entity> = q_board.iter().collect();
    for e in to_despawn {
        commands.entity(e).despawn();
    }
    commands.remove_resource::<BoardView>();
    spawn_board_entities(commands, meshes, materials, images, game, tile);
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
    game: &Game,
    tile: f32,
) {
    let w = game.current_map.width;
    let h = game.current_map.height;
    let s = layout_scale(tile);

    let wall_mesh: Handle<Mesh> = meshes.add(Rectangle::new(REF_TILE * 0.95, REF_TILE * 0.95));
    let wall_mat = wall_material_handle(&game.current_map.material, images, materials);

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

    let dot_mesh: Handle<Mesh> = meshes.add(Rectangle::new(REF_TILE * 0.2, REF_TILE * 0.2));
    let dot_mat = materials.add(ColorMaterial::from_color(Color::srgb(0.95, 0.95, 0.6)));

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
            ));
        }
    }

    let mouth_start = PACMAN_MOUTH_CLOSED_RAD;
    let player_mesh = meshes.add(pacman_mesh(mouth_start));
    let player_mat = materials.add(ColorMaterial::from_color(Color::srgb(1.0, 0.85, 0.1)));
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
    let monster_body_mat = materials.add(ColorMaterial::from_color(Color::srgb(0.85, 0.12, 0.2)));
    let (mouth_cs, mouth_g) = monster_mouth_strip_dims();
    let monster_mouth_mesh = meshes.add(Rectangle::new(mouth_cs, mouth_cs));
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
                    let mouth_mat = materials.add(ColorMaterial::from_color(Color::WHITE));
                    parent.spawn((
                        Mesh2d(monster_mouth_mesh.clone()),
                        MeshMaterial2d(mouth_mat),
                        Transform::from_translation(Vec3::new(o.x, o.y, 0.12)),
                        MonsterMouthCell(mouth_i),
                    ));
                }
            })
            .id();
        monsters.push(root);
    }

    commands.insert_resource(BoardView {
        player,
        monsters,
    });
}

fn game_fixed_tick(
    mut commands: Commands,
    mut game: ResMut<GameRes>,
    mut pause: ResMut<LevelPauseTicks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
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
                &game.0,
                layout.tile,
                &q_board,
                &mut motion,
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

fn sync_sprites(
    game: Res<GameRes>,
    layout: Res<BoardLayout>,
    motion: Res<PlayerMotion>,
    board: Option<Res<BoardView>>,
    // Several `&mut Transform` queries: Bevy cannot prove `With<>` filters disjoint; use ParamSet (B0001).
    mut sprites: ParamSet<(
        Query<
            (&GridPos, &mut Transform),
            Or<(With<WallTile>, With<BorderBrick>)>,
        >,
        Query<(&GridPos, &mut Transform), With<DotTile>>,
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

    for (grid, mut tf) in sprites.p0().iter_mut() {
        let p = grid_to_world(grid.x, grid.y, w, h, tile);
        tf.translation = Vec3::new(p.x, p.y, tf.translation.z);
        tf.scale = s;
    }

    for (grid, mut tf) in sprites.p1().iter_mut() {
        let linger_until_arrival = motion.pending_dot_hide.is_some_and(|(dx, dy)| {
            dx == grid.x && dy == grid.y && motion.progress < 1.0
        });
        let visible = game.0.current_map.has_dot(grid.x, grid.y) || linger_until_arrival;
        if !visible {
            tf.translation = Vec3::new(0.0, -10_000.0, tf.translation.z);
        } else {
            let p = grid_to_world(grid.x, grid.y, w, h, tile);
            tf.translation = Vec3::new(p.x, p.y, tf.translation.z);
            tf.scale = s;
        }
    }

    for (i, e) in board.monsters.iter().enumerate() {
        if let Some(m) = game.0.monsters.get(i) {
            if let Ok(mut t) = sprites.p2().get_mut(*e) {
                let p = grid_to_world(m.x, m.y, w, h, tile);
                t.translation = Vec3::new(p.x, p.y, 2.0);
                t.scale = s;
            }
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
                &game.0,
                layout.tile,
                &q_board,
                &mut motion,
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
                &game.0,
                layout.tile,
                &q_board,
                &mut motion,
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
