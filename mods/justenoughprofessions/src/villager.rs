//! The villager on the page: `RenderHelper`, `VillagerCache` and `ProfessionWrapper.drawInfo`.
use mod_api::{Compound, DrawContext, GuiEntity, GuiEntityLook, GuiEntityView, Identifier, Tag};
use std::sync::atomic::{AtomicBool, Ordering};

/// Where it stands on the page.
const FEET: [f32; 2] = [26.0, 62.0];
const HALF_BOX: f32 = 60.0;
const SIZE: f32 = 20.0;
/// The villager is a block above the middle of its box.
const DOWN: f32 = -1.0;
/// `scale / 4`.
const MOUSE: f64 = 6.25;

/// Whether the original has a villager to show already.
static MADE: AtomicBool = AtomicBool::new(false);

/// `VillagerCache.clearCache`.
pub fn forget() {
    MADE.store(false, Ordering::Relaxed);
}

/// Where the villager looks, on the whole screen. The original takes the mouse from the page's corner, makes that six times as far,
/// and then means a place on the screen. So the eyes don't really follow the mouse.
fn look([x, y]: [f64; 2]) -> [f32; 2] {
    [((x + 12.0) * MOUSE).ceil() as f32, ((y - 12.0) * MOUSE).ceil() as f32]
}

/// The box it stands in and where it looks, both from the page's corner, which is at `page` on the screen.
fn view(page: [f32; 2], mouse: [f64; 2]) -> GuiEntityView {
    let look = look(mouse);
    let feet = [0, 1].map(|i| (FEET[i] + page[i] + 0.5).floor() - page[i]);
    GuiEntityView::new(
        [feet[0] - HALF_BOX, feet[1] - HALF_BOX, feet[0] + HALF_BOX, feet[1] + HALF_BOX],
        SIZE,
        DOWN,
        GuiEntityLook::At([look[0] - page[0], look[1] - page[1]]),
    )
}

/// Draws a villager with this job.
pub fn draw(draw: &mut dyn DrawContext, job: &Identifier, mouse: [f64; 2]) {
    // The original makes its villager here, and shows it from the next time on.
    if !MADE.swap(true, Ordering::Relaxed) {
        return;
    }
    let mut data = Compound::new();
    data.insert("profession".into(), Tag::String(job.to_string().as_str().into()));
    data.insert("type".into(), Tag::String("minecraft:plains".into()));
    data.insert("level".into(), Tag::Int(1));
    let mut villager = Compound::new();
    villager.insert("VillagerData".into(), Tag::Compound(data));
    let _ = draw.entity(&GuiEntity::with_data("minecraft:villager", villager), view(draw.translation(), mouse));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stands_and_looks_where_the_original_does() {
        assert_eq!(look([0.0, 0.0]), [75.0, -75.0]);
        assert_eq!(look([10.0, 30.0]), [138.0, 113.0]);
        let view = view([200.0, 40.0], [10.0, 30.0]);
        assert_eq!(view.rect, [-34.0, 2.0, 86.0, 122.0]);
        assert_eq!((view.size, view.offset_y), (20.0, -1.0));
        // From the page's corner. Horizon adds where that is.
        assert_eq!(view.look, GuiEntityLook::At([-62.0, 73.0]));
    }
}
