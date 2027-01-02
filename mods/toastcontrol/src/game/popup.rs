// What the pop-ups of every kind have in common, and the system messages:
// `crate::game::native_hooks::client_toasts::fnr_toastcontrol_popup`. See `src/rules.rs`.
use ::mod_toastcontrol::settings::Look;
use ::std::time::{Duration, Instant};
use horizon_client::hud::{HudAtlas, HudBatch};
use horizon_client::toasts::{Slide, SystemToast};

pub trait Popup {
    fn slide(&mut self) -> &mut Slide;
    fn slot(&mut self) -> &mut Option<usize>;
    /// `Toast.occupiedSlotCount`.
    fn span(&self, atlas: &HudAtlas) -> usize;
    /// `ToastInstance.update`. `forced` keeps it on the screen. The visibility it switched to, and whether it is gone.
    fn update(&mut self, multiplier: f64, forced: bool) -> (Option<bool>, bool);
    /// `Toast.getSoundEvent`: a challenge has its own sound.
    fn challenge(&self) -> bool {
        false
    }
}

impl Popup for SystemToast {
    fn slide(&mut self) -> &mut Slide {
        &mut self.slide
    }
    fn slot(&mut self) -> &mut Option<usize> {
        &mut self.slot
    }
    fn span(&self, atlas: &HudAtlas) -> usize {
        self.slot_count(atlas)
    }
    fn update(&mut self, multiplier: f64, forced: bool) -> (Option<bool>, bool) {
        if !forced {
            return SystemToast::update(self, multiplier);
        }
        let mut slide = ::std::mem::take(&mut self.slide);
        let said = slide.update_now(|fully| {
            asked(self, fully, multiplier);
            true
        });
        self.slide = slide;
        said
    }
}

/// Lets a message take note of new text, as each update does in Java also while it is forced to stay. What it takes note of is private,
/// so it gets a slide to look at that has been on the screen for `fully` milliseconds.
fn asked(toast: &mut SystemToast, fully: i64, multiplier: f64) {
    const IN: i64 = Slide::MS + 1;
    let mut slide = Slide::default();
    slide.update(0, |_| true);
    slide.update(IN - 1, |_| true);
    // The last moment it was still sliding in, so from there it counts.
    let since = Duration::from_millis((IN - 1 + fully).max(0) as u64);
    let Some(origin) = Instant::now().checked_sub(since) else { return };
    slide.origin = Some(origin);
    toast.slide = slide;
    SystemToast::update(toast, multiplier);
}

/// `animationStartTime = -1`: it slides in again. It stands still until the next update, as in Java.
pub fn again(slide: &mut Slide, shown: bool) {
    let origin = slide.origin;
    *slide = Slide::default();
    slide.origin = origin;
    slide.portion = if shown { 1.0 } else { 0.0 };
}

/// The picture behind one of the four kinds.
pub fn background(look: Look, name: &str) -> String {
    match look {
        Look::Vanilla => format!("gui/sprites/toast/{name}"),
        Look::Translucent => format!("toastcontrol:gui/sprites/toast/translucent/{name}"),
        Look::Transparent => "toastcontrol:gui/sprites/toast/transparent".to_owned(),
    }
}

/// `game` draws the game's own at the right edge, with its own picture first. This puts it at a place of ours, with another picture.
pub fn behind(batch: &mut HudBatch, atlas: &HudAtlas, look: Look, name: &str, place: [f32; 4], game: impl FnOnce(&mut HudBatch)) {
    let [x, y, w, h] = place;
    let mut own = 0;
    if look != Look::Vanilla {
        let start = batch.vertices.len();
        horizon_client::ui::blit_sprite(batch, atlas, &background(Look::Vanilla, name), x, y, w, h, u32::MAX);
        own = batch.vertices.len() - start;
        batch.vertices.truncate(start);
        horizon_client::ui::blit_sprite(batch, atlas, &background(look, name), x, y, w, h, u32::MAX);
    }
    let start = batch.vertices.len();
    // Nothing of it has come in, so it begins where the window ends.
    let width = ::std::mem::replace(&mut batch.width, x);
    game(batch);
    batch.width = width;
    for point in batch.vertices.iter_mut().skip(start).take(own) {
        point.color = 0;
    }
}

/// The size `SystemToast::draw` gives it.
pub fn system_size(toast: &SystemToast, atlas: &HudAtlas) -> [f32; 2] {
    let rows = |text| atlas.font.split_formatted(text, 200.0);
    let title = rows(&toast.title);
    let message = toast.message.as_ref().map_or_else(Vec::new, rows);
    let widest = title.iter().chain(&message).map(|line| atlas.font.width_text(line)).reduce(f32::max);
    let width = widest.unwrap_or(200.0).ceil().max(160.0) + 30.0;
    [width, 20.0 + (title.len() as f32 - 1.0 + message.len().max(1) as f32) * 12.0]
}

pub fn draw_system(toast: &mut SystemToast, atlas: &HudAtlas, batch: &mut HudBatch, [x, y]: [f32; 2], look: Look) {
    let [w, h] = system_size(toast, atlas);
    let portion = ::std::mem::take(&mut toast.slide.portion);
    behind(batch, atlas, look, "system", [x, y, w, h], |batch| toast.draw(atlas, batch, y));
    toast.slide.portion = portion;
}
