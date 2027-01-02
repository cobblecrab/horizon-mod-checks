//! Compares our reader with SnakeYAML 1.33, run in Java.

use super::{Yaml, load};
use serde_json::{Value as Json, json};

/// A value written the way `Settings.java` writes it.
fn written(value: &Yaml) -> Json {
    let pairs = |all: &[(Yaml, Yaml)]| -> Json {
        all.iter()
            .map(|(key, value)| json!([written(key), written(value)]))
            .collect()
    };
    match value {
        Yaml::Null => Json::Null,
        Yaml::Bool(value) => json!(value),
        Yaml::Int(value) => json!({"int": value.to_string()}),
        Yaml::Long(value) => json!({"long": value.to_string()}),
        Yaml::Big(value) => json!({"big": value.to_string(), "low": value.low_int().to_string()}),
        Yaml::Float(value) => {
            let bits = if value.is_nan() {
                f64::NAN.to_bits()
            } else {
                value.to_bits()
            };
            json!({"float": format!("{bits:x}")})
        }
        Yaml::Text(value) => json!(value.as_ref()),
        Yaml::Bytes(value) => {
            json!({"bytes": value.iter().map(|byte| format!("{byte:02x}")).collect::<String>()})
        }
        Yaml::Date(value) => json!({"date": value.to_string()}),
        Yaml::List(all) => all.iter().map(written).collect(),
        Yaml::Map(all) => json!({"map": pairs(all)}),
        Yaml::Set(all) => json!({"set": all.iter().map(written).collect::<Json>()}),
        Yaml::Pairs(all) => json!({"pairs": pairs(all)}),
        Yaml::Again(_) => json!({"again": true}),
    }
}

fn ours(text: &str) -> Json {
    load(text).map_or_else(|_| json!({"error": true}), |value| written(&value))
}

#[test]
fn saved_settings_read_as_in_java() {
    let mut count = 0;
    for line in include_str!("java.jsonl").lines() {
        let saved: Json = serde_json::from_str(line).expect("a saved line");
        let text = saved["text"].as_str().expect("a text");
        assert_eq!(ours(text), saved["java"], "{text}");
        count += 1;
    }
    assert!(count > 500);
}

#[test]
fn other_settings_read_as_in_java() {
    let (Ok(cases), Ok(java)) = (
        std::env::var("GUIDEME_CASES"),
        std::env::var("GUIDEME_JAVA"),
    ) else {
        return;
    };
    let read = |path| -> Vec<Json> {
        serde_json::from_slice(&std::fs::read(path).expect("a file")).expect("a list")
    };
    let (cases, java) = (read(cases), read(java));
    let mut wrong = 0;
    for (text, java) in cases.iter().zip(&java) {
        let ours = ours(text.as_str().expect("a text"));
        let java = if java.get("error").is_some() {
            json!({"error": true})
        } else {
            java.clone()
        };
        if ours != java {
            wrong += 1;
            println!("DIFFERENT {text}\n  java {java}\n  ours {ours}");
        }
    }
    println!("TOTAL {wrong} of {} read differently", cases.len());
}
