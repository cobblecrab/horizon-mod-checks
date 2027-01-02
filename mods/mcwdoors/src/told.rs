// The same in each of Macaw's mods: change tools/macaw/shared, then run tools/macaw/generate.py.
//! What an item says below its name, in grey.
use mod_api::text::TextStyle;
use mod_api::{ClientHost, ItemPart, Registrar, Text, TooltipEvent};

struct Told(&'static str);

#[mod_api::horizon_part]
impl ItemPart for Told {
    fn tooltip(&self, _: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        let mut style = TextStyle::default();
        style.color = Some("gray".into());
        let line = Text::translate(self.0, vec![]).with_style(style);
        event.lines.push((line, 0xFFFF_FFFF));
    }
}

pub fn register(registrar: &mut dyn Registrar) {
    for &(item, text) in &crate::names::TOLD {
        let item = registrar.item_key(item);
        registrar.item_part(item, Told(text));
    }
}
