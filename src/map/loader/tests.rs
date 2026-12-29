use super::*;
use crate::map::MIN_MONSTER_SPAWN_DISTANCE;
use std::fmt::Write as _;

#[test]
fn load_two_maps_same_size() {
    let mut s = String::new();
    writeln!(s, "OOOOOO").unwrap();
    writeln!(s, "O----O").unwrap();
    writeln!(s, "O----O").unwrap();
    writeln!(s, "OOOOOO").unwrap();
    writeln!(s, "---").unwrap();
    writeln!(s, "OOOOOO").unwrap();
    writeln!(s, "O----O").unwrap();
    writeln!(s, "O----O").unwrap();
    writeln!(s, "OOOOOO").unwrap();
    let path = std::env::temp_dir().join(format!("rustman_maps_{}.txt", std::process::id()));
    std::fs::write(&path, s).unwrap();
    let maps = load_maps_from_file(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(maps.len(), 2);
    assert_eq!(maps[0].width, 6);
    assert_eq!(maps[0].height, 4);
}

#[test]
fn load_baked_maps_pack() {
    let maps = crate::map::load_baked_maps().expect("load baked maps pack");
    // Same level count as the original Pampuch (ten pre-made levels).
    assert_eq!(maps.len(), 10);
    assert_eq!(maps[0].name, "JANČA 2026");
    let (w, h) = (maps[0].width, maps[0].height);
    for m in &maps {
        assert_eq!((m.width, m.height), (w, h));
        assert!(m.dots_remaining > 0, "{}", m.name);
        assert!(
            !m.monster_starts.is_empty() || m.monster_count == 0,
            "{}",
            m.name
        );
    }
}

#[test]
fn rejects_corridor_without_safe_exit() {
    let s = "\
name: trap
P----M
";
    let err = load_maps_from_str(s).unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("safe exit") || msg.contains("too close"),
        "unexpected error: {msg}"
    );
}

#[test]
fn accepts_spawn_with_nearby_junction() {
    let s = "\
name: ok
P---------
-O--------
-O--------
-O-------M
";
    let maps = load_maps_from_str(s).expect("should accept");
    assert_eq!(maps.len(), 1);
    assert_eq!(maps[0].monster_starts.len(), 1);
}

#[test]
fn rejects_unknown_grid_character() {
    // A typo for a wall must fail the build, not silently become floor.
    let err = load_maps_from_str("name: typo\nP-X-M\n")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("unknown grid character 'X'"),
        "unexpected error: {err}"
    );
}

#[test]
fn rejects_monster_standing_on_the_implicit_player_start() {
    // No `P`: the player starts at the first walkable cell, which is the monster.
    let err = load_maps_from_str("name: clash\nM--\n---\n")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("duplicate start position (0,0)"),
        "unexpected error: {err}"
    );
}

#[test]
fn rejects_monster_started_closer_than_the_spawn_distance() {
    let err = load_maps_from_str("name: near\nP\n-\nM\n")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains(&format!("need >= {MIN_MONSTER_SPAWN_DISTANCE}")),
        "unexpected error: {err}"
    );
}
