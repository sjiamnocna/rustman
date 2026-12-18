//! Embedded UI font with full Czech (Latin Extended) coverage.
//!
//! Releases ship as a single binary (no `assets/` folder next to the exe), so
//! the font is baked into the executable via `include_bytes!` instead of being
//! loaded from disk. DejaVu Sans Mono keeps the monospace look of the previous
//! default font (FiraMono subset) but adds glyphs for á č ď é ě í ň ó ř š ť ú ů ý ž,
//! plus the `♥` and `—` used by the HUD. License: `fonts/LICENSE`.

use bevy::prelude::*;

pub const GAME_FONT_BYTES: &[u8] = include_bytes!("../fonts/DejaVuSansMono.ttf");

/// Handle to the embedded font, shared by every text node (HUD + overlays).
#[derive(Resource, Clone)]
pub struct GameFont(pub Handle<Font>);

pub fn load_game_font(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    let handle = fonts.add(Font::from_bytes(GAME_FONT_BYTES.to_vec()));
    commands.insert_resource(GameFont(handle));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole point of the embedded font: no more tofu boxes for "Janča"
    /// or the Czech map names ("Dvojitý okruh", "Osmička", …).
    #[test]
    fn embedded_font_has_glyphs_for_czech_and_hud_symbols() {
        let face = ttf_parser::Face::parse(GAME_FONT_BYTES, 0).expect("embedded font must parse");
        for c in "áčďéěíňóřšťúůýžÁČĎÉĚÍŇÓŘŠŤÚŮÝŽ♥—".chars() {
            assert!(
                face.glyph_index(c).is_some(),
                "missing glyph for {c:?} in embedded font"
            );
        }
    }
}
