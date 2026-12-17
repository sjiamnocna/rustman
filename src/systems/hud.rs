use bevy::prelude::*;
use bevy::ui::widget::Text as UiText;
use rustman::gameplay::Game;

use crate::components::GameStatusBar;
use crate::resources::{GameRes, HudTextCache, RestartConfirmPending, StatusHudRoot};

pub fn spawn_status_hud(mut commands: Commands) {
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

pub fn format_status_hud(game: &Game, restart_prompt: bool) -> String {
    let hearts = "♥".repeat(game.lives.max(0) as usize);
    if restart_prompt {
        if game.won {
            return "You won. Start a new session? F2 or Y — Esc or N to cancel.".to_string();
        }
        if game.game_over {
            return "Game over. Start a new session? F2 or Y — Esc or N to cancel.".to_string();
        }
        return format!(
            "{}  |  {}  |  Level {}/{}  |  Score {}  |  Dots {}  |  RESTART? F2 again — restart, ESC — continue",
            hearts,
            game.current_map.name,
            game.current_level + 1,
            game.maps.len(),
            game.score,
            game.current_map.count_dots(),
        );
    }
    if game.won {
        return "You won — all levels cleared.  Press Enter, F2 or an arrow key to play again."
            .to_string();
    }
    if game.game_over {
        return "Game over — enter your name in the panel.  F2 starts a new game immediately."
            .to_string();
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

pub fn update_status_hud(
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
