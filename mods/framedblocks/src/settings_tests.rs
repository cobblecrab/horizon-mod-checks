use super::*;

const FILES: [ConfigKind; 2] = [ConfigKind::Client, ConfigKind::Server];

#[test]
fn the_originals_files_are_right_and_hold_every_setting() {
    let mut all = Vec::new();
    for file in FILES {
        let (values, checked) = parse(file, text(file));
        assert!(checked.right);
        // An empty file gets the text written anew, which has to be the original's.
        assert_eq!(parse(file, "").1.text, text(file));
        all.extend(values.into_iter().map(|(set, _)| set));
    }
    assert_eq!(all, ALL);
    assert_eq!(ROWS.len(), 40);
}

#[test]
fn wrong_values_are_put_right_as_in_java() {
    let with = |old: &str, new: &str, set: Set| {
        let file = ROWS[set as usize].file;
        assert!(text(file).contains(old));
        let (values, checked) = parse(file, &text(file).replace(old, new));
        (values.iter().find(|(known, _)| *known == set).unwrap().1, checked.right)
    };
    let light = |new: &str| with("glowstoneLightLevel = 15", &format!("glowstoneLightLevel = {new}"), Set::GlowstoneLight);
    assert_eq!([light("0"), light("7.9"), light("-1"), light("16"), light("\"7\"")], [(0, true), (7, true), (0, false), (15, false), (15, false)]);
    let mode = |new: &str| with("solidFrameMode = \"DEFAULT\"", &format!("solidFrameMode = {new}"), Set::SolidFrames);
    assert_eq!([mode("\"ALWAYS\""), mode("\"never\""), mode("\"maybe\""), mode("2")], [(2, true), (0, true), (1, false), (1, false)]);
    let ghosts = |new: &str| with("showGhostBlocks = true", &format!("showGhostBlocks = {new}"), Set::Ghosts);
    assert_eq!([ghosts("false"), ghosts("\"False\""), ghosts("0")], [(0, true), (0, true), (1, false)]);
}

#[test]
fn every_setting_has_its_words() {
    let words = include_str!("../assets/framedblocks/lang/en_us.json");
    for row in ROWS {
        assert!(words.contains(&format!("\"{}\"", row.label())) && words.contains(&format!("\"{}.tooltip\"", row.label())), "{}", row.path);
    }
}

/// `worldRestart`: a saw keeps what it had until the world starts again.
#[test]
fn a_saw_only_hears_of_a_change_when_the_world_starts() {
    let changed = include_str!("server.toml").replace("energyCapacity = 5000", "energyCapacity = 20000");
    assert_ne!(changed, include_str!("server.toml"));
    load(ConfigKind::Server, &changed, false);
    assert_eq!(server().saw_capacity, 5000);
    load(ConfigKind::Server, &changed, true);
    assert_eq!(server().saw_capacity, 20000);
    load(ConfigKind::Server, include_str!("server.toml"), true);
    assert_eq!(server().saw_capacity, 5000);
}
