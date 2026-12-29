// As the function itself, but with our biome modifiers too.
fn known_biomes(
    resources: &std::path::Path,
    base: &Arc<horizon_client::biome::Biomes>,
    enabled: &[&horizon_client::datapack::DataPack],
) -> ::core::ops::ControlFlow<Arc<horizon_client::biome::Biomes>> {
    let (overrides, _) = horizon_client::datapack::worldgen_overrides(enabled, |_| true);
    let mut modifiers: Vec<[String; 3]> = ::mod_api::__private::biome_modifier_declarations()
        .iter()
        .filter_map(|other| Some([other.id.split_once(':')?.0.to_owned(), other.file(), other.json()]))
        .collect();
    modifiers.extend(::mod_geore::growing::modifiers());
    let modified = match horizon_client::mod_content::biome_modifiers_over_packs(resources, &overrides, &modifiers) {
        Ok(modified) => modified,
        Err(error) => {
            log::warn!("Horizon: biome modifiers over data packs: {error}");
            None
        }
    };
    let overrides = modified.unwrap_or(overrides);
    let packed: Vec<(String, serde_json::Value)> = overrides
        .entries("biomes")
        .filter_map(|(id, json)| Some((id.to_owned(), serde_json::from_str(json).ok()?)))
        .collect();
    ::core::ops::ControlFlow::Break(match packed.is_empty() {
        true => base.clone(),
        false => Arc::new(base.with_packs(packed.iter().map(|(id, biome)| (id.as_str(), biome)))),
    })
}
