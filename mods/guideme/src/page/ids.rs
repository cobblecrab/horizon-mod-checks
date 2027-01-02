//! Names of pages, items and pictures, and what the links on a page lead to: `IdUtils`, `LinkParser`, the game's
//! `Identifier` and as much of Java's `URI` as those use.
use crate::layout::tree::Anchor;

/// Why a name can't be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    /// `IdentifierException`, with what it says.
    Name(String),
    /// Something the original doesn't reckon with, so that it stops reading the page.
    Crash(String),
}

/// `StringEscapeUtils.escapeJava`, which goes over all that `IdentifierException` says.
fn escaped(text: &str) -> String {
    let mut out = String::new();
    for unit in text.encode_utf16() {
        match unit {
            0x22 => out.push_str("\\\""),
            0x5C => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x09 => out.push_str("\\t"),
            0x0A => out.push_str("\\n"),
            0x0C => out.push_str("\\f"),
            0x0D => out.push_str("\\r"),
            0x20..0x7F => out.push(char::from(unit as u8)),
            _ => out.push_str(&format!("\\u{unit:04X}")),
        }
    }
    out
}

fn is_name_part(c: char) -> bool {
    matches!(c, '_' | '-' | '.' | 'a'..='z' | '0'..='9')
}

/// `Identifier.fromNamespaceAndPath`.
pub fn named(namespace: &str, path: &str) -> Result<String, Fail> {
    let refuse = |what: &str| {
        Err(Fail::Name(escaped(&format!(
            "Non {what}: {namespace}:{path}"
        ))))
    };
    if namespace == ".." || !namespace.chars().all(is_name_part) {
        return refuse("[a-z0-9_.-] character in namespace of identifier");
    }
    if !path.chars().all(|c| c == '/' || is_name_part(c)) {
        return refuse("[a-z0-9/._-] character in path of location");
    }
    Ok(format!("{namespace}:{path}"))
}

/// `Identifier.parse`.
pub fn read(text: &str) -> Result<String, Fail> {
    match text.split_once(':') {
        Some(("", path)) => named("minecraft", path),
        Some((namespace, path)) => named(namespace, path),
        None => named("minecraft", text),
    }
}

/// The part of a name before the `:`.
pub fn namespace(id: &str) -> &str {
    id.split_once(':')
        .map_or("minecraft", |(namespace, _)| namespace)
}

pub fn path(id: &str) -> &str {
    id.split_once(':').map_or(id, |(_, path)| path)
}

/// `IdUtils.resolveId`.
pub fn resolve(text: &str, default_namespace: &str) -> Result<String, Fail> {
    if text.contains(':') {
        read(text)
    } else {
        named(default_namespace, text)
    }
}

/// `IdUtils.resolveLink`: a name as it is written on the page `anchor`.
pub fn resolve_link(text: &str, anchor: &str) -> Result<String, Fail> {
    if let Some(path) = text.strip_prefix('/') {
        return named(namespace(anchor), path);
    }
    if text.contains(':') {
        return read(text);
    }
    uri::check(text).map_err(Fail::Crash)?;
    named(namespace(anchor), &uri::beside(path(anchor), text))
}

/// Where a link leads.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Page(Anchor),
    Outside(String),
    Wrong(&'static str),
}

/// `LinkParser.parseLink`, on the page `page`.
pub fn follow(href: &str, page: &str, exists: impl Fn(&str) -> bool) -> Target {
    if uri::check(href).is_ok()
        && let Some(scheme) = uri::scheme(href)
        && (scheme == "http" || scheme.eq_ignore_ascii_case("https"))
    {
        return Target::Outside(href.to_owned());
    }
    let (href, place) = match href.split_once('#') {
        Some((href, place)) => (href, Some(place.to_owned())),
        None => (href, None),
    };
    // Two differences from the original (B105, B106): `#place` alone means this page, where the original looks for a page
    // without a name, and an address that can't be read only spoils the link, not the whole page.
    let found = match href {
        "" if place.is_some() => Ok(page.to_owned()),
        _ => resolve_link(href, page),
    };
    match found {
        Err(_) => Target::Wrong("Invalid link"),
        Ok(id) if !exists(&id) => Target::Wrong("Page does not exist"),
        Ok(id) => Target::Page(Anchor {
            page: id.into(),
            place,
        }),
    }
}

/// `PageAnchor.parse`.
pub fn read_anchor(text: &str) -> Result<Anchor, Fail> {
    let (page, place) = match text.split_once('#') {
        Some((page, place)) => (page, Some(place.to_owned())),
        None => (text, None),
    };
    Ok(Anchor {
        page: read(page)?.into(),
        place,
    })
}

/// Java's `URI`, only to know whether an address can be read, and to put a relative one behind another.
mod uri {
    const MARKS: &str = "_-!.~'()*";

    /// Letters from other alphabets, which Java lets through.
    fn is_other(c: char) -> bool {
        let space = matches!(
            c,
            '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
        );
        c > '\u{80}' && !space && !matches!(c, '\u{80}'..='\u{9f}')
    }

    /// Whether everything is a letter, a number, one of `signs`, or `%41`.
    fn fits(text: &str, signs: &str) -> bool {
        let mut rest = text.chars();
        while let Some(c) = rest.next() {
            let good = if c == '%' {
                let mut hex = || rest.next().is_some_and(|c| c.is_ascii_hexdigit());
                hex() && hex()
            } else {
                c.is_ascii_alphanumeric() || MARKS.contains(c) || signs.contains(c) || is_other(c)
            };
            if !good {
                return false;
            }
        }
        true
    }

    pub fn scheme(text: &str) -> Option<&str> {
        let at = text.find([':', '/', '?', '#'])?;
        text[at..].starts_with(':').then(|| &text[..at])
    }

    /// Whether `URI.create` reads it.
    pub fn check(text: &str) -> Result<(), String> {
        let bad = |what: &str| Err(format!("Illegal character in {what}: {text}"));
        let mut rest = text;
        let mut opaque = false;
        if let Some(scheme) = scheme(text) {
            let mut letters = scheme.chars();
            if !letters.next().is_some_and(|c| c.is_ascii_alphabetic())
                || !letters.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
            {
                return bad("scheme name");
            }
            rest = &text[scheme.len() + 1..];
            opaque = !rest.starts_with('/');
        } else if text.starts_with(':') {
            return bad("scheme name");
        }
        let (before, fragment) = rest
            .split_once('#')
            .map_or((rest, None), |(before, after)| (before, Some(after)));
        const ANY: &str = ";/?:@&=+$,[]";
        if fragment.is_some_and(|fragment| !fits(fragment, ANY)) {
            return bad("fragment");
        }
        if opaque {
            return if before.is_empty() || !fits(before, ANY) {
                bad("opaque part")
            } else {
                Ok(())
            };
        }
        let (mut path, query) = before
            .split_once('?')
            .map_or((before, None), |(path, query)| (path, Some(query)));
        if query.is_some_and(|query| !fits(query, ANY)) {
            return bad("query");
        }
        if let Some(after) = path.strip_prefix("//") {
            let end = after.find('/').unwrap_or(after.len());
            let host = &after[..end];
            if host.is_empty() && after.is_empty() && query.is_none() && fragment.is_none() {
                return bad("authority");
            }
            if !fits(host, "$,;:@&=+") && !is_v6(host) {
                return bad("authority");
            }
            path = &after[end..];
        }
        if fits(path, "/;:@&=+$,") {
            Ok(())
        } else {
            bad("path")
        }
    }

    /// `[::1]:80`, maybe with somebody's name before it.
    fn is_v6(host: &str) -> bool {
        let host = match host.split_once('@') {
            Some((user, host)) if fits(user, ";:&=+$,") => host,
            Some(_) => return false,
            None => host,
        };
        let Some((address, port)) = host.strip_prefix('[').and_then(|host| host.split_once(']'))
        else {
            return false;
        };
        let (address, zone) = address
            .split_once('%')
            .map_or((address, None), |(address, zone)| (address, Some(zone)));
        let digits = port.strip_prefix(':').unwrap_or(port);
        address.parse::<std::net::Ipv6Addr>().is_ok()
            && zone.is_none_or(|zone| {
                !zone.is_empty()
                    && zone
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "_.".contains(c))
            })
            && (port.is_empty() || port.starts_with(':'))
            && digits.chars().all(|c| c.is_ascii_digit())
            && (digits.is_empty() || digits.parse::<i32>().is_ok())
    }

    /// `URI.resolve` for an address without a scheme or a host, as text again.
    pub fn beside(base: &str, link: &str) -> String {
        let end = link.find(['?', '#']).unwrap_or(link.len());
        let (path, after) = link.split_at(end);
        if path.is_empty() && after.starts_with('#') {
            return format!("{base}{after}");
        }
        let folder = base.rfind('/').map_or("", |at| &base[..=at]);
        format!("{}{after}", shortened(&format!("{folder}{path}")))
    }

    /// `URI.normalize`: takes out `.` and `..`, and slashes that stand together.
    fn shortened(path: &str) -> String {
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let plain = !path.contains("//") && !parts.iter().any(|part| matches!(*part, "." | ".."));
        if plain {
            return path.to_owned();
        }
        let mut out: Vec<&str> = Vec::new();
        let mut last_is_folder = path.ends_with('/');
        for (index, part) in parts.iter().enumerate() {
            let is_last = index + 1 == parts.len();
            match *part {
                "." => last_is_folder |= is_last,
                ".." if out.last().is_some_and(|before| *before != "..") => {
                    out.pop();
                    last_is_folder |= is_last;
                }
                part => out.push(part),
            }
        }
        let mut text = if path.starts_with('/') {
            "/".to_owned()
        } else {
            String::new()
        };
        text.push_str(&out.join("/"));
        if last_is_folder && !out.is_empty() {
            text.push('/');
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `IdUtilsTest`.
    #[test]
    fn names_as_in_the_original() {
        let resolved = |text| resolve(text, "ae2").unwrap();
        assert_eq!(resolved("some_page"), "ae2:some_page");
        assert_eq!(resolved("ae2:some_page"), "ae2:some_page");
        assert_eq!(resolved("minecraft:some_page"), "minecraft:some_page");
        assert_eq!(
            resolve_link("./some_page.md", "ae2:folder/page.md").unwrap(),
            "ae2:folder/some_page.md"
        );
    }

    /// `LinkParserTest`.
    #[test]
    fn links_as_in_the_original() {
        let pages = ["ns:other/page.md", "ns2:abc/def.md", "ns_2:abc/def.md"];
        for (href, page, place) in [
            ("../other/page.md", pages[0], None),
            ("../other/page.md#fragment", pages[0], Some("fragment")),
            ("/other/page.md", pages[0], None),
            ("/other/page.md#fragment", pages[0], Some("fragment")),
            ("ns2:abc/def.md", pages[1], None),
            ("ns_2:abc/def.md", pages[2], None),
            ("ns2:abc/def.md#fragment", pages[1], Some("fragment")),
        ] {
            let found = follow(href, "ns:subfolder/page.md", |id| pages.contains(&id));
            assert_eq!(
                found,
                Target::Page(Anchor {
                    page: page.into(),
                    place: place.map(str::to_owned)
                }),
                "{href}"
            );
        }
    }

    /// Compares with what `tools/guideme/Links.java` wrote.
    fn compare(cases: &str) {
        for line in cases.lines() {
            let case: Vec<String> = serde_json::from_str(line).unwrap();
            let [href, page, link, target] = &case[..] else {
                panic!("{line}")
            };
            let ours = match resolve_link(href, page) {
                Ok(id) => format!("ok {id}"),
                Err(Fail::Name(why)) => format!("name {why}"),
                Err(Fail::Crash(_)) => "crash".to_owned(),
            };
            assert_eq!(&ours, link, "{line}");
            let ours = match follow(href, page, |_| true) {
                Target::Page(Anchor { page, place }) => {
                    format!("page {page} {}", place.as_deref().unwrap_or("null"))
                }
                Target::Outside(address) => format!("outside {address}"),
                Target::Wrong(why) => format!("wrong {why}"),
            };
            // Where ours means to differ: see `follow`.
            let target = match target.as_str() {
                "crash" => "wrong Invalid link",
                _ if href.starts_with('#') => {
                    assert_eq!(ours, format!("page {page} {}", &href[1..]), "{line}");
                    continue;
                }
                same => same,
            };
            assert_eq!(ours, target, "{line}");
        }
    }

    #[test]
    fn saved_links_lead_where_they_do_in_java() {
        compare(include_str!("links_java.txt"));
    }

    #[test]
    fn other_links_lead_where_they_do_in_java() {
        if let Ok(file) = std::env::var("GUIDEME_LINKS") {
            compare(&std::fs::read_to_string(file).unwrap());
        }
    }
}
