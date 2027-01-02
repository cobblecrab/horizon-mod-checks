fn sky_sounds(sounds: horizon_client::ambience::AmbientSounds, biome: &str) -> horizon_client::ambience::AmbientSounds {
    crate::game::world_gen_snapshot::fnr_litho_sky::sounds(sounds, biome)
}
