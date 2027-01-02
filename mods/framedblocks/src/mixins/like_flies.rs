// Crumbs of a frame that are brighter than those of a block, or give light. They come when somebody runs over it or lands on it.
fn like_flies(engine: &mut ParticleEngine, options: &ParticleOptions, p: [f64; 3], v: [f64; 3], anyway: bool, always: bool) -> ::core::ops::ControlFlow<()> {
    let Some((sprite, color)) = &options.block else { return ::core::ops::ControlFlow::Continue(()) };
    let Some((dark, glows)) = ::mod_framedblocks::like::crumb_marked(*color) else { return ::core::ops::ControlFlow::Continue(()) };
    let far: f64 = (0..3).map(|i| (p[i] - engine.camera[i]).powi(2)).sum();
    if anyway || far <= 1024.0 && engine.calculate_particle_level(always) != 2 {
        let mut particle = Particle::terrain(engine.random(), p, v, sprite.clone(), *color);
        for (i, bit) in [16, 8, 0].into_iter().enumerate() {
            particle.rgba[i] = dark * (*color >> bit & 255) as f32 / 255.0;
        }
        particle.set_full_bright(glows);
        engine.push(particle);
    }
    ::core::ops::ControlFlow::Break(())
}
