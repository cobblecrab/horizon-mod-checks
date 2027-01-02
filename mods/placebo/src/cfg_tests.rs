use super::*;

fn config(text: &str) -> Result<Config, String> {
    let mut config = Config { file: PathBuf::new(), title: "Test".into(), comment: None, categories: Vec::new(), changed: false };
    config.parse(text).map(|()| config)
}

#[test]
fn placebos_own_file_is_the_originals() {
    let mut config = config("").unwrap();
    crate::settings(&mut config);
    assert!(config.changed());
    assert_eq!(config.written().replace("\r\n", "\n"), include_str!("../tests/placebo.cfg"));
}

#[test]
fn a_file_that_is_right_stays() {
    let mut config = config(include_str!("../tests/placebo.cfg")).unwrap();
    crate::settings(&mut config);
    assert!(!config.changed());
    assert_eq!(config.written().replace("\r\n", "\n"), include_str!("../tests/placebo.cfg"));
}

#[test]
fn everything_a_file_can_hold() {
    let text = "General {\n  # no\n  I:a=5\n  I:\"b c\"=700\n  B:d=maybe\n  S:e <\n    one # two {\n    x = y\n  >\n  f=TRUE\n  sub {\n    S:g= 1.5f\n  }\n}\n";
    let mut config = config(text).unwrap();
    assert_eq!(config.int("a", "general", 1, 0, 10, ""), 5);
    assert_eq!(config.int("b c", "general", 1, 0, 10, ""), 10);
    assert_eq!(config.strings("e", "general", &["z"], ""), ["one # two {", "x = y"]);
    assert_eq!(config.float("g", "general.sub", 1.0, 0.0, 9.0, ""), 1.5);
    assert!(!config.changed());
    assert!(config.boolean("d", "general", true, ""));
    assert!(config.changed());
    assert!(config.boolean("f", "general", false, ""));
    let written = config.written().replace("\r\n", "\n");
    assert!(written.contains("    I:\"b c\"=700\n"), "{written}");
    assert!(written.contains("    S:e <\n        one # two {\n        x = y\n     >\n"), "{written}");
    assert!(written.contains("Range: [0.0 ~ 9.0]\n        S:g= 1.5f\n    }\n\n}\n\n\n"), "{written}");
}

#[test]
fn what_breaks_a_file() {
    for wrong in ["a=1", "a {\n b=1\n}\n}", "a {\n S:b < x\n}", "a {\n b ;\n}", "a {\n \"b=1\n}", "{\n}", "a {\n >\n}"] {
        assert!(config(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn a_new_list_and_a_comment() {
    let mut config = config("").unwrap();
    config.category_comment("Some Thing", "What it is");
    assert_eq!(config.strings("list", "some thing", &["a", "b"], "Two"), ["a", "b"]);
    let written = config.written().replace("\r\n", "\n");
    assert!(written.contains("# some thing\n#---"), "{written}");
    assert!(written.contains("\"some thing\" {\n    # Two\n    # Default: [a], [b]\n    S:list <\n        a\n        b\n     >\n}\n"), "{written}");
}

#[test]
fn numbers_as_java_reads_them() {
    let same = [("0x1p3", 8.0), ("-0x1.8P1f", -3.0), ("0x.8p0", 0.5), (" 5.", 5.0), (".5d", 0.5), ("-Infinity", f32::NEG_INFINITY), ("1e3F", 1000.0)];
    for (text, number) in same {
        assert_eq!(java_number(text), Some(number), "{text}");
    }
    assert!(java_number("-NaN").is_some_and(f32::is_nan));
    for wrong in ["0x1", "0xp1", "0x.p1", "inf", "--1", "", "1_0", "\u{661}"] {
        assert_eq!(java_number(wrong), None, "{wrong}");
    }
    assert_eq!([java_int("-\u{661}\u{ff12}"), java_int("+4"), java_int("0x1")], [Some(-12), Some(4), None]);
}
