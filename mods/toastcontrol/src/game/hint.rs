// The hints of the tutorial: `crate::game::tutorial::fnr_toastcontrol`. What it draws is Horizon's `draw_tutorial_toasts`, with a place
// and a picture of ours.
use super::{Hint, HintToast, social_hint_progress};
use crate::game::Game;
use horizon_client::hud::{HudAtlas, HudBatch};
use horizon_client::toasts::Slide;
use crate::game::native_hooks::client_toasts::fnr_toastcontrol_popup::{Popup, background};
use ::mod_toastcontrol::settings::Look;

impl Popup for HintToast {
    fn slide(&mut self) -> &mut Slide {
        &mut self.slide
    }
    fn slot(&mut self) -> &mut Option<usize> {
        &mut self.slot
    }
    fn span(&self, _: &HudAtlas) -> usize {
        self.slots
    }
    fn update(&mut self, _: f64, forced: bool) -> (Option<bool>, bool) {
        let social = self.hint == Hint::SocialInteractions;
        let wanted = self.wanted;
        let said = self.slide.update_now(|fully| forced || wanted && (!social || social_hint_progress(fully).0));
        let fully = self.slide.fully_for;
        if social {
            let (_, progress) = social_hint_progress(fully);
            self.progress = Some(progress);
            self.smooth = progress;
        } else if let Some(progress) = self.progress {
            let delta = ((fully - self.last_smooth) as f32 / 100.0).clamp(0.0, 1.0);
            self.smooth += (progress - self.smooth) * delta;
            self.last_smooth = fully;
        }
        said
    }
}

/// The hint of now comes, the others go. The first half of `draw_tutorial_toasts`.
pub fn wanted(game: &mut Game<'_>) {
    let wanted = game.tutorial.hint();
    if wanted.map(|(hint, _)| hint) != game.tutorial.cancelled_hint {
        game.tutorial.cancelled_hint = None;
    }
    for toast in &mut game.tutorial_toasts {
        if toast.hint == Hint::SocialInteractions {
            continue;
        }
        toast.wanted = wanted.is_some_and(|(hint, _)| hint == toast.hint);
        if toast.wanted {
            toast.progress = wanted.and_then(|(_, progress)| progress);
        }
    }
    if let Some((hint, progress)) = wanted
        && game.tutorial.cancelled_hint != Some(hint)
        && !game.tutorial_toasts.iter().any(|toast| toast.wanted && toast.hint == hint)
    {
        match game.tutorial_toast(hint, progress) {
            Some(toast) => game.tutorial_toasts.push(toast),
            None => game.tutorial.cancelled_hint = Some(hint),
        }
    }
    game.tutorial_toasts.retain(|toast| toast.slot.is_some() || toast.wanted);
}

/// A hint that was cleared doesn't come back.
pub fn clear(game: &mut Game<'_>) {
    game.tutorial_toasts.clear();
    game.tutorial.cancelled_hint = game.tutorial.hint().map(|(hint, _)| hint);
}

pub fn size(toast: &HintToast) -> [f32; 2] {
    [160.0, (10 + 11 * toast.lines.len().max(2)) as f32]
}

pub fn draw(toast: &HintToast, atlas: &HudAtlas, batch: &mut HudBatch, [x, y]: [f32; 2], look: Look) {
    let [width, height] = size(toast);
    let picture = background(look, "tutorial");
    if look == Look::Vanilla {
        horizon_client::ui::nine_slice(batch, atlas, &picture, x, y, width, height, u32::MAX);
    } else {
        horizon_client::ui::blit_sprite(batch, atlas, &picture, x, y, width, height, u32::MAX);
    }
    let icon = match toast.hint {
        Hint::Move => "toast/movement_keys",
        Hint::Look => "toast/mouse",
        Hint::FindTree | Hint::PunchTree => "toast/tree",
        Hint::OpenInventory => "toast/recipe_book",
        Hint::CraftPlanks => "toast/wooden_planks",
        Hint::SocialInteractions => "pause_menu/other_players",
    };
    batch.sprite_scaled(atlas, &format!("gui/sprites/{icon}"), x + 6.0, y + 6.0, 20.0, 20.0, u32::MAX);
    let lines = toast.lines.len();
    let text_y = y + 7.0 + ((lines.max(2) - lines) * 11) as f32 / 2.0;
    for (n, (line, _)) in toast.lines.iter().enumerate() {
        let color = if n < toast.title_lines { 0xFF50_0050 } else { 0xFF00_0000 };
        batch.text_styled(atlas, line, x + 30.0, text_y + 11.0 * n as f32, color, false);
    }
    if let Some(progress) = toast.progress {
        let color = if progress >= toast.smooth { 0xFF00_5500 } else { 0xFF55_0000 };
        batch.fill(atlas, x + 3.0, y + height - 4.0, 154.0, 1.0, u32::MAX);
        batch.fill(atlas, x + 3.0, y + height - 4.0, 154.0 * toast.smooth.clamp(0.0, 1.0), 1.0, color);
    }
}
