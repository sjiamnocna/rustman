use bevy::prelude::*;
use bevy::ui::widget::Text as UiText;
use rustman::gameplay::Game;
use rustman::wall_materials::{contrasting_text_gray, dominant_pattern_color};

use crate::components::GameStatusBar;
use crate::constants::HUD_HEIGHT;
use crate::font::GameFont;
use crate::resources::{GameRes, HudStyleCache, HudTextCache, StatusHudRoot};

/// Solid bar background for a level: the most common color of its wall pattern.
pub fn status_bar_colors(material_key: &str) -> (Color, Color) {
    let bg = dominant_pattern_color(material_key);
    (bg, contrasting_text_gray(bg))
}

pub fn spawn_status_hud(mut commands: Commands, font: Res<GameFont>, game: Res<GameRes>) {
    let (bg, fg) = status_bar_colors(&game.0.current_map.material);
    let e = commands
        .spawn((
            GameStatusBar,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0),
                left: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Px(HUD_HEIGHT),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(0.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_direction: FlexDirection::Row,
                ..default()
            },
            BackgroundColor(bg),
            UiText::new(""),
            TextFont {
                font: FontSource::Handle(font.0.clone()),
                font_size: FontSize::Px(17.0),
                ..default()
            },
            TextColor(fg),
        ))
        .id();
    commands.insert_resource(StatusHudRoot(e));
}

/// Repaint the bar when the level (and thus its pattern color) changes.
pub fn sync_status_hud_style(
    game: Res<GameRes>,
    mut cache: ResMut<HudStyleCache>,
    mut q: Query<(&mut BackgroundColor, &mut TextColor), With<GameStatusBar>>,
) {
    if cache.0 == game.0.current_level {
        return;
    }
    cache.0 = game.0.current_level;
    let (bg, fg) = status_bar_colors(&game.0.current_map.material);
    for (mut bg_c, mut fg_c) in &mut q {
        *bg_c = BackgroundColor(bg);
        *fg_c = TextColor(fg);
    }
}

pub fn format_status_hud(game: &Game) -> String {
    let hearts = "♥".repeat(game.lives.max(0) as usize);
    if game.won {
        return "You won — all levels cleared.  Press Enter, F2 or an arrow key to play again."
            .to_string();
    }
    if game.game_over {
        return "Game over — enter your name in the panel.  F2 starts a new game immediately."
            .to_string();
    }
    format!(
        "{}  |  {}  |  Level {}/{}  |  Score {}  |  Dots {}  |  WASD / arrows  |  Q quit  |  F2 new game",
        hearts,
        game.current_map.name,
        game.current_level + 1,
        game.maps.len(),
        game.score,
        game.current_map.count_dots(),
    )
}

pub fn update_status_hud(
    game: Res<GameRes>,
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
    let s = format_status_hud(&game.0);
    if cache.0 == s {
        return;
    }
    cache.0.clone_from(&s);
    *text = UiText::new(s);
}
