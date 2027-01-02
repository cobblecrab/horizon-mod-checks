// The clothes that this mod's tags give the villagers of a biome go over those of the data packs. The game's own function is
// asked first, and this lets it be the second time.
fn villager_clothes(stack: &PackStack, contributed: &Vec<(String, Vec<u8>)>) -> ::core::ops::ControlFlow<Vec<(String, Vec<Vec<u8>>)>> {
    ::std::thread_local! {
        static ASKED: ::core::cell::Cell<bool> = const { ::core::cell::Cell::new(false) };
    }
    if ASKED.replace(true) {
        return ::core::ops::ControlFlow::Continue(());
    }
    let mut files = overlay_files(stack, contributed.clone());
    ASKED.set(false);
    ::mod_lithostitched::biomes::clothes(&mut files);
    ::core::ops::ControlFlow::Break(files)
}
