use std::path::PathBuf;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use rustman::{
    gameplay::Game,
    map::{load_maps_from_file, Cell},
    movement::Direction,
};

/// Mesh sizes are authored as if one cell = this many world units; runtime `BoardLayout::tile` scales sprites.
const REF_TILE: f32 = 20.0;
const TICK_SECS: f32 = 0.15;
/// Logical pixels kept free at the top so the HUD stays on-screen with the maze.
const HUD_TOP_RESERVE: f32 = 72.0;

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

#[derive(Component)]
struct DotTile;

#[derive(Component)]
struct PlayerSprite;

#[derive(Component)]
struct MonsterSprite;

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
struct HudText;

#[derive(Component)]
struct MainCamera;

#[derive(Resource)]
struct BoardView {
    player: Entity,
    monsters: Vec<Entity>,
    hud: Entity,
}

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
        .add_systems(Startup, (spawn_camera, setup_scene).chain())
        .add_systems(FixedUpdate, game_fixed_tick)
        .add_systems(
            Update,
            (
                update_board_layout,
                sync_sprites.after(update_board_layout),
                interpolate_player.after(sync_sprites),
                keyboard_input,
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

fn layout_scale(tile: f32) -> Vec3 {
    Vec3::splat(tile / REF_TILE)
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((Camera2d, MainCamera));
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
    spawn_board_entities(&mut commands, &mut meshes, &mut materials, &game.0, tile);
}

fn rebuild_board(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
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
    spawn_board_entities(commands, meshes, materials, game, tile);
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
    game: &Game,
    tile: f32,
) {
    let w = game.current_map.width;
    let h = game.current_map.height;
    let s = layout_scale(tile);

    let wall_mesh: Handle<Mesh> = meshes.add(Rectangle::new(REF_TILE * 0.95, REF_TILE * 0.95));
    let wall_mat = materials.add(ColorMaterial::from_color(Color::srgb(0.15, 0.35, 0.85)));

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

    let player_mesh = meshes.add(Circle::new(REF_TILE * 0.35));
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
                scale: s,
                ..default()
            },
        ))
        .id();

    let monster_mesh = meshes.add(Circle::new(REF_TILE * 0.32));
    let monster_mat = materials.add(ColorMaterial::from_color(Color::srgb(0.85, 0.12, 0.2)));
    let mut monsters = Vec::new();
    for m in &game.monsters {
        let p = grid_to_world(m.x, m.y, w, h, tile);
        monsters.push(
            commands
                .spawn((
                    BoardEntity,
                    MonsterSprite,
                    Mesh2d(monster_mesh.clone()),
                    MeshMaterial2d(monster_mat.clone()),
                    Transform {
                        translation: Vec3::new(p.x, p.y, 2.0),
                        scale: s,
                        ..default()
                    },
                ))
                .id(),
        );
    }

    let hud_y = grid_to_world((w / 2).max(1) as i32 - 1, 0, w, h, tile).y + 36.0 * (tile / REF_TILE).max(0.5);
    let hud = commands
        .spawn((
            BoardEntity,
            HudText,
            Text2d::default(),
            TextFont {
                font_size: (18.0 * (tile / REF_TILE).clamp(0.75, 2.5)).clamp(14.0, 36.0),
                ..default()
            },
            TextColor(Color::srgb(0.9, 0.9, 0.95)),
            Transform::from_translation(Vec3::new(0.0, hud_y, 10.0)),
        ))
        .id();

    commands.insert_resource(BoardView {
        player,
        monsters,
        hud,
    });
}

fn game_fixed_tick(
    mut commands: Commands,
    mut game: ResMut<GameRes>,
    mut pause: ResMut<LevelPauseTicks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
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
    restart_prompt: Res<RestartConfirmPending>,
    // Several `&mut Transform` queries: Bevy cannot prove `With<>` filters disjoint; use ParamSet (B0001).
    mut sprites: ParamSet<(
        Query<(&GridPos, &mut Transform), With<WallTile>>,
        Query<(&GridPos, &mut Transform), With<DotTile>>,
        Query<&mut Transform, With<MonsterSprite>>,
        Query<(&mut Text2d, &mut TextFont, &mut Transform), With<HudText>>,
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

    let status = if restart_prompt.0 {
        if game.0.won {
            "You won. Start a new session? F2 or Y — Esc or N to cancel.".to_string()
        } else if game.0.game_over {
            "Game over. Start a new session? F2 or Y — Esc or N to cancel.".to_string()
        } else {
            format!(
                "{}  |  Level {}/{}  |  Score {}  |  Lives {}  |  Dots {}  |  RESTART? F2 or Y — Esc or N to cancel",
                game.0.current_map.name,
                game.0.current_level + 1,
                game.0.maps.len(),
                game.0.score,
                game.0.lives,
                game.0.current_map.count_dots(),
            )
        }
    } else if game.0.won {
        "You won — all levels cleared.  Press Enter or an arrow key to play again.".to_string()
    } else if game.0.game_over {
        "Game over.  Press Enter or an arrow key to play again.".to_string()
    } else {
        format!(
            "{}  |  Level {}/{}  |  Score {}  |  Lives {}  |  Dots {}  |  WASD / arrows  |  Q quit  |  F2 restart (confirm)",
            game.0.current_map.name,
            game.0.current_level + 1,
            game.0.maps.len(),
            game.0.score,
            game.0.lives,
            game.0.current_map.count_dots(),
        )
    };

    let hud_font = (18.0 * (tile / REF_TILE).clamp(0.75, 2.5)).clamp(14.0, 36.0);
    let hud_y = grid_to_world((w / 2).max(1) as i32 - 1, 0, w, h, tile).y + 36.0 * (tile / REF_TILE).max(0.5);

    if let Ok((mut text, mut font, mut tf)) = sprites.p3().get_mut(board.hud) {
        *text = Text2d::new(status);
        font.font_size = hud_font;
        tf.translation.y = hud_y;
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
