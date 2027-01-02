//! Java's patterns, matched against a whole id as `String.matches` does.
pub struct Pattern(fancy_regex::Regex);

impl Pattern {
    pub fn read(pattern: &str) -> Result<Self, String> {
        // Java's possessive groups and look-arounds are written the same here.
        fancy_regex::Regex::new(&format!("^(?:{pattern})\\z"))
            .map(Self)
            .map_err(|error| format!("Invalid regex pattern '{pattern}': {error}"))
    }

    pub fn matches(&self, id: &str) -> bool {
        self.0.is_match(id).unwrap_or(false)
    }
}
