//! Compares our reader with the original's own library, run in Java.

use super::{Align, Attribute, Fail, Kind, Node, Reference, Tag, Value, parse};
use serde_json::{Map, Value as Json, json};

fn attributes(tag: &Tag) -> Json {
    tag.attributes
        .iter()
        .map(|attribute| match attribute {
            Attribute::Spread(value) => {
                json!({"type": "mdxJsxExpressionAttribute", "value": value})
            }
            Attribute::Named { name, value } => {
                let value = match value {
                    None => Json::Null,
                    Some(Value::Text(text)) => json!(text),
                    Some(Value::Expression(text)) => {
                        json!({"type": "mdxJsxAttributeValueExpression", "value": text})
                    }
                };
                json!({"type": "mdxJsxAttribute", "name": name, "value": value})
            }
        })
        .collect()
}

fn reference(kind: Reference) -> &'static str {
    match kind {
        Reference::Shortcut => "shortcut",
        Reference::Collapsed => "collapsed",
        Reference::Full => "full",
    }
}

/// Our tree written the way the original writes its own.
fn written(node: &Node) -> Json {
    let mut own = Map::new();
    let mut put = |key: &str, value: Json| {
        own.insert(key.to_owned(), value);
    };
    let kind = match &node.kind {
        Kind::Root => "root",
        Kind::Heading(depth) => {
            put("depth", json!(depth));
            "heading"
        }
        Kind::Paragraph => "paragraph",
        Kind::Text(value) => {
            put("value", json!(value));
            "text"
        }
        Kind::Emphasis => "emphasis",
        Kind::Strong => "strong",
        Kind::Delete => "delete",
        Kind::InlineCode(value) => {
            put("value", json!(value));
            "inlineCode"
        }
        Kind::Code { value, lang, meta } => {
            put("value", json!(value));
            put("lang", json!(lang));
            put("meta", json!(meta));
            "code"
        }
        Kind::Break => "break",
        Kind::ThematicBreak => "thematicBreak",
        Kind::Blockquote => "blockquote",
        Kind::List {
            ordered,
            start,
            spread,
        } => {
            put("ordered", json!(ordered));
            if *ordered {
                put("start", json!(start));
            }
            put("spread", json!(spread));
            "list"
        }
        Kind::ListItem { spread } => {
            put("spread", json!(spread));
            "listItem"
        }
        Kind::Link { url, title } => {
            put("url", json!(url));
            put("title", json!(title));
            "link"
        }
        Kind::LinkReference {
            kind,
            identifier,
            label,
        } => {
            put("referenceType", json!(reference(*kind)));
            put("identifier", json!(identifier));
            put("label", json!(label));
            "linkReference"
        }
        Kind::Image { url, title, alt } => {
            put("url", json!(url));
            put("title", json!(title));
            put("alt", json!(alt));
            "image"
        }
        Kind::ImageReference {
            kind,
            identifier,
            label,
            alt,
        } => {
            put("referenceType", json!(reference(*kind)));
            put("identifier", json!(identifier));
            put("label", json!(label));
            put("alt", json!(alt));
            "imageReference"
        }
        Kind::Definition {
            url,
            title,
            identifier,
            label,
        } => {
            put("url", json!(url));
            put("title", json!(title));
            put("identifier", json!(identifier));
            put("label", json!(label));
            "definition"
        }
        Kind::Table(align) => {
            put(
                "align",
                align
                    .iter()
                    .map(|align| {
                        json!(align.map(|align| match align {
                            Align::Left => "left",
                            Align::Center => "center",
                            Align::Right => "right",
                        }))
                    })
                    .collect(),
            );
            "table"
        }
        Kind::TableRow => "tableRow",
        Kind::TableCell => "tableCell",
        Kind::Yaml(value) => {
            put("value", json!(value));
            "yamlFrontmatter"
        }
        Kind::Block(tag) | Kind::Inline(tag) => {
            put("name", json!(tag.name));
            put("attributes", attributes(tag));
            if matches!(node.kind, Kind::Block(_)) {
                "mdxJsxFlowElement"
            } else {
                "mdxJsxTextElement"
            }
        }
    };
    put("type", json!(kind));
    if !node.children.is_empty() {
        put("children", node.children.iter().map(written).collect());
    }
    if let Some(span) = node.span {
        let point =
            |p: super::Point| json!({"line": p.line, "column": p.column, "offset": p.offset});
        put(
            "position",
            json!({"start": point(span.start), "end": point(span.end)}),
        );
    }
    Json::Object(own)
}

/// Leaves out what says nothing: fields that are null and empty lists of children.
fn tidy(value: &Json) -> Json {
    match value {
        Json::Object(all) => Json::Object(
            all.iter()
                .filter(|(key, value)| {
                    !value.is_null()
                        && !(key.as_str() == "children"
                            && value.as_array().is_some_and(Vec::is_empty))
                })
                .map(|(key, value)| (key.clone(), tidy(value)))
                .collect(),
        ),
        Json::Array(all) => all.iter().map(tidy).collect(),
        other => other.clone(),
    }
}

fn read_ours(text: &str) -> Json {
    match parse(text) {
        Ok(tree) => tidy(&written(&tree)),
        Err(Fail::Crash(_)) => json!({"crash": true}),
        Err(Fail::Page { message, at }) => {
            let mut own = json!({"error": message});
            if let Some(at) = at {
                own["line"] = json!(at.line);
                own["column"] = json!(at.column);
            }
            own
        }
    }
}

fn compare(pages: impl Iterator<Item = (String, Json)>) {
    let (mut all, mut wrong) = (0, 0);
    for (text, java) in pages {
        all += 1;
        let ours = std::panic::catch_unwind(|| read_ours(&text))
            .unwrap_or_else(|_| json!({"panic": true}));
        let java = if java.get("crash").is_some() {
            json!({"crash": true})
        } else {
            tidy(&java)
        };
        if ours != java {
            wrong += 1;
            if wrong <= 400 {
                println!("CASE {}\n  ours {ours}\n  java {java}", json!(text));
            }
        }
    }
    println!("TOTAL {all} pages, {wrong} read differently");
    assert_eq!(wrong, 0);
}

/// Pages of the original's own tests and some put together by chance, with what Java made of them. The examples of the
/// CommonMark spec aren't here, because they have another licence.
#[test]
fn saved_pages_read_as_in_java() {
    compare(
        include_str!("java.jsonl")
            .lines()
            .map(|line| serde_json::from_str(line).unwrap()),
    );
}

/// Any other pages: `GUIDEME_CASES` holds them, `GUIDEME_JAVA` what Java made of them. Without those two, this test
/// looks at nothing: see `tools/guideme/README.md`.
#[test]
fn other_pages_read_as_in_java() {
    let (Ok(cases), Ok(java)) = (
        std::env::var("GUIDEME_CASES"),
        std::env::var("GUIDEME_JAVA"),
    ) else {
        return;
    };
    let cases: Vec<String> = serde_json::from_slice(&std::fs::read(cases).unwrap()).unwrap();
    let java: Vec<Json> = serde_json::from_slice(&std::fs::read(java).unwrap()).unwrap();
    assert_eq!(cases.len(), java.len());
    compare(cases.into_iter().zip(java));
}
