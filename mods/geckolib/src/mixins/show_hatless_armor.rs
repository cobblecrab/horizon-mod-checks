fn show_hatless_armor(layers: Vec<(&Part, [f32; 4], u32, u32, bool)>) -> Vec<(&Part, [f32; 4], u32, u32, bool)> {
    crate::game::armor_stands::fnr_geckolib_armor::show();
    layers
}
