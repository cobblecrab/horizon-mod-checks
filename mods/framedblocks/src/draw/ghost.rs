//! The quads of a block that isn't there: the one that a click would put down.
use super::exact::Corners;
use super::store::{Look, Near};
use super::{Bench, Part, Surroundings, Work, framed_facts, game, states};
use std::sync::Arc;

use mod_api::{BlockAndTintGetter, BlockState};

/// The quads of `state` at `pos` in `level`, with their textures, counted from `pos`.
pub fn quads(level: &dyn BlockAndTintGetter, pos: [i32; 3], state: BlockState, look: Look) -> Vec<(u32, Corners)> {
    let Some((game, count)) = game::game() else { return Vec::new() };
    let look = Arc::new(look);
    let near = Near::ghost(pos, look.clone());
    let frame = |pos, facts| framed_facts(&*game, &near, pos, facts);
    let Bench { mut around, mut numbers, mut drawn, mut exact } = Bench::default();
    let mut around = Surroundings { around: &mut around, game: &*game, level, origin: pos, frame: &frame };
    around.begin();
    let mut quads = Vec::new();
    let mut work = Work {
        game: &*game,
        count,
        near: &near,
        level,
        origin: pos,
        around,
        numbers: &mut numbers,
        drawn: &mut drawn,
        exact: &mut exact,
        item: None,
        ghost: Some(&mut quads),
        instead: None,
    };
    match states::of(game.metadata(), state) {
        Some(of) => work.framed(pos, state, of, &look),
        None => work.whole_block(pos, state, &look),
    }
    quads
}

impl Work<'_> {
    /// A block that isn't a frame, such as a rail on its way into a slope.
    fn whole_block(&mut self, pos: [i32; 3], state: BlockState, look: &Look) {
        let own = self.game.number(state);
        self.game.models(own, pos, self.numbers);
        let part = Part { of: (0, Default::default()), shown: (0, Default::default()), second: false, look, camo: None };
        for number in 0..self.numbers.len() {
            let model = self.game.model(self.numbers[number]);
            for face in model.faces {
                let hides = |side| !self.game.shows(own, self.around.state(super::Dir::normal(side)), side);
                if !face.cull.is_some_and(hides) {
                    self.quad([0; 3], pos, part, own, &super::Piece::own(face, model.smooth));
                }
            }
        }
    }
}
