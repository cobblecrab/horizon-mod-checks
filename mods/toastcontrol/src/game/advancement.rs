// The pop-ups of advancements and recipes: `crate::game::advancements::fnr_toastcontrol`.
use super::{Frame, Game, Toast};
use horizon_client::hud::{HudAtlas, HudBatch};
use horizon_client::toasts::Slide;
use crate::game::native_hooks::client_toasts::fnr_toastcontrol_popup::{Popup, behind};
use ::mod_toastcontrol::settings::Look;
use ::std::time::Instant;

pub const SIZE: [f32; 2] = [160.0, 32.0];

impl Popup for Toast {
    fn slide(&mut self) -> &mut Slide {
        &mut self.slide
    }
    fn slot(&mut self) -> &mut Option<usize> {
        &mut self.slot
    }
    fn span(&self, _: &HudAtlas) -> usize {
        1
    }
    fn update(&mut self, multiplier: f64, forced: bool) -> (Option<bool>, bool) {
        let origin = *self.slide.origin.get_or_insert_with(Instant::now);
        let mut slide = ::std::mem::take(&mut self.slide);
        let now = origin.elapsed().as_millis() as i64;
        // Asks also when forced: a recipe that came in the meantime counts from now.
        let said = slide.update(now, |fully| self.wants_show(fully, multiplier) || forced);
        self.slide = slide;
        said
    }
    fn challenge(&self) -> bool {
        !self.is_recipe() && self.frame == Frame::Challenge
    }
}

/// Lets the game draw it at a place of ours, with another picture behind it.
pub fn draw(game: &mut Game<'_>, batch: &mut HudBatch, index: usize, [x, y]: [f32; 2], look: Look, multiplier: f64) {
    let toast = &mut game.adv.toasts[index];
    let name = if toast.is_recipe() { "recipe" } else { "advancement" };
    // The game's own takes the portion of its width off the window's.
    let portion = ::std::mem::take(&mut toast.slide.portion);
    behind(batch, &game.gui.atlas, look, name, [x, y, SIZE[0], SIZE[1]], |batch| game.draw_toast(batch, index, y, multiplier));
    game.adv.toasts[index].slide.portion = portion;
}
