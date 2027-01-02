// The table's window on a player's own screen: `crate::game::native_hooks::fnr_transmog_screen`.
use ::mod_transmog::table::{FUEL, ITEM, LOOK, PER_SHARD};

use super::{Game, HudBatch, rgba};

const PICTURE: &str = "transmog:container/transmogrification_table";

/// The number of the open table's window and its fuel, `None` without one.
pub fn fuel(game: &Game) -> Option<(i32, i32)> {
    let screen = game.mod_screen.as_ref()?;
    let (window, menu) = game.remote_menu();
    (menu == ::mod_transmog::MENU && screen.window == window).then(|| (window, screen.data.first().copied().unwrap_or(0)))
}

/// Shows the fuel a click left, before the server says so.
pub fn set_fuel(game: &mut Game, window: i32, fuel: i32) {
    game.native_screen_data(window, 0, fuel as i16);
}

/// `TransmogScreen.extractBackground`, and the two names, which Horizon would put a pixel lower.
pub fn draw(game: &Game, menu: &str, data: &[i32], batch: &mut HudBatch, [x, y]: [f32; 2]) {
    if menu != ::mod_transmog::MENU {
        return;
    }
    let atlas = &game.gui.atlas;
    let Some(picture) = atlas.gui_lookup(PICTURE) else { return };
    // A resource pack's picture may be larger.
    let (wide, high) = (picture.w as f32 / 256.0, picture.h as f32 / 256.0);
    let mut part = |to: [f32; 2], from: [f32; 2], size: [f32; 2]| {
        let from = [from[0] * wide, from[1] * high, size[0] * wide, size[1] * high];
        game.native_sprite(batch, PICTURE, from, [x + to[0], y + to[1], size[0], size[1]], None);
    };
    let [item, look, shard] = [ITEM, LOOK, FUEL].map(|slot| game.slot_view(300 + slot));
    let fuel = data.first().copied().unwrap_or(0);
    part([0.0, 0.0], [0.0, 0.0], [176.0, 166.0]);
    if look.is_some() {
        part([86.0, 40.0], [37.0, 40.0], [18.0, 18.0]);
    }
    if shard.is_some() {
        part([10.0, 16.0], [37.0, 40.0], [18.0, 18.0]);
    }
    if fuel > 0 {
        let high = (21.0 * (fuel as f32 / PER_SHARD as f32)).floor();
        part([12.0, 38.0], [176.0, 0.0], [14.0, high]);
        if let (Some(item), Some(look)) = (&item, &look)
            && crate::game::lan_crafting::fnr_transmog_menu::changes_nothing(game.res.items(), item, look)
        {
            part([110.0, 39.0], [176.0, 21.0], [28.0, 21.0]);
        }
    }
    let grey = rgba(64, 64, 64, 255);
    if let Some(title) = game.remote_menu_title() {
        batch.text_styled(atlas, &title, x + 8.0, y + 6.0, grey, false);
    }
    let inventory = game.translate_with_fallback("container.inventory", "Inventory");
    batch.text(atlas, &inventory, x + 8.0, y + 72.0, grey, false);
}
