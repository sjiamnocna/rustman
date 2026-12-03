//! Spawn walls, border frame, dots, player, and monsters for the current level.

use bevy::prelude::*;
use rustman::{
    dot_tokens::{resolve_dot_token, solid_pellet_material, token_material},
    gameplay::Game,
    map::Cell,
    wall_materials::wall_material_handle,
};

use crate::components::{
    BoardEntity, BorderBrick, DotTile, GridPos, MonsterMouthCell, MonsterSprite, PlayerSprite,
    WallTile,
};
use crate::constants::{DOT_PELLET_SIZE, DOT_TOKEN_SIZE, PACMAN_MOUTH_CLOSED_RAD, REF_TILE};
use crate::layout::{border_bricks_exposed, grid_to_world, layout_scale};
use crate::meshes::{
    monster_body_rounded_top_mesh, monster_mouth_cell_local, monster_mouth_strip_dims,
    mouth_rotation_z, pacman_mesh,
};
use crate::resources::{BoardAssets, BoardView, MonsterMouthPalette};

pub fn spawn_board_entities(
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
        last_lit: 255,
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
