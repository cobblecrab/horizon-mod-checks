//! The list screen without its drawing: where everything is, what a click or a key does, and which rows show
//! (`ExplorersCompassScreen`, `StructureSearchList`, and what Minecraft's own lists and buttons do under them).
//! Shares its code with our Nature's Compass, by the same maker, which had it first.
use std::cmp::Ordering;

use crate::java;
use crate::names::{Known, Row, say};

/// A row and the picture of its levels, in GUI pixels.
pub const ROW: [i32; 2] = [270, 50];
const TOP: i32 = 40;
/// Two clicks within this many milliseconds are a double click.
const DOUBLE_CLICK: u64 = 250;

/// In the order Tab goes through them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Search,
    Group,
    Next,
    Sort,
    Teleport,
    Cancel,
    Box,
    List,
}

const PARTS: [Part; 8] =
    [Part::Search, Part::Group, Part::Next, Part::Sort, Part::Teleport, Part::Cancel, Part::Box, Part::List];
pub const BUTTONS: [Part; 6] = [Part::Search, Part::Group, Part::Next, Part::Sort, Part::Teleport, Part::Cancel];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    Source,
    Dimension,
    Levels,
    Group,
}

impl Sort {
    fn next(self) -> Self {
        match self {
            Self::Name => Self::Source,
            Self::Source => Self::Dimension,
            Self::Dimension => Self::Levels,
            Self::Levels => Self::Group,
            Self::Group => Self::Name,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Name => "string.explorerscompass.name",
            Self::Source => "string.explorerscompass.source",
            Self::Dimension => "string.explorerscompass.dimension",
            Self::Levels => "string.explorerscompass.levels",
            Self::Group => "string.explorerscompass.group",
        }
    }

    fn compare(self, a: &Row, b: &Row) -> Ordering {
        match self {
            Self::Name => java::compare(&a.name, &b.name),
            Self::Source => java::compare(&a.source, &b.source),
            Self::Dimension => java::compare(&a.dimensions, &b.dimensions),
            // As words, so 10 comes before 2.
            Self::Levels => a.levels.to_string().cmp(&b.levels.to_string()),
            // `Identifier.compareTo`: the part after the colon first.
            Self::Group => {
                let [a, b] = [&a.group, &b.group].map(|id| id.split_once(':').unwrap_or(("", id)));
                java::compare(a.1, b.1).then_with(|| java::compare(a.0, b.0))
            }
        }
    }
}

/// What a click or a key asks of the game.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Nothing,
    /// The click is for the search box.
    Box,
    Search(String),
    Group(String),
    Next,
    Teleport,
    Close,
}

/// What came of a click or a key. `clicks` is how many times the button sound plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Done {
    pub act: Act,
    pub clicks: usize,
    /// Whether the screen used it up.
    pub taken: bool,
}

const LEFT_ALONE: Done = Done { act: Act::Nothing, clicks: 0, taken: false };
const TAKEN: Done = Done { act: Act::Nothing, clicks: 0, taken: true };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

impl Way {
    fn sideways(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
    fn positive(self) -> bool {
        matches!(self, Self::Down | Self::Right)
    }
    fn after(self, a: i32, b: i32) -> bool {
        if self.positive() { a > b } else { a < b }
    }
}

/// `[x, y, width, height]`, with what `ScreenRectangle` works out from it.
pub type Rect = [i32; 4];

fn low(rect: Rect, sideways: bool) -> i32 {
    if sideways { rect[0] } else { rect[1] }
}

fn high(rect: Rect, sideways: bool) -> i32 {
    if sideways { rect[0] + rect[2] - 1 } else { rect[1] + rect[3] - 1 }
}

/// The side of `rect` in a direction, and the side where one comes in from there.
fn far(rect: Rect, way: Way) -> i32 {
    if way.positive() { high(rect, way.sideways()) } else { low(rect, way.sideways()) }
}

fn near(rect: Rect, way: Way) -> i32 {
    if way.positive() { low(rect, way.sideways()) } else { high(rect, way.sideways()) }
}

fn middle(rect: Rect, sideways: bool) -> i32 {
    (high(rect, sideways) + low(rect, sideways)) / 2
}

/// The line one pixel wide just outside `rect` (`getBorder`).
fn border(rect: Rect, way: Way) -> Rect {
    let at = far(rect, way) + if way.positive() { 1 } else { -1 };
    if way.sideways() { [at, rect[1], 1, rect[3]] } else { [rect[0], at, rect[2], 1] }
}

fn holds(rect: Rect, at: [f64; 2]) -> bool {
    (0..2).all(|i| at[i] >= f64::from(rect[i]) && at[i] < f64::from(rect[i] + rect[i + 2]))
}

/// The player at the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Purse {
    pub levels: i32,
    /// In creative mode everything can be picked.
    pub infinite: bool,
}

/// The open screen.
pub struct Screen {
    size: [i32; 2],
    list: [i32; 2],
    rows: Vec<Row>,
    /// The rows that show, in order.
    shown: Vec<usize>,
    selected: Option<usize>,
    /// The structure the compass found, and which the list starts on.
    found: Option<String>,
    sort: Sort,
    scroll: f64,
    pub purse: Purse,
    can_teleport: bool,
    can_next: bool,
    /// As the last tick left them.
    search_active: bool,
    found_active: bool,
    focus: Option<Part>,
    /// Whether a row of the list has the focus, and not only the list.
    row_focused: bool,
    /// The last thing used to move through the screen was the keyboard.
    keyboard: bool,
    dragging: bool,
    scrolling: bool,
    last_click: Option<(i32, u64)>,
}

impl Screen {
    pub fn new(size: [i32; 2], rows: Vec<Row>, found: Option<String>, purse: Purse, can_teleport: bool, can_next: bool) -> Self {
        let mut screen = Self {
            size,
            list: [size[0] + 110, size[1] - 50],
            shown: (0..rows.len()).collect(),
            rows,
            selected: None,
            found,
            sort: Sort::Name,
            scroll: 0.0,
            purse,
            can_teleport,
            can_next,
            search_active: false,
            found_active: false,
            focus: None,
            row_focused: false,
            keyboard: false,
            dragging: false,
            scrolling: false,
            last_click: None,
        };
        screen.start_on_found();
        screen
    }

    /// The server's news came in: the list is made anew.
    pub fn news(&mut self, rows: Vec<Row>, purse: Purse, can_teleport: bool, can_next: bool) {
        self.shown = (0..rows.len()).collect();
        self.rows = rows;
        self.purse = purse;
        self.can_teleport = can_teleport;
        self.can_next = can_next;
        self.list = [self.size[0] + 110, self.size[1] - 50];
        self.scrolling = false;
        if self.focus == Some(Part::List) {
            self.focus = None;
        }
        self.row_focused = false;
        self.start_on_found();
    }

    fn start_on_found(&mut self) {
        let found = self.found.as_ref();
        let found = self.rows.iter().position(|row| Some(&row.id) == found);
        self.refresh(found);
    }

    /// The window changed: buttons and an empty search box in their new places. The original's list goes away here, ours takes
    /// the new size (D106).
    pub fn resize(&mut self, size: [i32; 2]) -> bool {
        if self.size == size {
            return false;
        }
        self.size = size;
        self.list = [size[0] + 110, size[1] - 50];
        self.scroll_to(self.scroll);
        self.focus = None;
        self.row_focused = false;
        self.search_active = false;
        self.found_active = false;
        if self.keyboard {
            self.tab(true);
        }
        true
    }

    /// Twenty times a second.
    pub fn tick(&mut self) {
        let selected = self.selected.map(|row| &self.rows[row].id);
        self.search_active = selected.is_some();
        self.found_active = selected.is_some() && selected == self.found.as_ref();
    }

    pub fn row(&self, row: usize) -> &Row {
        &self.rows[row]
    }

    pub fn focus(&self) -> Option<Part> {
        self.focus
    }

    pub fn enabled(&self, row: usize) -> bool {
        self.purse.infinite || self.purse.levels >= self.rows[row].levels.min(3)
    }

    /// `refreshList`.
    fn refresh(&mut self, select: Option<usize>) {
        let rows = &self.rows;
        self.shown.sort_by(|&a, &b| Sort::Name.compare(&rows[a], &rows[b]));
        self.shown.sort_by(|&a, &b| self.sort.compare(&rows[a], &rows[b]));
        self.selected = select.filter(|row| self.shown.contains(row) && self.enabled(*row));
        self.scroll = 0.0;
    }

    /// `processSearchTerm`: `@` looks in where a structure is from.
    pub fn filter(&mut self, text: &str) {
        let text = text.to_lowercase();
        let has = |row: &Row| match text.chars().next() {
            Some('@') => row.source.to_lowercase().contains(&text[1..]),
            _ => row.name.to_lowercase().contains(&text),
        };
        self.shown = (0..self.rows.len()).filter(|&row| has(&self.rows[row])).collect();
        self.refresh(self.selected);
    }

    /// Whether the search box hides some rows.
    pub fn filtered(&self) -> bool {
        self.shown.len() < self.rows.len()
    }

    // Where everything is.

    pub fn visible(&self, part: Part) -> bool {
        match part {
            Part::Next => self.can_next,
            Part::Teleport => self.can_teleport,
            _ => true,
        }
    }

    pub fn active(&self, part: Part) -> bool {
        match part {
            Part::Search | Part::Group => self.search_active,
            Part::Next | Part::Teleport => self.found_active,
            _ => true,
        }
    }

    fn usable(&self, part: Part) -> bool {
        self.visible(part) && self.active(part)
    }

    pub fn rect(&self, part: Part) -> Rect {
        let [width, height] = self.size;
        match part {
            Part::Search => [10, 40, 110, 20],
            Part::Group => [10, 65, 110, 20],
            Part::Next => [10, 90, 110, 20],
            Part::Sort => [10, if self.can_next { 125 } else { 100 }, 110, 20],
            Part::Teleport => [width - 120, 10, 110, 20],
            Part::Cancel => [10, height - 30, 110, 20],
            Part::Box => [width / 2 - 82, 10, 140, 20],
            Part::List => [0, TOP, self.list[0], self.list[1]],
        }
    }

    pub fn label(&self, known: &dyn Known, part: Part) -> String {
        match part {
            Part::Search | Part::Box | Part::List => say(known, "string.explorerscompass.search"),
            Part::Group => say(known, "string.explorerscompass.searchForGroup"),
            Part::Next => say(known, "string.explorerscompass.searchForNext"),
            Part::Sort => format!("{}: {}", say(known, "string.explorerscompass.sortBy"), say(known, self.sort.key())),
            Part::Teleport => say(known, "string.explorerscompass.teleport"),
            Part::Cancel => say(known, "gui.cancel"),
        }
    }

    /// The part under the pointer that takes a click. What is greyed out lets it through.
    fn under(&self, at: [f64; 2]) -> Option<Part> {
        PARTS.into_iter().find(|&part| self.usable(part) && holds(self.rect(part), at))
    }

    /// What can be used now, with its place in the order of Tab.
    pub fn usable_parts(&self) -> impl Iterator<Item = (usize, Part)> + '_ {
        PARTS.into_iter().enumerate().filter(|&(_, part)| self.usable(part))
    }

    pub fn count(&self) -> usize {
        self.shown.len()
    }

    /// The row at a place in the list as it shows now.
    pub fn row_at(&self, place: usize) -> &Row {
        &self.rows[self.shown[place]]
    }

    pub fn selected_place(&self) -> Option<usize> {
        self.shown.iter().position(|&row| Some(row) == self.selected)
    }

    /// The place of the row under the pointer.
    pub fn hovered(&self, at: [f64; 2]) -> Option<usize> {
        let at = at.map(f64::trunc);
        let inside = holds(self.rect(Part::List), at);
        (0..self.shown.len()).find(|&place| inside && holds([self.row_left(), self.row_top(place), ROW[0], ROW[1]], at))
    }

    fn bottom(&self) -> i32 {
        TOP + self.list[1]
    }

    pub fn row_left(&self) -> i32 {
        self.list[0] / 2 - ROW[0] / 2
    }

    fn content(&self) -> i32 {
        self.shown.len() as i32 * ROW[1] + 4
    }

    pub fn max_scroll(&self) -> i32 {
        (self.content() - self.list[1]).max(0)
    }

    fn scroll_to(&mut self, scroll: f64) {
        self.scroll = scroll.clamp(0.0, f64::from(self.max_scroll()));
    }

    fn row_top(&self, place: usize) -> i32 {
        TOP + 2 - self.scroll as i32 + place as i32 * ROW[1]
    }

    /// The rows in sight: which one, its top, and whether it is the selected one.
    pub fn rows_in_sight(&self) -> impl Iterator<Item = (usize, i32, bool)> + '_ {
        let rows = self.shown.iter().enumerate();
        rows.map(|(place, &row)| (row, self.row_top(place), self.selected == Some(row)))
            .filter(|&(_, top, _)| top + ROW[1] >= TOP && top <= self.bottom())
    }

    fn bar_height(&self) -> i32 {
        let height = self.list[1];
        let bar = ((height * height) as f32 / self.content() as f32) as i32;
        bar.min(height - 8).max(32)
    }

    /// The scroll bar's track and handle, when there is something to scroll.
    pub fn bar(&self) -> Option<[Rect; 2]> {
        let max = self.max_scroll();
        (max > 0).then(|| {
            let left = self.row_left() + ROW[0];
            let height = self.bar_height();
            let top = (self.scroll as i32 * (self.list[1] - height) / max + TOP).max(TOP);
            [[left, TOP, 6, self.list[1]], [left, top, 6, height]]
        })
    }

    // What the player does.

    /// `setSelected`: a row the player can't pay for can't be picked.
    fn select(&mut self, row: usize) {
        if !self.enabled(row) {
            return;
        }
        self.selected = Some(row);
        let Some(place) = self.shown.iter().position(|&shown| shown == row) else { return };
        let top = self.row_top(place);
        if self.keyboard || top + 2 < TOP || top + ROW[1] - 2 > self.bottom() {
            let above = top - TOP - 2;
            if above < 0 {
                self.scroll_to(self.scroll + f64::from(above));
            }
            let below = self.bottom() - self.row_top(place) - ROW[1] - 2;
            if below < 0 {
                self.scroll_to(self.scroll - f64::from(below));
            }
        }
    }

    fn press(&mut self, button: Part) -> Done {
        let (act, clicks) = match button {
            Part::Search => match self.selected {
                Some(row) => (Act::Search(self.rows[row].id.clone()), 2),
                None => (Act::Nothing, 1),
            },
            Part::Group => match self.selected {
                Some(row) => (Act::Group(self.rows[row].group.clone()), 2),
                None => (Act::Nothing, 1),
            },
            Part::Next => (Act::Next, 2),
            Part::Teleport => (Act::Teleport, 1),
            Part::Cancel => (Act::Close, 1),
            Part::Sort => {
                self.sort = self.sort.next();
                self.refresh(self.selected);
                (Act::Nothing, 1)
            }
            Part::Box | Part::List => (Act::Nothing, 0),
        };
        Done { act, clicks, taken: true }
    }

    fn take_focus(&mut self, part: Part, button: i32) {
        if self.focus == Some(Part::List) && part != Part::List {
            self.row_focused = false;
        }
        self.focus = Some(part);
        self.dragging |= button == 0;
    }

    /// A mouse button went down. `now` is in milliseconds.
    pub fn click(&mut self, at: [f64; 2], button: i32, now: u64) -> Done {
        self.keyboard = false;
        let double = self.last_click.is_some_and(|(last, then)| last == button && now.saturating_sub(then) < DOUBLE_CLICK);
        let Some(part) = self.under(at) else { return LEFT_ALONE };
        self.last_click = Some((button, now));
        if part != Part::List {
            if button != 0 {
                return TAKEN;
            }
            self.take_focus(part, button);
            return if part == Part::Box { Done { act: Act::Box, ..TAKEN } } else { self.press(part) };
        }
        let left = self.row_left();
        let on_bar = at[0] >= f64::from(left + ROW[0]) && at[0] <= f64::from(left + ROW[0] + 6);
        self.scrolling = button == 0 && self.max_scroll() > 0 && on_bar;
        let row = (0..self.shown.len()).find(|&place| holds([left, self.row_top(place), ROW[0], ROW[1]], [at[0].trunc(), at[1].trunc()]));
        let Some(row) = row.map(|place| self.shown[place]) else {
            if self.scrolling {
                self.take_focus(Part::List, button);
            }
            return TAKEN;
        };
        let mut done = TAKEN;
        if self.enabled(row) {
            self.select(row);
            if double {
                done = Done { act: Act::Search(self.rows[row].id.clone()), clicks: 1, taken: true };
            }
        }
        self.take_focus(Part::List, button);
        self.row_focused = true;
        self.select(row);
        done
    }

    pub fn release(&mut self, button: i32) {
        if button == 0 {
            self.dragging = false;
            self.scrolling = false;
        }
    }

    /// Whether the search box gets the drag.
    pub fn drag(&mut self, at: [f64; 2], down: f64, button: i32) -> bool {
        if button != 0 || !self.dragging {
            return false;
        }
        if self.focus == Some(Part::List) && self.scrolling {
            if at[1] < f64::from(TOP) {
                self.scroll_to(0.0);
            } else if at[1] > f64::from(self.bottom()) {
                self.scroll_to(f64::from(self.max_scroll()));
            } else {
                let max = f64::from(self.max_scroll().max(1));
                let step = (max / f64::from(self.list[1] - self.bar_height())).max(1.0);
                self.scroll_to(self.scroll + down * step);
            }
        }
        self.focus == Some(Part::Box)
    }

    /// The wheel works wherever the pointer is.
    pub fn wheel(&mut self, by: f64) {
        self.scroll_to(self.scroll - by * f64::from(ROW[1]) / 2.0);
    }

    /// Enter or Space on a button.
    pub fn enter(&mut self) -> Done {
        match self.focus {
            Some(part) if BUTTONS.contains(&part) && self.usable(part) => self.press(part),
            _ => LEFT_ALONE,
        }
    }

    /// Where the focus goes when it reaches `part`: for the list also to which row.
    fn reach(&self, part: Part, down: bool) -> Option<(Part, Option<usize>)> {
        if part != Part::List {
            return (self.usable(part) && self.focus != Some(part)).then_some((part, None));
        }
        if self.focus == Some(Part::List) && self.row_focused {
            return None;
        }
        let row = self.selected.or(if down { self.shown.first() } else { self.shown.last() }.copied())?;
        Some((part, Some(row)))
    }

    fn go(&mut self, (part, row): (Part, Option<usize>)) {
        self.focus = Some(part);
        self.row_focused = row.is_some();
        if let Some(row) = row {
            self.select(row);
        }
    }

    fn tab_from(&self, forward: bool) -> Option<(Part, Option<usize>)> {
        // A list without a focused row first gives that.
        if let Some(there) = self.focus.and_then(|part| self.reach(part, forward)) {
            return Some(there);
        }
        let at = self.focus.and_then(|focus| PARTS.iter().position(|&part| part == focus));
        if forward {
            PARTS[at.map_or(0, |at| at + 1)..].iter().find_map(|&part| self.reach(part, true))
        } else {
            PARTS[..at.unwrap_or(PARTS.len())].iter().rev().find_map(|&part| self.reach(part, false))
        }
    }

    /// The Tab key, with Shift backwards.
    pub fn tab(&mut self, forward: bool) {
        self.keyboard = true;
        let mut to = self.tab_from(forward);
        if to.is_none() {
            if self.focus != Some(Part::List) || self.row_focused {
                self.focus = None;
                self.row_focused = false;
            }
            to = self.tab_from(forward);
        }
        if let Some(to) = to {
            self.go(to);
        }
    }

    /// An arrow key that the search box didn't use.
    pub fn arrow(&mut self, way: Way) {
        self.keyboard = true;
        let down = way != Way::Up;
        if self.focus == Some(Part::List) {
            if self.row_focused {
                if let Some(row) = self.next_row(way) {
                    self.go((Part::List, Some(row)));
                    return;
                }
                // Out of the list: nothing is picked any more.
                self.row_focused = false;
                self.selected = None;
            } else if let Some(to) = self.reach(Part::List, down) {
                self.go(to);
                return;
            }
        }
        let from = match self.focus {
            Some(part) => border(self.rect(part), way),
            None => {
                let whole = [0, 0, self.size[0], self.size[1]];
                border(whole, match way {
                    Way::Up => Way::Down,
                    Way::Down => Way::Up,
                    Way::Left => Way::Right,
                    Way::Right => Way::Left,
                })
            }
        };
        let others = || PARTS.into_iter().filter(|&part| self.focus != Some(part)).map(|part| (part, self.rect(part)));
        let across = !way.sideways();
        // First what is straight ahead, the nearest first, then anything on that side.
        let mut ahead: Vec<_> = others()
            .filter(|&(_, rect)| {
                let overlaps = low(rect, across).max(low(from, across)) <= high(rect, across).min(high(from, across));
                let (side, start) = (near(rect, way), near(from, way));
                overlaps && (way.after(side, start) || side == start && way.after(far(rect, way), far(from, way)))
            })
            .collect();
        let sign = if way.positive() { 1 } else { -1 };
        ahead.sort_by_key(|&(_, rect)| (near(rect, way) * sign, low(rect, across)));
        let start = far(from, way);
        let mut around: Vec<_> = others().filter(|&(_, rect)| way.after(near(rect, way), start)).collect();
        around.sort_by_key(|&(_, rect)| {
            let [a, b] = [near(rect, way) - start, middle(rect, across) - middle(from, across)].map(i64::from);
            a * a + b * b
        });
        let to = ahead.into_iter().chain(around).find_map(|(part, _)| self.reach(part, down));
        if let Some(to) = to {
            self.go(to);
        }
    }

    fn next_row(&self, way: Way) -> Option<usize> {
        let step = match way {
            Way::Up => -1,
            Way::Down => 1,
            _ => return None,
        };
        let place = match self.selected {
            Some(row) => self.shown.iter().position(|&shown| shown == row).map_or(-1, |at| at as i64) + step,
            None if step > 0 => 0,
            None => self.shown.len() as i64 - 1,
        };
        usize::try_from(place).ok().and_then(|place| self.shown.get(place)).copied()
    }

    /// What the pointer is over: a part, and whether it can be used.
    pub fn over(&self, part: Part, mouse: [f64; 2]) -> bool {
        self.visible(part) && holds(self.rect(part), mouse)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, levels: i32) -> Row {
        let [id, group] = [id.to_owned(), format!("{}:g{id}", if id == "b0" { "zoo" } else { "ant" })];
        Row { name: java::capitalize(&id), id: format!("minecraft:{id}"), source: "Minecraft".into(), group, levels, ..Row::default() }
    }

    const SIZE: [i32; 2] = [427, 240];
    const RICH: Purse = Purse { levels: 0, infinite: true };

    /// Ten structures, `b0` to `b9`, given in the wrong order. `b3` costs 2 levels.
    fn screen(purse: Purse) -> Screen {
        let rows = (0..10).rev().map(|i| row(&format!("b{i}"), if i == 3 { 2 } else { 0 }));
        Screen::new(SIZE, rows.collect(), None, purse, true, true)
    }

    fn names(screen: &Screen) -> Vec<&str> {
        screen.shown.iter().map(|&row| screen.rows[row].name.as_str()).collect()
    }

    fn picked(screen: &Screen) -> Option<&str> {
        screen.selected.map(|row| screen.rows[row].name.as_str())
    }

    fn center(screen: &Screen, part: Part) -> [f64; 2] {
        let [x, y, w, h] = screen.rect(part);
        [f64::from(x + w / 2), f64::from(y + h / 2)]
    }

    /// The middle of the row in place `place`.
    fn on_row(screen: &Screen, place: usize) -> [f64; 2] {
        [f64::from(screen.row_left() + 100), f64::from(screen.row_top(place) + 25)]
    }

    #[test]
    fn a_click_picks_and_a_double_click_searches() {
        let mut screen = screen(RICH);
        assert_eq!(names(&screen)[..3], ["B0", "B1", "B2"]);
        assert!(!screen.active(Part::Search));
        let at = on_row(&screen, 1);
        assert_eq!(screen.click(at, 0, 1000).act, Act::Nothing);
        screen.tick();
        assert!(screen.active(Part::Search) && !screen.active(Part::Next));
        assert_eq!(picked(&screen), Some("B1"));
        assert_eq!(screen.click(at, 0, 1300).act, Act::Nothing, "too slow");
        assert_eq!(screen.click(at, 0, 1500), Done { act: Act::Search("minecraft:b1".into()), clicks: 1, taken: true });
        let search = center(&screen, Part::Search);
        assert_eq!(screen.click(search, 1, 9000), TAKEN, "only the left button presses");
        assert_eq!(screen.click(search, 0, 9900), Done { act: Act::Search("minecraft:b1".into()), clicks: 2, taken: true });
    }

    #[test]
    fn a_row_without_the_levels_for_it_stays_grey() {
        let mut screen = screen(Purse { levels: 1, infinite: false });
        screen.wheel(-2.0);
        let at = on_row(&screen, 3);
        screen.click(at, 0, 0);
        assert_eq!(screen.click(at, 0, 10).act, Act::Nothing);
        assert_eq!(picked(&screen), None);
        screen.purse.levels = 2;
        screen.click(at, 0, 5000);
        assert_eq!(picked(&screen), Some("B3"));
    }

    #[test]
    fn a_greyed_out_button_lets_the_click_through() {
        let mut screen = screen(RICH);
        let next = center(&screen, Part::Next);
        // The list reaches to the left edge of the screen, but no row is there.
        assert_eq!(screen.click(next, 0, 0), TAKEN);
        assert_eq!(screen.focus(), None);
        let above = center(&screen, Part::Teleport);
        assert_eq!(screen.click(above, 0, 0), LEFT_ALONE);
    }

    #[test]
    fn the_found_structure_is_picked_and_can_be_searched_further() {
        let rows = || vec![row("a", 0), row("b", 0)];
        let mut screen = Screen::new(SIZE, Vec::new(), Some("minecraft:b".into()), RICH, false, false);
        assert_eq!(screen.rect(Part::Sort)[1], 100);
        screen.tick();
        assert!(!screen.active(Part::Next));
        screen.news(rows(), RICH, true, true);
        assert_eq!(screen.rect(Part::Sort)[1], 125);
        screen.tick();
        assert!(screen.active(Part::Next) && screen.active(Part::Teleport));
        let teleport = center(&screen, Part::Teleport);
        assert_eq!(screen.click(teleport, 0, 0), Done { act: Act::Teleport, clicks: 1, taken: true });
    }

    /// `setupWidgets` puts everything back but the list.
    #[test]
    fn the_list_stays_when_the_window_changes() {
        let mut screen = Screen::new([0, 0], Vec::new(), None, RICH, true, true);
        screen.resize(SIZE);
        let rows: Vec<Row> = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"].map(|id| row(id, 0)).into();
        screen.news(rows, RICH, true, true);
        let at = on_row(&screen, 1);
        screen.click(at, 0, 0);
        screen.tick();
        screen.scroll_to(9999.0);
        let far = screen.scroll;
        assert!(far > 0.0);
        // Bigger: everything fits, so there is nothing left to scroll.
        screen.resize([900, 900]);
        assert_eq!((screen.rect(Part::List), screen.scroll, screen.bar()), ([0, 40, 1010, 850], 0.0, None));
        assert_eq!((screen.rows_in_sight().count(), picked(&screen)), (10, Some("B")));
        assert!(!screen.active(Part::Search), "until the next tick");
        screen.tick();
        let search = center(&screen, Part::Search);
        assert_eq!(screen.click(search, 0, 9000).act, Act::Search("minecraft:b".into()));
        // Smaller again: the list can be used in its new place.
        screen.resize(SIZE);
        assert!(screen.bar().is_some());
        let at = on_row(&screen, 2);
        screen.click(at, 0, 20000);
        assert_eq!(picked(&screen), Some("C"));
        // The keyboard gets to it too.
        screen.resize([900, 500]);
        assert!((0..9).any(|_| {
            screen.tab(true);
            screen.focus() == Some(Part::List)
        }));
    }

    #[test]
    fn a_group_can_be_searched() {
        let mut screen = screen(RICH);
        let at = on_row(&screen, 2);
        screen.click(at, 0, 0);
        screen.tick();
        let group = center(&screen, Part::Group);
        assert_eq!(screen.click(group, 0, 900), Done { act: Act::Group("ant:gb2".into()), clicks: 2, taken: true });
    }

    #[test]
    fn searching_and_sorting() {
        let mut screen = screen(RICH);
        let at = on_row(&screen, 1);
        screen.click(at, 0, 0);
        screen.filter("B1");
        assert_eq!((names(&screen), picked(&screen)), (vec!["B1"], Some("B1")));
        screen.filter("b2");
        assert_eq!((names(&screen), picked(&screen)), (vec!["B2"], None));
        screen.filter("@mine");
        assert_eq!(names(&screen).len(), 10);
        screen.filter("@other");
        assert!(names(&screen).is_empty());
        screen.filter("");
        for _ in 0..3 {
            screen.press(Part::Sort);
        }
        assert_eq!(screen.sort, Sort::Levels);
        assert_eq!(names(&screen).last(), Some(&"B3"));
        screen.press(Part::Sort);
        assert_eq!(screen.sort, Sort::Group);
        assert_eq!(names(&screen)[..2], ["B0", "B1"], "what comes after the colon counts first");
        screen.press(Part::Sort);
        assert_eq!(screen.sort, Sort::Name);
    }

    #[test]
    fn scrolling() {
        let mut screen = screen(RICH);
        assert_eq!(screen.max_scroll(), 504 - 190);
        screen.wheel(-1.0);
        assert_eq!(screen.scroll, 25.0);
        screen.wheel(99.0);
        assert_eq!(screen.scroll, 0.0);
        let [_, handle] = screen.bar().unwrap();
        assert_eq!(handle, [268 - 135 + 270, 40, 6, 71]);
        let bar = [f64::from(handle[0] + 3), 60.0];
        screen.click(bar, 0, 0);
        assert_eq!(screen.focus(), Some(Part::List));
        screen.drag([bar[0], 70.0], 10.0, 0);
        assert!((screen.scroll - 10.0 * 314.0 / 119.0).abs() < 1e-9);
        screen.drag([bar[0], 999.0], 1.0, 0);
        assert_eq!(screen.scroll, 314.0);
        screen.release(0);
        screen.drag([bar[0], 0.0], 1.0, 0);
        assert_eq!(screen.scroll, 314.0);
        // A row that is half out of sight comes in sight when it is picked.
        let at = [f64::from(screen.row_left() + 5), 41.0];
        screen.click(at, 0, 500);
        assert_eq!(picked(&screen), Some("B6"));
        assert_eq!(screen.scroll, 300.0);
        assert!(screen.rows_in_sight().all(|(_, top, _)| top + 50 >= 40 && top <= 230));
    }

    #[test]
    fn tab_goes_round() {
        let mut screen = screen(RICH);
        let mut seen = Vec::new();
        for _ in 0..5 {
            screen.tab(true);
            seen.push(screen.focus().unwrap());
        }
        // Without something picked, Search, Group, Next and Teleport can't be used.
        assert_eq!(seen, [Part::Sort, Part::Cancel, Part::Box, Part::List, Part::Sort]);
        assert_eq!(picked(&screen), Some("B0"), "the list picked its first row");
        screen.tab(false);
        assert_eq!(screen.focus(), Some(Part::List));
        screen.tick();
        screen.tab(true);
        assert_eq!(screen.focus(), Some(Part::Search));
        assert_eq!(screen.enter().act, Act::Search("minecraft:b0".into()));
    }

    #[test]
    fn arrows_go_through_the_rows_and_out() {
        let mut screen = screen(RICH);
        for _ in 0..4 {
            screen.tab(true);
        }
        for _ in 0..5 {
            screen.arrow(Way::Down);
        }
        assert_eq!(picked(&screen), Some("B5"));
        assert_eq!(screen.scroll, 114.0);
        for _ in 0..5 {
            screen.arrow(Way::Up);
        }
        assert_eq!((picked(&screen), screen.scroll), (Some("B0"), 0.0));
        screen.arrow(Way::Up);
        assert_eq!((picked(&screen), screen.focus()), (None, Some(Part::Box)));
        screen.arrow(Way::Down);
        assert_eq!((picked(&screen), screen.focus()), (Some("B0"), Some(Part::List)));
    }
}
