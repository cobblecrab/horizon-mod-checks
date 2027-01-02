//! The list of pages at the left, `GuideNavBar`. It slides open under the mouse, or always stands there when the window is
//! wide enough.
use super::brush::Brush;
use super::paint;
use super::scroll::java_round;
use crate::color::{Color, Name};
use crate::guides::{Entry, Icon};
use crate::layout::rect::{Rect, Sides};
use crate::layout::tree::{Block, BlockId, Document, Kind, Owner, PieceId};
use crate::layout::{Context, Metrics};
use crate::style::PLAIN;
use mod_api::ItemStack;
use std::sync::Arc;

pub const OPEN: i32 = 150;
pub const CLOSED: i32 = 15;
const INDENT: i32 = 10;
const ROOM: i32 = 8;
const DEPTH: i32 = 2;
/// How far it slides in a second.
const SPEED: f64 = (OPEN - CLOSED) as f64 / 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Closed,
    Opening,
    Open,
    Closing,
}

#[derive(Debug)]
struct Row {
    page: Arc<str>,
    text: BlockId,
    span: PieceId,
    /// None: there is no room for one. An item that can't be made leaves its room empty.
    icon: Option<Option<ItemStack>>,
    parent: Option<usize>,
    depth: i32,
    below: i32,
    group: bool,
    expanded: bool,
    top: i32,
    bottom: i32,
}

/// What a click on the list asks for.
#[derive(Debug, PartialEq)]
pub enum Click {
    /// Nothing, not even a sound.
    Nothing,
    Folded,
    Page(Arc<str>),
}

#[derive(Debug)]
pub struct Nav {
    rows: Vec<Row>,
    text: Document,
    laid: bool,
    /// The page that was last made visible in the list.
    revealed: Option<Arc<str>>,
    scroll: i32,
    state: State,
    pub pinned: bool,
    pub place: Rect,
    /// Where it slides to, and when it last moved.
    target: Option<i32>,
    moved: Option<f64>,
}

impl Nav {
    /// `recreateRows`.
    pub fn new(roots: &[Entry], icon: &dyn Fn(&Icon) -> Option<ItemStack>) -> Nav {
        let mut nav = Nav {
            rows: Vec::new(),
            text: Document::default(),
            laid: false,
            revealed: None,
            scroll: 0,
            state: State::Closed,
            pinned: false,
            place: Rect::new(0, 0, CLOSED, 0),
            target: None,
            moved: None,
        };
        for entry in roots {
            nav.add(entry, None, icon);
        }
        nav
    }

    /// The same, when the pages changed while the list is there. What was opened in it closes, as in the original.
    pub fn renew(&mut self, roots: &[Entry], icon: &dyn Fn(&Icon) -> Option<ItemStack>) {
        let new = Nav::new(roots, icon);
        (self.rows, self.text, self.laid, self.revealed) = (new.rows, new.text, false, None);
    }

    fn add(
        &mut self,
        entry: &Entry,
        parent: Option<usize>,
        icon: &dyn Fn(&Icon) -> Option<ItemStack>,
    ) {
        let (depth, inherited) = parent.map_or((0, DEPTH - 1), |parent| {
            let parent = &self.rows[parent];
            (parent.depth + 1, parent.below.wrapping_sub(1))
        });
        let below = entry.max_depth.unwrap_or(inherited);
        let mut block = Block::text();
        if let Kind::Text(flow) = &mut block.kind {
            flow.padding = Sides {
                left: 5,
                ..Sides::default()
            };
        }
        let text = self.text.block(block);
        let span = self.text.span(Owner::Block(text), PLAIN);
        self.text.text(Owner::Piece(span), entry.title.clone());
        self.text[span].hover.color = Some(Color::Named(Name::Link));
        let index = self.rows.len();
        self.rows.push(Row {
            page: entry.page.clone(),
            text,
            span,
            icon: entry.icon.as_ref().map(icon),
            parent,
            depth,
            below,
            group: below > 0 && !entry.children.is_empty(),
            expanded: false,
            top: 0,
            bottom: 0,
        });
        if below > 0 {
            for child in &entry.children {
                self.add(child, Some(index), icon);
            }
        }
    }

    pub fn active(&self) -> bool {
        !self.rows.is_empty()
    }

    fn usable(&self) -> bool {
        matches!(self.state, State::Opening | State::Open)
    }

    fn visible(&self, row: usize) -> bool {
        let mut at = self.rows[row].parent;
        while let Some(parent) = at {
            if !self.rows[parent].expanded {
                return false;
            }
            at = self.rows[parent].parent;
        }
        true
    }

    fn shown(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        (0..self.rows.len()).filter(|row| self.visible(*row))
    }

    fn bounds(&self, row: usize) -> Rect {
        let row = &self.rows[row];
        let x = row.depth * INDENT;
        Rect::new(x, row.top, (self.place.w - x).max(0), row.bottom - row.top)
    }

    /// The letters have other sizes now.
    pub fn forget(&mut self) {
        self.laid = false;
    }

    fn lay_out(&mut self, metrics: &dyn Metrics) {
        let mut context = Context::new(metrics);
        let mut y = 0;
        for index in 0..self.rows.len() {
            if !self.visible(index) {
                continue;
            }
            let row = &mut self.rows[index];
            let mut indent = row.depth * INDENT + ROOM;
            if row.icon.is_some() {
                indent += 8;
            }
            let bounds = self
                .text
                .lay_out(&mut context, row.text, [indent, y], OPEN - indent);
            (row.top, row.bottom) = (bounds.y, bounds.bottom());
            y = bounds.bottom();
        }
        self.laid = true;
    }

    pub fn pin(&mut self, pinned: bool) {
        self.pinned = pinned;
        if pinned {
            self.state = State::Open;
            self.place.w = OPEN;
            self.target = Some(OPEN);
        }
    }

    fn scroll_to(&mut self, at: i32) {
        let (first, last) = (self.shown().next(), self.shown().next_back());
        let content = match (first, last) {
            (Some(first), Some(last)) => self.rows[last].bottom - self.rows[first].top,
            _ => 0,
        };
        self.scroll = at.max(0).min((content - self.place.h).max(0));
    }

    fn find(&self, page: Option<&str>) -> Option<usize> {
        let page = page?;
        self.rows.iter().position(|row| &*row.page == page)
    }

    fn reveal(&mut self, page: Option<&str>, metrics: &dyn Metrics) {
        let Some(found) = self.find(page) else { return };
        let mut at = self.rows[found].parent;
        while let Some(parent) = at {
            self.rows[parent].expanded = true;
            at = self.rows[parent].parent;
        }
        self.lay_out(metrics);
        let row = &self.rows[found];
        if row.top < self.scroll || row.bottom > self.scroll + self.place.h {
            self.scroll_to(row.top - self.place.h / 2);
        }
    }

    /// `Transition.update`.
    fn slide(&mut self, now: f64) {
        let Some(target) = self.target else { return };
        let Some(before) = self.moved else {
            self.moved = Some(now);
            return;
        };
        let elapsed = now - before;
        if elapsed < 0.005 {
            return;
        }
        self.moved = Some(now);
        let (target, at) = (f64::from(target), f64::from(self.place.w));
        let way = SPEED * elapsed;
        let at = if target > at {
            (at + way).min(target)
        } else {
            (at - way).max(target)
        };
        self.place.w = java_round(at);
    }

    /// Everything that changes when it is drawn. `now` is in seconds. `untouched` is whether no list was opened since the
    /// game started: then it moves now and then to be noticed.
    pub fn update(
        &mut self,
        metrics: &dyn Metrics,
        now: f64,
        mouse: [i32; 2],
        page: Option<&str>,
        untouched: &mut bool,
    ) {
        if !self.laid {
            self.lay_out(metrics);
        }
        if page != self.revealed.as_deref() {
            self.revealed = page.map(Arc::from);
            self.reveal(page, metrics);
        }
        if !self.active() {
            return;
        }
        self.slide(now);
        let place = self.place;
        let inside = mouse[0] >= place.x
            && mouse[1] >= place.y
            && mouse[0] < place.right()
            && mouse[1] <= place.bottom();
        match self.state {
            State::Closed if inside => {
                (self.state, self.target, *untouched) = (State::Opening, Some(OPEN), false);
            }
            State::Closed if *untouched => {
                let turn = ((now % 6.0) / 3.0 - 1.0).abs();
                self.place.w = if turn >= 0.9 {
                    let out = (1.0 - ((turn - 0.9) * 10.0 - 1.0).powi(2)).sqrt();
                    java_round(f64::from(CLOSED) + out * f64::from(OPEN - CLOSED) * 0.075)
                } else {
                    CLOSED
                };
            }
            State::Opening if !inside => {
                (self.state, self.target) = (State::Closing, Some(CLOSED));
            }
            State::Opening if place.w >= OPEN => self.state = State::Open,
            State::Open if !inside && !self.pinned => {
                (self.state, self.target) = (State::Closing, Some(CLOSED));
            }
            State::Closing if inside => {
                (self.state, self.target) = (State::Opening, Some(OPEN));
            }
            State::Closing if place.w <= CLOSED => {
                (self.state, self.place.w) = (State::Closed, CLOSED);
            }
            _ => {}
        }
        let at = self.inside(mouse.map(f64::from));
        for index in 0..self.rows.len() {
            if !self.visible(index) {
                continue;
            }
            let row = &self.rows[index];
            let on = at
                .is_some_and(|[x, y]| x >= 0 && x < self.place.w && y >= row.top && y < row.bottom);
            let span = on.then_some(row.span);
            if let Kind::Text(flow) = &mut self.text[row.text].kind {
                flow.hovered = span;
            }
        }
    }

    /// `getViewportPoint`: a place on the screen as a place in the list.
    fn inside(&self, [x, y]: [f64; 2]) -> Option<[i32; 2]> {
        let place = self.place;
        let inside = self.usable()
            && x >= f64::from(place.x)
            && x < f64::from(place.right())
            && y >= f64::from(place.y)
            && y < f64::from(place.bottom());
        inside.then(|| {
            [
                java_round(x - f64::from(place.x)),
                java_round(y + f64::from(self.scroll) - f64::from(place.y)),
            ]
        })
    }

    fn row_at(&self, mouse: [f64; 2]) -> Option<usize> {
        let [_, y] = self.inside(mouse)?;
        self.shown()
            .find(|row| y >= self.rows[*row].top && y < self.rows[*row].bottom)
    }

    /// `onClick`.
    pub fn click(&mut self, mouse: [f64; 2], metrics: &dyn Metrics) -> Click {
        let (Some([x, _]), Some(index)) = (self.inside(mouse), self.row_at(mouse)) else {
            return Click::Nothing;
        };
        let row = &mut self.rows[index];
        if row.group && x < row.depth * INDENT + ROOM + 4 {
            row.expanded = !row.expanded;
            self.lay_out(metrics);
            return Click::Folded;
        }
        let page = row.page.clone();
        if row.group && !row.expanded {
            row.expanded = true;
            self.lay_out(metrics);
        }
        Click::Page(page)
    }

    pub fn drag(&mut self, down: f64) {
        if self.usable() {
            self.scroll_to(java_round(f64::from(self.scroll) - down));
        }
    }

    /// False when it is closed: then the page scrolls.
    pub fn wheel(&mut self, by: f64) -> bool {
        if self.usable() {
            self.scroll_to(java_round(f64::from(self.scroll) - by * 20.0));
        }
        self.usable()
    }

    /// `extractWidgetRenderState`, after [`Nav::update`].
    pub fn paint(&self, brush: &mut Brush<'_>, around: &paint::Around<'_>, mouse: [i32; 2]) {
        if !self.active() {
            return;
        }
        let place = self.place;
        let (top, bottom) = (Name::NavbarBgTop.argb(), Name::NavbarBgBottom.argb());
        if self.state == State::Closed {
            brush.fill_corners(place, [top, bottom, bottom, top]);
            let (width, middle) = (place.w as f32, place.h as f32 / 2.0);
            let color = Name::NavbarExpandArrow.argb();
            let back = width - CLOSED as f32 + 4.0;
            let corners = [
                [width - 4.0, middle],
                [back, middle - 5.0],
                [back, middle + 5.0],
            ];
            brush.triangle(corners.map(|corner| (corner, color)));
            return;
        }
        if !self.pinned {
            brush.fill_corners(place, [top, top, bottom, bottom]);
        }
        brush.clip(place);
        brush.shift(place.x, place.y - self.scroll);
        let hovered = self.row_at(mouse.map(f64::from));
        if let Some(row) = hovered {
            brush.fill(self.bounds(row), Name::NavbarRowHover.argb());
        }
        let current = self.find(self.revealed.as_deref());
        if let Some(row) = current.filter(|row| self.visible(*row)) {
            brush.fill(self.bounds(row), Name::NavbarRowCurrent.argb());
        }
        let viewport = brush.viewport();
        for index in self.shown() {
            let row = &self.rows[index];
            if row.bottom <= viewport.y || row.top >= viewport.bottom() {
                continue;
            }
            paint::block(&self.text, row.text, brush, around);
            let bounds = self.bounds(index);
            if row.group {
                let color = if hovered == Some(index) {
                    Name::Link
                } else {
                    Name::BodyText
                };
                let (sprite, place) = if row.expanded {
                    let place = Rect::new(bounds.x + 3, bounds.y + 2, 7, 4);
                    ("guideme:nav_chevron_expanded", place)
                } else {
                    let place = Rect::new(bounds.x + 5, bounds.y, 4, 7);
                    ("guideme:nav_chevron_collapsed", place)
                };
                brush.sprite(sprite, place, color.argb());
            }
            if let Some(Some(icon)) = &row.icon {
                let text = self.text[row.text].bounds;
                brush.item(icon, [text.x - 9, text.y], 8.0);
            }
        }
        brush.back();
        brush.unclip();
    }
}

/// `GuideNavBarTest`.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::tests::Fixed;

    fn node(title: &str, icon: bool, max_depth: Option<i32>, children: Vec<Entry>) -> Entry {
        Entry {
            page: format!("testmod:{}", title.to_lowercase()).into(),
            title: title.to_owned(),
            children,
            position: 0,
            max_depth,
            icon: icon.then(|| Icon {
                item: "minecraft:stone".to_owned(),
                components: None,
            }),
        }
    }

    fn plain(title: &str, children: Vec<Entry>) -> Entry {
        node(title, false, None, children)
    }

    fn deep(title: &str, depth: i32, children: Vec<Entry>) -> Entry {
        node(title, false, Some(depth), children)
    }

    struct Fixture(Nav, Option<&'static str>, Vec<String>);

    impl Fixture {
        fn new(roots: &[Entry]) -> Fixture {
            Fixture::at(roots, None)
        }

        fn at(roots: &[Entry], page: Option<&'static str>) -> Fixture {
            let mut nav = Nav::new(roots, &|_| None);
            nav.place.h = 400;
            nav.pin(true);
            let mut fixture = Fixture(nav, page, Vec::new());
            fixture.look([-1, -1]);
            fixture
        }

        fn look(&mut self, mouse: [i32; 2]) {
            self.0.update(&Fixed(10.0), 1.0, mouse, self.1, &mut true);
        }

        fn titles(&self) -> Vec<String> {
            let nav = &self.0;
            nav.shown()
                .map(|row| nav.text.text_of(nav.rows[row].text))
                .collect()
        }

        fn row(&self, title: &str) -> usize {
            let nav = &self.0;
            let mut shown = nav.shown();
            shown
                .find(|row| nav.text.text_of(nav.rows[*row].text) == title)
                .unwrap()
        }

        fn text(&self, title: &str) -> [i32; 2] {
            let bounds = self.0.text[self.0.rows[self.row(title)].text].bounds;
            [bounds.x, bounds.y]
        }

        fn groups(&self) -> usize {
            self.0.shown().filter(|row| self.0.rows[*row].group).count()
        }

        fn press(&mut self, x: i32, y: i32) {
            let click = self.0.click([x, y + 1].map(f64::from), &Fixed(10.0));
            if let Click::Page(page) = click {
                self.2.push(page.to_string());
            }
            self.look([-1, -1]);
        }

        fn click(&mut self, title: &str) {
            let [x, y] = self.text(title);
            self.press(x, y);
        }

        fn fold(&mut self, title: &str) {
            let [_, y] = self.text(title);
            let row = &self.0.rows[self.row(title)];
            let x = row.depth * 10 + if row.expanded { 3 } else { 5 };
            self.press(x + 2, y);
        }
    }

    #[test]
    fn expands_nested_levels_and_goes_to_nested_pages() {
        let child = node("C", true, None, vec![node("G", true, None, vec![])]);
        let root = node(
            "R",
            true,
            Some(2),
            vec![child, node("S", true, None, vec![])],
        );
        let mut nav = Fixture::new(&[root, node("O", true, None, vec![])]);
        assert_eq!(nav.titles(), ["R", "O"]);
        nav.click("R");
        assert_eq!(nav.titles(), ["R", "C", "S", "O"]);
        nav.click("C");
        assert_eq!(nav.titles(), ["R", "C", "G", "S", "O"]);
        nav.click("G");
        assert_eq!(nav.2.last().unwrap(), "testmod:g");
    }

    #[test]
    fn the_name_opens_the_page_and_the_arrow_only_folds() {
        let mut nav = Fixture::new(&[plain("R", vec![plain("C", vec![])])]);
        nav.click("R");
        assert_eq!(
            (nav.titles(), nav.2.len()),
            (vec!["R".into(), "C".into()], 1)
        );
        nav.click("R");
        assert_eq!((nav.titles().len(), nav.2.len()), (2, 2));
        nav.fold("R");
        assert_eq!(nav.titles(), ["R"]);
        nav.fold("R");
        assert_eq!((nav.titles().len(), nav.2.len()), (2, 2));
    }

    #[test]
    fn what_was_open_inside_stays_open() {
        let root = deep("R", 2, vec![plain("C", vec![plain("G", vec![])])]);
        let mut nav = Fixture::new(&[root, plain("O", vec![])]);
        nav.fold("R");
        nav.fold("C");
        assert_eq!(nav.titles(), ["R", "C", "G", "O"]);
        nav.fold("C");
        assert_eq!(nav.titles(), ["R", "C", "O"]);
        assert_eq!(nav.text("O")[1], 20);
        nav.fold("C");
        nav.fold("R");
        assert_eq!(nav.titles(), ["R", "O"]);
        assert_eq!(nav.text("O")[1], 10);
        nav.fold("R");
        assert_eq!(nav.titles(), ["R", "C", "G", "O"]);
        assert_eq!(nav.text("O")[1], 30);
        assert!(nav.2.is_empty());
    }

    #[test]
    fn pages_too_deep_are_hidden() {
        let hidden = plain("P2", vec![plain("P3", vec![])]);
        let root = plain("P0", vec![plain("P1", vec![hidden]), plain("S", vec![])]);
        let mut nav = Fixture::at(&[root], Some("testmod:p2"));
        assert_eq!(nav.titles(), ["P0"]);
        assert_eq!(nav.0.find(nav.1), None);
        nav.fold("P0");
        assert_eq!(nav.titles(), ["P0", "P1", "S"]);
        assert_eq!(nav.text("P1")[0], 10 + 8 + 5);
        assert_eq!(nav.groups(), 1);
    }

    #[test]
    fn a_page_can_show_more_levels() {
        let inner = plain("P3", vec![plain("P4", vec![plain("P5", vec![])])]);
        let root = plain("P0", vec![deep("P1", 3, vec![plain("P2", vec![inner])])]);
        let mut nav = Fixture::new(&[root]);
        for name in ["P0", "P1", "P2", "P3"] {
            nav.fold(name);
        }
        assert_eq!(nav.titles(), ["P0", "P1", "P2", "P3", "P4"]);
        assert_eq!(nav.groups(), 4);
    }

    #[test]
    fn a_page_can_show_fewer_levels() {
        let root = deep("P0", 0, vec![plain("P1", vec![])]);
        let mut nav = Fixture::new(&[root, plain("O", vec![plain("C", vec![])])]);
        nav.fold("O");
        assert_eq!(nav.titles(), ["P0", "O", "C"]);
        assert_eq!(nav.groups(), 1);
    }

    #[test]
    fn an_own_depth_goes_before_the_parents() {
        let inner = plain("P2", vec![plain("P3", vec![])]);
        let mut nav = Fixture::new(&[deep("P0", 1, vec![deep("P1", 2, vec![inner])])]);
        for name in ["P0", "P1", "P2"] {
            nav.fold(name);
        }
        assert_eq!(nav.titles(), ["P0", "P1", "P2", "P3"]);
    }

    #[test]
    fn the_open_page_is_made_visible() {
        let root = deep("R", 2, vec![plain("C", vec![plain("G", vec![])])]);
        let mut nav = Fixture::at(&[root, plain("O", vec![])], Some("testmod:g"));
        assert_eq!(nav.titles(), ["R", "C", "G", "O"]);
        let row = nav.row("G");
        assert_eq!(nav.0.bounds(row), Rect::new(20, 20, OPEN - 20, 10));
        nav.fold("R");
        assert_eq!(nav.titles(), ["R", "O"]);
        let hidden = nav.0.find(nav.1).unwrap();
        assert!(!nav.0.visible(hidden));
    }

    #[test]
    fn everything_stands_in_line_at_every_depth() {
        for (depth, icon) in [(0, false), (0, true), (1, false), (1, true)] {
            let group = node("G", icon, None, vec![plain("C", vec![])]);
            let mut nodes = vec![node("L", icon, None, vec![]), group];
            for index in (0..depth).rev() {
                nodes = vec![deep(&format!("P{index}"), depth + 1, nodes)];
            }
            let mut nav = Fixture::new(&nodes);
            for index in 0..depth {
                nav.fold(&format!("P{index}"));
            }
            let text = depth * 10 + 8 + if icon { 8 } else { 0 } + 5;
            assert_eq!((nav.text("L")[0], nav.text("G")[0]), (text, text));
            let [x, y] = nav.text("L");
            nav.look([x, y + 1]);
            let row = nav.0.row_at([x, y + 1].map(f64::from)).unwrap();
            assert_eq!(
                nav.0.bounds(row),
                Rect::new(depth * 10, y, OPEN - depth * 10, 10)
            );
        }
    }

    #[test]
    fn no_pages_no_list() {
        let nav = Fixture::new(&[]);
        assert!(nav.titles().is_empty() && !nav.0.active());
    }

    #[test]
    fn it_slides_open_and_closed() {
        let mut nav = Nav::new(&[plain("R", vec![])], &|_| None);
        nav.place.h = 200;
        let mut untouched = true;
        let mut look = |nav: &mut Nav, now, x| {
            nav.update(&Fixed(10.0), now, [x, 50], None, &mut untouched);
            (nav.place.w, nav.state)
        };
        // It shows itself for a moment, around the end of each six seconds.
        assert_eq!(look(&mut nav, 1.0, 200), (15, State::Closed));
        assert!(look(&mut nav, 5.9, 200).0 > 15);
        assert_eq!(look(&mut nav, 7.0, 200), (15, State::Closed));
        assert_eq!(look(&mut nav, 7.1, 5), (15, State::Opening));
        // The clock starts at the first look.
        assert_eq!(look(&mut nav, 8.0, 5), (15, State::Opening));
        assert_eq!(look(&mut nav, 8.05, 5).0, 83);
        assert_eq!(look(&mut nav, 8.2, 5), (150, State::Open));
        assert_eq!(look(&mut nav, 8.3, 200).1, State::Closing);
        assert_eq!(look(&mut nav, 8.5, 200), (15, State::Closed));
        // Once opened, it doesn't move by itself any more.
        assert_eq!(look(&mut nav, 11.99, 200).0, 15);
    }
}
