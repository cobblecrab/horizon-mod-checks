// How every block looks and what light does to it, for `mod_framedblocks::draw`, which may not look into the game itself:
// `crate::game::api_values::fnr_framedblocks_looks`.
use ::horizon_assets::model::Direction as Side;
use ::horizon_assets::resource_source::ResourceSource;
use ::horizon_client::blocks::BlockFacts;
use ::horizon_client_render::mesher::{MeshTables, TintSource};
use ::horizon_client_render::streaming::WorkerContext;
use ::horizon_core::geometry::Direction;
use ::horizon_core::position::BlockPos;
use ::horizon_world::block_render::FaceVisibility;
use ::horizon_world::registry::BlockStateId;
use ::mod_framedblocks::cut::Dir;
use ::mod_framedblocks::draw::game::{Face, Facts, Game as Drawing, Model, Tint, set_game};
use ::std::cell::RefCell;
use ::std::collections::HashMap;
use ::std::sync::{Arc, Mutex};

struct Looks {
    context: Arc<WorkerContext>,
    values: ::horizon_client_render::mesher::ModTintValues,
    /// The number of each block's first state.
    first: HashMap<mod_api::BlockKey, u32>,
    sprites: HashMap<u32, String>,
    cutout_leaves: bool,
    /// Tells the copies of `visibility` that threads keep apart.
    count: usize,
}

const SIDES: [Direction; 6] =
    [Direction::Down, Direction::Up, Direction::North, Direction::South, Direction::West, Direction::East];

fn dir(side: Side) -> Dir {
    match side {
        Side::Down => Dir::Down,
        Side::Up => Dir::Up,
        Side::North => Dir::North,
        Side::South => Dir::South,
        Side::West => Dir::West,
        Side::East => Dir::East,
    }
}

thread_local! {
    /// The game's own cache of which shapes cover which: every thread needs one it can write in.
    static VISIBILITY: RefCell<Option<(usize, FaceVisibility)>> = const { RefCell::new(None) };
}

impl Drawing for Looks {
    fn number(&self, state: mod_api::BlockState) -> u32 {
        self.first.get(&state.block()).map_or(0, |first| first + u32::from(state.ordinal()))
    }

    fn state(&self, number: u32) -> mod_api::BlockState {
        self.values.states[number as usize].clone()
    }

    fn metadata(&self) -> &dyn mod_api::BlockMetadata {
        self.values.metadata
    }

    fn facts(&self, state: u32) -> Facts {
        let tables = &self.context.tables;
        let id = BlockStateId(state as _);
        let Some(facts) = tables.facts(id) else { return Facts::default() };
        Facts {
            shade: facts.shade,
            emission: facts.emission,
            permeable: facts.light_permeable,
            solid: facts.solid_render,
            // A block that can't hide anything has no face that does.
            occludes: tables.visibility.occlusion_face(id, Direction::Down).is_some_and(|(face, _)| face != 0),
            emissive: facts.emissive,
            full: facts.full_collision,
            framed: ::mod_framedblocks::states::number(self.values.states[state as usize].block()).is_some(),
            tier: tables.hdr_tier(id),
        }
    }

    fn models(&self, state: u32, [x, y, z]: [i32; 3], out: &mut Vec<u32>) {
        out.clear();
        let _ = self.context.render.model_catalog.model_slots_at(BlockStateId(state as _), BlockPos::new(x, y, z), out);
    }

    fn model(&self, number: u32) -> Model {
        let Some(model) = self.context.render.model_catalog.model_by_slot(number) else { return Model::default() };
        let faces = model.faces.iter().map(|face| {
            let quad = &face.quad;
            Face {
                positions: quad.positions,
                uvs: quad.uv,
                facing: dir(quad.facing),
                cull: quad.cull.map(dir),
                tint: quad.tint_index,
                shade: quad.shade,
                shaded_as: quad.shade_direction_override.map(dir),
                light: quad.light,
                color: quad.color.map(|color| color as u32),
                smooth: quad.ambient_occlusion,
                sprite: face.layer,
                translucent: face.translucent,
                opaque: face.opaque,
            }
        });
        Model { smooth: model.ambient_occlusion, faces: faces.collect() }
    }

    fn own_model(&self, name: &str) -> Option<u32> {
        self.context.render.model_catalog.standalone_slot(name)
    }

    fn shows(&self, own: u32, neighbour: u32, side: Dir) -> bool {
        VISIBILITY.with_borrow_mut(|kept| {
            if kept.as_ref().is_none_or(|(count, _)| *count != self.count) {
                *kept = Some((self.count, self.context.tables.visibility.clone()));
            }
            let (_, visibility) = kept.as_mut().expect("it was just put there");
            visibility
                .should_render_face(BlockStateId(own as _), BlockStateId(neighbour as _), SIDES[side as usize], self.cutout_leaves)
                .unwrap_or(true)
        })
    }

    fn skips(&self, own: u32, neighbour: u32, side: Dir) -> bool {
        let (own, neighbour) = (BlockStateId(own as _), BlockStateId(neighbour as _));
        let visibility = &self.context.tables.visibility;
        visibility.skip_rendering(own, neighbour, SIDES[side as usize], self.cutout_leaves).unwrap_or(false)
    }

    fn cutout_leaves(&self) -> bool {
        self.cutout_leaves
    }

    fn tint(&self, state: u32, index: i32) -> Option<Tint> {
        Some(match self.context.tables.tint_source(BlockStateId(state as _), index)? {
            TintSource::Grass => Tint::Grass,
            TintSource::Foliage => Tint::Foliage,
            TintSource::DryFoliage => Tint::DryFoliage,
            TintSource::Water => Tint::Water,
            TintSource::Fixed(color) => Tint::Fixed(color),
            _ => return None,
        })
    }

    fn sprite(&self, number: u32) -> Option<&str> {
        self.sprites.get(&number).map(String::as_str)
    }

    fn particle(&self, state: u32) -> Option<String> {
        // `Game::block_particle_layer`, which can only be asked with the whole game at hand.
        let catalog = &self.context.render.model_catalog;
        let state = BlockStateId(state as _);
        let layer = catalog.particle(state).or_else(|| {
            let models = catalog.collect(state, BlockPos::new(0, 0, 0)).ok()?;
            models.iter().flat_map(|(_, model)| model.faces.iter()).next().map(|face| face.layer)
        })?;
        self.sprites.get(&layer).cloned()
    }

    fn sprite_number(&self, name: &str) -> Option<u32> {
        let layers = &self.context.render.sprite_layers;
        let other = || match name.strip_prefix("minecraft:") {
            Some(name) => layers.get(name),
            None => layers.get(&format!("minecraft:{name}")),
        };
        layers.get(name).or_else(other).copied()
    }
}

/// What the threads that draw sections get, but with frames that let the sky through as bright beside other blocks as glass: in
/// Java a frame is as bright as the block inside it (`IFramedBlock.getCamoShadeBrightness`), and Horizon only looks at its size.
pub fn bright(context: Arc<WorkerContext>, facts: &BlockFacts, pack: &ResourceSource) -> Arc<WorkerContext> {
    /// What came in and what went out, last time. Kept, so that nothing else can come to lie at the same place.
    static LAST: Mutex<Option<(Arc<WorkerContext>, Arc<WorkerContext>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((before, after)) = last.as_ref() {
        if Arc::ptr_eq(before, &context) || Arc::ptr_eq(after, &context) {
            return after.clone();
        }
        if Arc::ptr_eq(&before.tables, &context.tables) {
            let after = with_tables(&context, after.tables.clone());
            *last = Some((context, after.clone()));
            return after;
        }
    }
    let solid: Vec<bool> = facts.states.iter().map(|state| state.legacy_solid).collect();
    ::mod_framedblocks::place::set_solid(move |state| {
        let id: Result<BlockStateId, _> = super::TryIntoEngine::try_into_engine(&state, &());
        id.is_ok_and(|id| solid.get(id.0 as usize) == Some(&true))
    });
    // A server draws nothing.
    if context.tables.visibility.is_empty() {
        return context;
    }
    let tables = match brighter(&context, facts, pack) {
        Ok(tables) => Arc::new(tables),
        Err(error) => {
            ::log::warn!("FramedBlocks: frames with glass make the blocks beside them too dark: {error}");
            context.tables.clone()
        }
    };
    let after = with_tables(&context, tables);
    *last = Some((context, after.clone()));
    after
}

fn with_tables(context: &WorkerContext, tables: Arc<MeshTables>) -> Arc<WorkerContext> {
    Arc::new(WorkerContext {
        assets: context.assets.clone(),
        render: context.render.clone(),
        tables,
        biomes: context.biomes.clone(),
        light: context.light.clone(),
        hidden_states: context.hidden_states.clone(),
        part_tables: context.part_tables.clone(),
    })
}

fn brighter(context: &WorkerContext, facts: &BlockFacts, pack: &ResourceSource) -> Result<MeshTables, String> {
    let registry = context.assets.registry;
    let glass: Arc<str> = "TransparentBlock".into();
    // The same list for all states that had the same one, or every state gets facts of its own.
    let mut lists: HashMap<*const Arc<str>, Arc<[Arc<str>]>> = HashMap::new();
    let mut states = Vec::with_capacity(facts.states.len());
    // For frames that don't let the sky through and are bright all the same, with tinted glass or with glass in one half only. And a solid
    // one never lets the sky through, so that state is free for those with a magma block, which is drawn at its brightest.
    let mut others = vec![(0, false); facts.states.len()];
    for (number, state) in facts.states.iter().enumerate() {
        let mut state = state.clone();
        let own = registry.state(BlockStateId(number as _)).filter(|_| state.name.starts_with("framedblocks:"));
        let sky = own.and_then(|own| own.properties.get("propagates_skylight").map(|value| (own, &**value == "true")));
        let solid = own.and_then(|own| own.properties.get("solid")).is_some_and(|value| &**value == "true");
        // Only a whole one darkens what is beside it.
        let sky = sky.filter(|_| solid || state.full_collision);
        if let Some((own, false)) = sky {
            let same: Vec<(&str, &str)> = own
                .properties
                .iter()
                .map(|(key, value)| (&**key, if &**key == "propagates_skylight" { "true" } else { &**value }))
                .collect();
            others[number] = (registry.id_by_properties(&state.name, &same).map_or(0, |id| id.0 as u32), solid);
        }
        if let (Some((_, true)), true) = (sky, solid) {
            // The only name that `MeshTables` takes for one that shines.
            state.name = "minecraft:magma_block".into();
        } else if let Some((_, true)) = sky {
            let list = lists
                .entry(state.classes.as_ptr())
                .or_insert_with(|| state.classes.iter().cloned().chain([glass.clone()]).collect());
            state.classes = list.clone();
        }
        states.push(state);
    }
    ::mod_framedblocks::draw::around::set_bright(others);
    let facts = BlockFacts {
        states: states.into(),
        contacts: Default::default(),
        air: facts.air,
        woods: Default::default(),
        sign_texts: Default::default(),
        experience: Default::default(),
    };
    let tables = MeshTables::new(
        &context.assets,
        &context.render,
        &facts,
        context.tables.visibility.clone(),
        super::mod_tint_values(registry)?,
    )
    .map_err(|error| error.to_string())?;
    Ok(tables.with_polytone_colormaps(pack, registry))
}

/// Called with what the threads that draw sections get, each time that may be something else.
pub fn give(context: &Arc<WorkerContext>, cutout_leaves: bool) {
    /// Kept, so that nothing else can come to lie at the same place.
    static LAST: Mutex<Option<(Arc<WorkerContext>, bool, usize)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref().is_some_and(|(known, leaves, _)| Arc::ptr_eq(known, context) && *leaves == cutout_leaves) {
        return;
    }
    let count = last.as_ref().map_or(0, |(_, _, count)| *count) + 1;
    let Ok(Some(values)) = super::mod_tint_values(context.assets.registry) else { return };
    let mut first = HashMap::new();
    for (number, state) in values.states.iter().enumerate() {
        first.entry(state.block()).or_insert(number as u32 - u32::from(state.ordinal()));
    }
    let sprites = context.render.sprite_layers.iter().map(|(name, layer)| (*layer, name.clone())).collect();
    set_game(Arc::new(Looks { context: context.clone(), values, first, sprites, cutout_leaves, count }));
    *last = Some((context.clone(), cutout_leaves, count));
}

/// Gives the corners of frames in finished sections their own light and colour.
pub fn correct(meshes: &mut [((i32, i32, i32), ::horizon_client_render::mesher::SectionMesh)]) {
    use ::mod_framedblocks::draw::exact;
    if exact::idle() {
        return;
    }
    for (section, mesh) in meshes {
        let parts = [
            ::bytemuck::cast_slice_mut(&mut mesh.solid),
            mesh.packed.as_mut_slice(),
            ::bytemuck::cast_slice_mut(&mut mesh.translucent),
            mesh.translucent_packed.as_mut_slice(),
        ];
        exact::correct(*section, parts);
    }
}
