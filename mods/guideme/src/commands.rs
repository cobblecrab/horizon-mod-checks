//! `/guideme`, `/guidemec` and what can be typed after them.
use crate::client::ui::Ui;
use crate::engine;
use crate::item::{self, GUIDE_ID};
use crate::layout::tree::Anchor;
use crate::network::{self, OpenGuide};
use crate::page::ids;
use crate::structures::{Structures, Wish};
use mod_api::{
    ClientHost, Command, CommandArgumentError, CommandArgumentKind, CommandArgumentType,
    CommandArgumentValue, CommandInvocation, CommandSender, CommandSuggestion, Component, Flow,
    ItemKey, Registrar, ServerHost, Text, ToClient,
};
use std::cell::{Cell, RefCell};
use std::sync::{Arc, OnceLock};

thread_local! {
    /// The guide in the command that is being typed or run, for the names of its pages. A command is always read from its
    /// start, so by the time its page is asked about this is the guide before it.
    static GUIDE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The guides of this game, for `offered`.
static HERE: OnceLock<Arc<Ui>> = OnceLock::new();

/// What the player's own game offers for an argument of `/guideme`. `guide` is the guide in front of a page.
pub fn offered(argument: &str, guide: Option<&str>, typed: &str) -> Option<Vec<String>> {
    let guides = HERE.get()?.guides();
    let names = match argument {
        "guide" => suggest(guides.all.keys().map(|id| &**id), typed),
        "page" => {
            let guide = guides.all.get(&*ids::read(guide?).ok()?);
            guide.map_or_else(Vec::new, |guide| {
                suggest(guide.pages.keys().map(|id| &**id), typed)
            })
        }
        _ => return None,
    };
    Some(names.into_iter().map(|name| name.text).collect())
}

pub fn register(registrar: &mut dyn Registrar, ui: &Arc<Ui>) {
    let _ = HERE.set(ui.clone());
    registrar.register_command_argument("guide_id", GuideId(ui.clone()));
    registrar.register_command_argument("page_anchor", PageAnchor(ui.clone()));
    registrar.register_command_argument("size", Size);
}

fn wrong(key: &str) -> CommandArgumentError {
    CommandArgumentError::new(Text::translate(key, Vec::new()))
}

/// `SharedSuggestionProvider.suggestResource`.
fn suggest<'a>(names: impl Iterator<Item = &'a str>, typed: &str) -> Vec<CommandSuggestion> {
    fn fits(typed: &str, name: &str) -> bool {
        let mut parts = std::iter::once(name).chain(
            name.match_indices(['.', '_', '/'])
                .map(|(at, sign)| &name[at + sign.len()..]),
        );
        parts.any(|part| part.starts_with(typed))
    }
    let low = typed.to_lowercase();
    names
        .filter(|name| match low.contains(':') {
            true => fits(&low, name),
            false => fits(&low, ids::namespace(name)) || fits(&low, ids::path(name)),
        })
        // What is already there in full isn't suggested.
        .filter(|name| *name != typed)
        .map(CommandSuggestion::new)
        .collect()
}

/// `GuideIdArgument`.
struct GuideId(Arc<Ui>);

impl CommandArgumentType for GuideId {
    fn kind(&self) -> CommandArgumentKind {
        CommandArgumentKind::Id
    }
    fn parse(&self, typed: &str) -> Result<String, CommandArgumentError> {
        let guide = ids::read(typed).map_err(|_| wrong("argument.id.invalid"))?;
        GUIDE.set(guide.clone());
        Ok(guide)
    }
    fn suggest(&self, _: Option<&CommandSender>, typed: &str) -> Vec<CommandSuggestion> {
        suggest(self.0.guides().all.keys().map(|id| &**id), typed)
    }
}

/// `PageAnchorArgument`.
struct PageAnchor(Arc<Ui>);

impl CommandArgumentType for PageAnchor {
    fn kind(&self) -> CommandArgumentKind {
        CommandArgumentKind::Greedy
    }
    /// The answer is `<page>` or `<page>#<place>`, without quotes.
    fn parse(&self, typed: &str) -> Result<String, CommandArgumentError> {
        read_page(typed).map_err(|wrong| {
            let with = wrong.with.into_iter().map(Text::literal).collect();
            CommandArgumentError::new(Text::translate(wrong.key, with))
        })
    }
    fn suggest(&self, _: Option<&CommandSender>, typed: &str) -> Vec<CommandSuggestion> {
        let guides = self.0.guides();
        let guide = GUIDE.with_borrow(|guide| guides.all.get(&**guide));
        guide.map_or_else(Vec::new, |guide| {
            suggest(guide.pages.keys().map(|id| &**id), typed)
        })
    }
}

/// The length of one side of a building.
struct Size;

impl CommandArgumentType for Size {
    fn kind(&self) -> CommandArgumentKind {
        CommandArgumentKind::Integer {
            min: Some(1),
            max: None,
        }
    }
    fn parse(&self, typed: &str) -> Result<String, CommandArgumentError> {
        Ok(typed.to_owned())
    }
    fn suggest(&self, _: Option<&CommandSender>, _: &str) -> Vec<CommandSuggestion> {
        Vec::new()
    }
}

/// What is wrong with a page that somebody typed.
#[derive(Debug, PartialEq)]
struct Wrong {
    key: &'static str,
    with: Option<String>,
    /// How far into the page the game's red text begins.
    at: usize,
}

impl Wrong {
    fn new(key: &'static str, at: usize) -> Self {
        let with = None;
        Self { key, with, at }
    }
}

fn read_page(typed: &str) -> Result<String, Wrong> {
    const INVALID: &str = "argument.resource_or_id.invalid";
    let in_name = |c: char| c.is_ascii_digit() || c.is_ascii_lowercase() || "_:/.-".contains(c);
    let end = typed.find(|c| !in_name(c)).unwrap_or(typed.len());
    let page = ids::read(&typed[..end]).map_err(|_| Wrong::new("argument.id.invalid", 0))?;
    let ends = |rest: &str| match rest {
        "" => Ok(()),
        rest if rest.starts_with(' ') => {
            // The game looks behind the space when there is anything.
            let at = typed.len() - rest.len() + usize::from(rest.len() > 1);
            Err(Wrong::new("command.unknown.argument", at))
        }
        _ => Err(Wrong::new(INVALID, 0)),
    };
    let rest = &typed[end..];
    let Some(place) = rest.strip_prefix('#') else {
        return ends(rest).map(|()| page);
    };
    let (place, rest) = read_string(place).map_err(|wrong| Wrong {
        at: end + 1 + wrong.at,
        ..wrong
    })?;
    ends(rest).map(|()| format!("{page}#{place}"))
}

/// `StringReader.readString`: a word, or anything between quotes.
fn read_string(text: &str) -> Result<(String, &str), Wrong> {
    let Some(quote) = text.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
        let end = text
            .find(|c: char| !c.is_ascii_alphanumeric() && !"_-.+".contains(c))
            .unwrap_or(text.len());
        return Ok((text[..end].to_owned(), &text[end..]));
    };
    let mut read = String::new();
    let mut signs = text[1..].char_indices();
    while let Some((at, sign)) = signs.next() {
        if sign == quote {
            return Ok((read, &text[1 + at + 1..]));
        }
        if sign != '\\' {
            read.push(sign);
            continue;
        }
        match signs.next() {
            Some((_, sign)) if sign == quote || sign == '\\' => read.push(sign),
            Some((at, sign)) => {
                return Err(Wrong {
                    key: "parsing.quote.escape",
                    with: Some(sign.to_string()),
                    at: 1 + at,
                });
            }
            None => break,
        }
    }
    Err(Wrong::new("parsing.quote.expected.end", text.len()))
}

/// For the mixin: where the red text begins below a command with a wrong page. The game only knows that the page is wrong,
/// and points to its beginning.
pub fn pointed(line: &str, page: usize) -> Option<usize> {
    let (before, typed) = line.split_at_checked(page)?;
    let words: Vec<&str> = before.strip_suffix(' ')?.split_whitespace().collect();
    let guide = match words[..] {
        // Who it is for can have spaces in it, such as `@a[name="a b"]`.
        [.., "guidemec" | "/guidemec", guide, "open"] => guide,
        [.., guide]
            if words[..words.len().saturating_sub(2)]
                .windows(2)
                .any(is_open) =>
        {
            guide
        }
        _ => return None,
    };
    ids::read(guide).ok()?;
    Some(page + read_page(typed).err()?.at)
}

fn is_open(words: &[&str]) -> bool {
    matches!(words, ["guideme" | "/guideme", "open"])
}

/// For the mixin: where the red text begins below a command that makes an item with a guide that can't be.
pub fn guide_in(line: &str) -> Option<usize> {
    let name = GUIDE_ID.id();
    let after = line.find(name)? + name.len();
    let value = line[after..].trim_start().strip_prefix('=')?.trim_start();
    Some(line.len() - value.len())
}

thread_local! {
    static COUNTED: Cell<Option<i32>> = const { Cell::new(None) };
    static ABOUT_PLAYERS: Cell<bool> = const { Cell::new(false) };
}

/// For the mixin: the number that `execute store result` gets from the command that just ran. The game says 1 for every
/// command of a mod.
pub fn counted() -> Option<i32> {
    COUNTED.take()
}

/// Whether a command does something to the players it names, or to the one who runs it. The game has to run such a command
/// in the region of each of them, and only knows that of its own commands.
fn is_about_players(words: &[&str]) -> bool {
    let words = words.strip_prefix(&["execute"]).unwrap_or(words);
    matches!(words, ["guideme", "open" | "give", ..] | ["guidemec", ..])
}

/// For the mixins: notes whether the command that this thread runs now is one of those.
pub fn runs(words: &[&str]) {
    ABOUT_PLAYERS.set(is_about_players(words));
}

pub fn about_players() -> bool {
    ABOUT_PLAYERS.get()
}

fn text<'a>(command: &'a CommandInvocation, name: &str) -> Option<&'a str> {
    match command.argument(name)? {
        CommandArgumentValue::Custom { value, .. } => Some(value),
        _ => None,
    }
}

fn anchor(command: &CommandInvocation) -> Option<Anchor> {
    let typed = text(command, "page")?;
    let (page, place) = typed
        .split_once('#')
        .map_or((typed, None), |(page, place)| {
            (page, Some(place.to_owned()))
        });
    Some(Anchor {
        page: page.into(),
        place,
    })
}

/// `GuideCommand`, and `StructureCommands` where a player's own game runs the world.
pub fn on_the_server(own: bool) -> Vec<Command> {
    const GAME_MASTERS: u8 = 2;
    let all = [
        "guideme open <targets:players> <guide:guideme:guide_id> [page:guideme:page_anchor]",
        "guideme give <targets:players> <guide:guideme:guide_id>",
        "guideme placeallstructures <origin:block_pos> [guide:guideme:guide_id]",
        "guideme importstructure <origin:block_pos>",
        "guideme exportstructure <origin:block_pos> <sizeX:guideme:size> <sizeY:guideme:size> <sizeZ:guideme:size>",
    ];
    let count = if own { all.len() } else { 2 };
    let all = all[..count].iter();
    all.map(|usage| Command::op(usage, GAME_MASTERS)).collect()
}

/// What one of the commands for buildings asks.
fn building(command: &CommandInvocation) -> Option<Wish> {
    let Some(CommandArgumentValue::BlockPos(at)) = command.argument("origin") else {
        return None;
    };
    let side = |name| text(command, name)?.parse().ok();
    match command.literals.get(1)?.as_str() {
        "placeallstructures" => Some(Wish::PlaceAll {
            at: *at,
            guide: text(command, "guide").map(str::to_owned),
        }),
        "importstructure" => Some(Wish::Import { at: *at }),
        "exportstructure" => Some(Wish::Export {
            from: *at,
            size: [side("sizeX")?, side("sizeY")?, side("sizeZ")?],
        }),
        _ => None,
    }
}

pub fn run(
    host: &mut dyn ServerHost,
    command: &CommandInvocation,
    key: ItemKey,
    to: &ToClient<OpenGuide>,
    structures: &Structures,
) -> Flow {
    if let Some(wish) = building(command) {
        let known = HERE.get().map(|ui| ui.guides());
        let known = |id: &str| {
            known
                .as_ref()
                .is_some_and(|guides| guides.all.contains_key(id))
        };
        // The other way round than most commands, as in Java.
        let count = match &wish {
            Wish::PlaceAll {
                guide: Some(id), ..
            } => i32::from(!known(id)),
            _ => 0,
        };
        structures.ask(host, item::of(key, item::ITEM), wish);
        COUNTED.set(Some(count));
        return Flow::Cancel;
    }
    let words: Vec<&str> = command.literals.iter().map(String::as_str).collect();
    let (Some(CommandArgumentValue::Players(players)), Some(guide)) =
        (command.argument("targets"), text(command, "guide"))
    else {
        return Flow::Continue;
    };
    match words[..] {
        ["guideme", "open"] => {
            let anchor = anchor(command);
            for player in players {
                network::open(host, to, *player, guide, anchor.as_ref());
            }
            COUNTED.set(Some(0));
        }
        ["guideme", "give"] => {
            let stack = item::of(key, guide);
            for player in players {
                item::give(host, *player, stack.clone());
            }
            let who = match players[..] {
                [player] => Ok((player.name(host).unwrap_or_default(), player.uuid())),
                _ => Err(players.len()),
            };
            COUNTED.set(i32::try_from(players.len()).ok());
            let guide = guide.to_owned();
            if let Some(first) = players.first() {
                let told =
                    engine::serve(host, *first, stack, move |server| server.gave(&guide, who));
                if told.is_none() {
                    say!("[guideme] nobody was told about a given guide");
                }
            }
        }
        _ => return Flow::Continue,
    }
    Flow::Cancel
}

/// `GuideClientCommand`, without the tool that writes a website.
pub fn on_the_client() -> [Command; 1] {
    [Command::new(
        "guidemec <guide:guideme:guide_id> open [page:guideme:page_anchor]",
    )]
}

pub fn run_here(host: &mut dyn ClientHost, command: &CommandInvocation, ui: &Ui) -> Flow {
    if !command
        .literals
        .iter()
        .map(String::as_str)
        .eq(["guidemec", "open"])
    {
        return Flow::Continue;
    }
    let Some(name) = text(command, "guide") else {
        return Flow::Continue;
    };
    let anchor = anchor(command);
    ui.read(host);
    match ui.guides().all.get(name) {
        Some(guide) => ui.open(host, guide, anchor),
        // With a page the original stops with an error in the log and says nothing.
        None if anchor.is_some() => say!("[guideme] Failed to open guide: there is no {name}"),
        None => {
            let mut line = Text::literal("").append(item::unknown(name));
            line.style.color = Some("red".to_owned());
            if let Err(error) = host.chat_line(line) {
                say!("[guideme] the player wasn't told: {error:?}");
            }
        }
    }
    Flow::Cancel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_as_typed() {
        for (typed, read) in [
            ("index.md", Ok("minecraft:index.md")),
            ("a:b/c.md", Ok("a:b/c.md")),
            ("a:b.md#", Ok("a:b.md#")),
            ("a:b.md#one-two", Ok("a:b.md#one-two")),
            ("a:b.md#\"one \\\"two\\\"\"", Ok("a:b.md#one \"two\"")),
            ("a:b.md#'x'", Ok("a:b.md#x")),
            ("a:b.md#x y", Err(("command.unknown.argument", 9))),
            ("a:b.md#x!", Err(("argument.resource_or_id.invalid", 0))),
            ("a:b.mdA", Err(("argument.resource_or_id.invalid", 0))),
            ("a:b:c", Err(("argument.id.invalid", 0))),
            ("a:b.md#\"x", Err(("parsing.quote.expected.end", 9))),
            ("a:b.md#\"x\\y\"", Err(("parsing.quote.escape", 10))),
            ("a:b.md more", Err(("command.unknown.argument", 7))),
            ("a:b.md ", Err(("command.unknown.argument", 6))),
        ] {
            let page = read_page(typed).map_err(|wrong| (wrong.key, wrong.at));
            assert_eq!(page, read.map(str::to_owned), "{typed}");
        }
    }

    #[test]
    fn red_begins_where_the_mistake_is() {
        let line = "/execute as @a run guideme open @s a:b c.md more";
        let page = line.find("c.md").unwrap();
        assert_eq!(pointed(line, page), line.find("more"));
        assert_eq!(pointed("say c.md more", 4), None);
        assert_eq!(pointed("guideme foo ~ ~", 8), None);
        assert_eq!(pointed("guideme importstructure ~ ~ ~", 8), None);
        assert_eq!(pointed("guideme openn @s a:b", 8), None);
        assert_eq!(pointed("guideme open @s Not:Good c.md", 16), None);
        assert_eq!(pointed("guidemec a:b open c.md more", 18), Some(23));
        assert_eq!(pointed("guideme open @s a:b c.md", 20), None);
    }

    #[test]
    fn only_what_is_about_players_goes_to_their_regions() {
        assert!(is_about_players(&["guideme", "give"]));
        assert!(is_about_players(&["guideme", "open"]));
        assert!(is_about_players(&["guidemec", "open"]));
        assert!(!is_about_players(&["guideme", "placeallstructures"]));
        assert!(!is_about_players(&["wits"]));
    }

    #[test]
    fn a_guide_that_cannot_be_is_pointed_at() {
        let line = r#"/give @s guideme:guide[guideme:guide_id = "No"]"#;
        assert_eq!(guide_in(line), line.find("\"No"));
        assert_eq!(guide_in("give @s stone"), None);
    }

    #[test]
    fn suggestions_start_at_any_part_of_a_name() {
        let names = ["ae2:guide", "testmod:guide", "testmod:big_book"];
        let found = |typed: &str| {
            suggest(names.into_iter(), typed)
                .into_iter()
                .map(|one| one.text)
                .collect::<Vec<_>>()
        };
        assert_eq!(found(""), names);
        assert_eq!(found("bo"), ["testmod:big_book"]);
        assert_eq!(found("TEST"), ["testmod:guide", "testmod:big_book"]);
        assert_eq!(found("ae2:"), ["ae2:guide"]);
        assert_eq!(found("mod"), [""; 0]);
        assert_eq!(found("ae2:guide"), [""; 0]);
    }
}
