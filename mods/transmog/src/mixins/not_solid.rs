// The original's table is a `dynamicShape` block, which the game never takes for a solid one: nothing that needs a solid
// block stands on it, and a cactus doesn't mind it. Horizon goes by a block's shape and has no word for this, so it is
// told in the list it made of all blocks, just before it reads that.
fn not_solid(root: &std::path::Path, assets: &Assets) {
    let Some(table) = assets.registry.default_state("transmog:transmogrification_table") else { return };
    let list = root.join("block-behaviours.json");
    let told = ::std::fs::read(&list).and_then(|mut blocks| match ::mod_transmog::solid::unset(&mut blocks, table.0 as usize) {
        None => Err(::std::io::Error::other("the table isn't in it")),
        Some(false) => Ok(()),
        Some(true) => {
            // As a new file: another game may be reading the old one.
            let new = root.join(::std::format!("transmog-{}.tmp", ::std::process::id()));
            ::std::fs::write(&new, &blocks)?;
            ::std::fs::rename(&new, &list)
        }
    });
    if let Err(trouble) = told {
        { use std::io::Write as _; let _ = writeln!(std::io::stderr(), "[transmog] {}: {trouble}. Other blocks take the table for a solid block.", list.display()); }
    }
}
