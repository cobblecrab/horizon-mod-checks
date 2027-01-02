fn about_whom(root: &Context) {
    let last = root.last_child();
    let words: Vec<&str> = match last.command {
        Some("native_mod_command") => last.literals.iter().map(String::as_str).collect(),
        _ => Vec::new(),
    };
    ::mod_guideme::commands::runs(&words);
}
