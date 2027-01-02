//! Written by tools/macaw/generate.py. Don't edit.

/// The items that say something below their name, and the text it is.
#[rustfmt::skip]
pub const TOLD: [(&str, &str); 24] = [
    ("mcwdoors:print_oak", "mcwdoors.crafting.desc"),
    ("mcwdoors:print_spruce", "mcwdoors.crafting.desc"),
    ("mcwdoors:print_birch", "mcwdoors.crafting.desc"),
    ("mcwdoors:print_jungle", "mcwdoors.crafting.desc"),
    ("mcwdoors:print_acacia", "mcwdoors.crafting.desc"),
    ("mcwdoors:print_dark_oak", "mcwdoors.crafting.desc"),
    ("mcwdoors:print_mystic", "mcwdoors.crafting.desc"),
    ("mcwdoors:print_nether", "mcwdoors.crafting.desc"),
    ("mcwdoors:print_swamp", "mcwdoors.crafting.desc"),
    ("mcwdoors:print_bamboo", "mcwdoors.crafting.desc"),
    ("mcwdoors:print_waffle", "mcwdoors.crafting.desc"),
    ("mcwdoors:metal_door", "mcwdoors.metaldoor.desc"),
    ("mcwdoors:metal_warning_door", "mcwdoors.metaldoor.desc"),
    ("mcwdoors:metal_hospital_door", "mcwdoors.metaldoor.desc"),
    ("mcwdoors:metal_reinforced_door", "mcwdoors.metaldoor.desc"),
    ("mcwdoors:metal_windowed_door", "mcwdoors.metaldoor.desc"),
    ("mcwdoors:jail_door", "mcwdoors.metaldoor.desc"),
    ("mcwdoors:garage_white_door", "mcwdoors.garage.desc"),
    ("mcwdoors:garage_silver_door", "mcwdoors.garage.desc"),
    ("mcwdoors:garage_gray_door", "mcwdoors.garage.desc"),
    ("mcwdoors:garage_black_door", "mcwdoors.garage.desc"),
    ("mcwdoors:wooden_portcullis", "mcwdoors.garage.desc"),
    ("mcwdoors:iron_portcullis", "mcwdoors.garage.desc"),
    ("mcwdoors:print_whispering", "mcwdoors.crafting.desc"),
];

/// The sliding doors, `JapaneseDoors`, that are thin and in the middle.
#[rustfmt::skip]
pub const SHOJI: [&str; 26] = [
    "mcwdoors:oak_japanese_door",
    "mcwdoors:spruce_japanese_door",
    "mcwdoors:birch_japanese_door",
    "mcwdoors:jungle_japanese_door",
    "mcwdoors:acacia_japanese_door",
    "mcwdoors:dark_oak_japanese_door",
    "mcwdoors:crimson_japanese_door",
    "mcwdoors:warped_japanese_door",
    "mcwdoors:mangrove_japanese_door",
    "mcwdoors:bamboo_japanese_door",
    "mcwdoors:oak_japanese2_door",
    "mcwdoors:spruce_japanese2_door",
    "mcwdoors:birch_japanese2_door",
    "mcwdoors:jungle_japanese2_door",
    "mcwdoors:acacia_japanese2_door",
    "mcwdoors:dark_oak_japanese2_door",
    "mcwdoors:crimson_japanese2_door",
    "mcwdoors:warped_japanese2_door",
    "mcwdoors:mangrove_japanese2_door",
    "mcwdoors:bamboo_japanese2_door",
    "mcwdoors:jail_door",
    "mcwdoors:sliding_glass_door",
    "mcwdoors:cherry_japanese_door",
    "mcwdoors:cherry_japanese2_door",
    "mcwdoors:pale_oak_japanese_door",
    "mcwdoors:pale_oak_japanese2_door",
];

/// The stable doors, `StableDoor`, a hair beside their place.
#[rustfmt::skip]
pub const STABLE: [&str; 24] = [
    "mcwdoors:oak_stable_door",
    "mcwdoors:spruce_stable_door",
    "mcwdoors:birch_stable_door",
    "mcwdoors:jungle_stable_door",
    "mcwdoors:acacia_stable_door",
    "mcwdoors:dark_oak_stable_door",
    "mcwdoors:crimson_stable_door",
    "mcwdoors:warped_stable_door",
    "mcwdoors:mangrove_stable_door",
    "mcwdoors:bamboo_stable_door",
    "mcwdoors:oak_stable_head_door",
    "mcwdoors:spruce_stable_head_door",
    "mcwdoors:birch_stable_head_door",
    "mcwdoors:jungle_stable_head_door",
    "mcwdoors:acacia_stable_head_door",
    "mcwdoors:dark_oak_stable_head_door",
    "mcwdoors:crimson_stable_head_door",
    "mcwdoors:warped_stable_head_door",
    "mcwdoors:mangrove_stable_head_door",
    "mcwdoors:bamboo_stable_head_door",
    "mcwdoors:cherry_stable_door",
    "mcwdoors:cherry_stable_head_door",
    "mcwdoors:pale_oak_stable_door",
    "mcwdoors:pale_oak_stable_head_door",
];

/// The doors that roll down, `GarageDoor`.
#[rustfmt::skip]
pub const GARAGE: [&str; 6] = [
    "mcwdoors:garage_white_door",
    "mcwdoors:garage_silver_door",
    "mcwdoors:garage_gray_door",
    "mcwdoors:garage_black_door",
    "mcwdoors:wooden_portcullis",
    "mcwdoors:iron_portcullis",
];
