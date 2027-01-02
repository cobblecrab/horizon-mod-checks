//! Things worn in a Curios slot are drawn with the drawing of what they look like: `CuriosLayerMixin`. In Java this link has
//! done nothing since Curios moved the class it changes, and the pack owner wanted it to work again.
use std::collections::HashMap;
use std::sync::OnceLock;

use ::curios::drawing::{self, DrawnAs};
use mod_api::{ClientHost, ItemKey, ItemStack};

use crate::looks;

/// Every item that has a drawing, by its name.
static DRAWN: OnceLock<HashMap<String, ItemKey>> = OnceLock::new();

pub fn register() {
    drawing::choose(drawn_as);
}

/// Every mod has registered its drawings by the first tick.
pub fn learn(host: &dyn ClientHost) {
    DRAWN.get_or_init(|| drawing::items().into_iter().map(|item| (item.id(host).to_string(), item)).collect());
}

/// `TransmogUtils.getAppearanceStackOrOriginal(in).getItem()`.
fn drawn_as(stack: &ItemStack) -> DrawnAs {
    let Some(look) = looks::name_of_look(stack) else { return DrawnAs::Itself };
    if !looks::in_world() {
        return DrawnAs::Itself;
    }
    // A void fragment has no drawing either, and in Java it's an empty stack here.
    DRAWN.get().and_then(|drawn| drawn.get(&look)).map_or(DrawnAs::Nothing, |item| DrawnAs::Item(*item))
}
