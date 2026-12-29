
/// Put in by tools/workshop/checks.py, only in the copy that it tests.
#[cfg(test)]
mod what_the_game_asks_at_its_start {
    use mod_api::__private::{RuleSchema, install_parts};

    /// The game does this at its start, and stops with a message when something is registered twice or wrongly.
    #[test]
    fn the_game_takes_what_the_mod_registers() {
        let entry = mod_api::ModEntry::new("MOD_ID", Box::new(<super::MOD_TYPE as Default>::default()));
        let rules = RuleSchema { category: &|_| true, position: &|_| None, rule_count: 0 };
        assert_eq!(install_parts(&[entry], &rules, |_| true), Ok(()));  // once, because a mod may refuse to register twice
    }
}
