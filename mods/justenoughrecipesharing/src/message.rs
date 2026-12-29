//! The mark a shared recipe has in its chat message (`RecipeChatComponentFactory`). It is on two spaces at the end, as the text that
//! a click with Shift held types: what a player sees doesn't change, and every way the game lays its chat out keeps it.
const PREFIX: &str = "jers:";
/// The two spaces that carry it.
pub const SPACES: &str = "  ";
/// The words around it: who shared, then the spaces.
pub const WORDS: &str = "misc.justenoughrecipesharing.shared_recipe";

pub type Id = u128;

/// The mark of a recipe.
pub fn mark(id: Id) -> String {
    let hex = format!("{id:032x}");
    format!("{PREFIX}{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}
/// The recipe a mark stands for.
pub fn marked(mark: &str) -> Option<Id> {
    let hex: Vec<&str> = mark.strip_prefix(PREFIX)?.split('-').collect();
    let right = hex.iter().map(|part| part.len()).eq([8, 4, 4, 4, 12]) && hex.iter().all(|part| part.bytes().all(|c| c.is_ascii_hexdigit()));
    right.then(|| Id::from_str_radix(&hex.concat(), 16).ok()).flatten()
}

/// The mark of an empty line below a message, which the recipe is drawn over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub recipe: Id,
    /// 0 for the lowest.
    pub from_bottom: usize,
    /// The game's tick when the message came.
    pub added: u64,
}

impl Row {
    pub fn mark(self) -> String {
        format!("{} {} {}", mark(self.recipe), self.from_bottom, self.added)
    }
    pub fn marked(mark: &str) -> Option<Self> {
        let mut parts = mark.split(' ');
        let row = Self { recipe: marked(parts.next()?)?, from_bottom: parts.next()?.parse().ok()?, added: parts.next()?.parse().ok()? };
        parts.next().is_none().then_some(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_the_originals_and_is_read_back() {
        let id = 0x0123_4567_89ab_cdef_0011_2233_4455_6677;
        assert_eq!(mark(id), "jers:01234567-89ab-cdef-0011-223344556677");
        assert_eq!(marked(&mark(id)), Some(id));
        let row = Row { recipe: id, from_bottom: 3, added: 1234 };
        assert_eq!(Row::marked(&row.mark()), Some(row));
        assert_eq!(marked(&row.mark()), None, "an empty line isn't a message");
        assert_eq!(Row::marked(&mark(id)), None);
        for other in ["", "jers:", "Steve", "jers:01234567", "jers:01234567-89ab-cdef-0011-22334455667g"] {
            assert_eq!(marked(other), None, "{other}");
        }
    }
}
