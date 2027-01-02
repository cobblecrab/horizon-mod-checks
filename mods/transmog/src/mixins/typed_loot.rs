// A loot table that stands in a command.
fn typed_loot(table: &str) -> ::core::ops::ControlFlow<R<serde_json::Value>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    ::std::thread_local! {
        static ASKED: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    if ASKED.get() || !table.contains(::mod_transmog::LOOK) {
        return Continue(());
    }
    ASKED.set(true);
    let read = inline_loot_json(table);
    ASKED.set(false);
    Break(read.and_then(|mut json| {
        let fits = ::mod_transmog::packs::tidy(&mut json, &|id| mod_api::__private::item_key(id).is_some());
        if fits { Ok(json) } else { Err(err("argument.resource.validation_failed", &[])) }
    }))
}
