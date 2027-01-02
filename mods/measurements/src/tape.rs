//! The boxes a player measured. In the original they are in one list in the player's own game, and no server knows of them.
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

use crate::colours::DYES;
use crate::drawing::{self, Line};
use crate::settings::Settings;

pub type Block = [i32; 3];

/// `MeasurementBox`.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    pub start: Block,
    pub end: Block,
    /// Where it was begun. It's only seen there.
    pub dimension: String,
    pub finished: bool,
    pub lines: u32,
    pub numbers: [u32; 3],
}

/// `BoxHandler`, and what the drawing keeps between two pictures.
#[derive(Default)]
pub struct Tape {
    pub boxes: Vec<Measured>,
    /// The block the crosshair was on when this tick began.
    aim: Option<Block>,
    /// The lines for this picture, and those for the next one. In Java the lines are handed over just after the game drew
    /// that sort of line, so they are always one picture behind the numbers.
    due: Vec<Line>,
    next: Vec<Line>,
}

/// One of the sixteen dyes, by chance.
fn any_dye() -> usize {
    RandomState::new().hash_one(0_u8) as usize % DYES.len()
}

impl Tape {
    /// `BoxHandler.addBox`, without crouching.
    pub fn click(&mut self, block: Block, dimension: &str, settings: &Settings) {
        self.aim = Some(block);
        match self.boxes.last_mut() {
            Some(last) if !last.finished => {
                last.end = block;
                last.finished = true;
            }
            _ => self.boxes.push(Measured {
                start: block,
                end: block,
                dimension: dimension.to_owned(),
                finished: false,
                lines: settings.line_colour.of_lines(any_dye),
                numbers: settings.text_colour.of_numbers(any_dye),
            }),
        }
    }

    /// `BoxHandler.undo`.
    pub fn undo(&mut self) {
        self.boxes.pop();
    }

    /// Whether the last box still follows the crosshair.
    pub fn follows(&self) -> bool {
        self.boxes.last().is_some_and(|last| !last.finished)
    }

    pub fn aimed_at(&mut self, block: Option<Block>) {
        self.aim = block;
    }

    /// `ClientClass.onPlayerTick`.
    pub fn tick(&mut self, holding: bool) {
        if !holding {
            self.boxes.clear();
        } else if let Some(last) = self.boxes.last_mut()
            && !last.finished
            && let Some(block) = self.aim
        {
            last.end = block;
        }
    }

    /// Makes the lines for the next picture, and gives back the numbers for this one.
    pub fn draw(&mut self, holding: bool, dimension: &str, camera: [f64; 3], settings: &Settings) -> Vec<drawing::Number> {
        std::mem::swap(&mut self.due, &mut self.next);
        self.next.clear();
        let mut numbers = Vec::new();
        if holding {
            for measured in self.boxes.iter().filter(|measured| measured.dimension == dimension) {
                self.next.extend(drawing::lines(measured, camera, settings));
                numbers.extend(drawing::numbers(measured, camera, settings));
            }
        }
        numbers
    }

    /// The lines of this picture, each once.
    pub fn due(&mut self) -> std::vec::Drain<'_, Line> {
        self.due.drain(..)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: &str = "minecraft:overworld";

    fn ends(tape: &Tape) -> Vec<(Block, Block, bool)> {
        tape.boxes.iter().map(|b| (b.start, b.end, b.finished)).collect()
    }

    #[test]
    fn two_clicks_make_a_box_and_the_third_begins_another() {
        let (mut tape, settings) = (Tape::default(), Settings::default());
        tape.click([1, 2, 3], HERE, &settings);
        assert!(tape.follows());
        tape.click([4, 2, 3], HERE, &settings);
        assert!(!tape.follows());
        tape.click([9, 9, 9], HERE, &settings);
        assert_eq!(ends(&tape), [([1, 2, 3], [4, 2, 3], true), ([9, 9, 9], [9, 9, 9], false)]);
        tape.undo();
        assert_eq!(tape.boxes.len(), 1);
        tape.undo();
        tape.undo();
        assert!(tape.boxes.is_empty());
    }

    #[test]
    fn an_unfinished_box_follows_the_crosshair() {
        let (mut tape, settings) = (Tape::default(), Settings::default());
        tape.click([0, 0, 0], HERE, &settings);
        tape.tick(true);
        assert_eq!(ends(&tape), [([0, 0, 0], [0, 0, 0], false)]);
        tape.aimed_at(Some([0, 5, 0]));
        tape.tick(true);
        assert_eq!(tape.boxes[0].end, [0, 5, 0]);
        // Nothing or a mob under the crosshair: the box stays as it was.
        tape.aimed_at(None);
        tape.tick(true);
        assert_eq!(tape.boxes[0].end, [0, 5, 0]);
        tape.click([0, 6, 0], HERE, &settings);
        tape.aimed_at(Some([7, 7, 7]));
        tape.tick(true);
        assert_eq!(ends(&tape), [([0, 0, 0], [0, 6, 0], true)]);
        tape.tick(false);
        assert!(tape.boxes.is_empty());
    }

    /// In the original too: the box keeps the place where it was begun.
    #[test]
    fn a_box_can_be_finished_in_another_dimension() {
        let (mut tape, settings) = (Tape::default(), Settings::default());
        tape.click([0, 0, 0], HERE, &settings);
        tape.click([8, 0, 0], "minecraft:the_nether", &settings);
        assert_eq!((tape.boxes.len(), tape.boxes[0].dimension.as_str(), tape.boxes[0].finished), (1, HERE, true));
        assert!(tape.draw(true, "minecraft:the_nether", [0.0; 3], &settings).is_empty());
        assert_eq!(tape.draw(true, HERE, [0.0; 3], &settings).len(), 3);
    }

    #[test]
    fn the_lines_come_one_picture_after_the_numbers() {
        let (mut tape, settings) = (Tape::default(), Settings::default());
        tape.click([0, 0, 0], HERE, &settings);
        assert_eq!((tape.draw(true, HERE, [0.0; 3], &settings).len(), tape.due().count()), (3, 0));
        assert_eq!((tape.draw(true, HERE, [0.0; 3], &settings).len(), tape.due().count()), (3, 12));
        assert_eq!((tape.draw(false, HERE, [0.0; 3], &settings).len(), tape.due().count()), (0, 12));
        assert_eq!((tape.draw(false, HERE, [0.0; 3], &settings).len(), tape.due().count()), (0, 0));
    }
}
