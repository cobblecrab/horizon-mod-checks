//! The settings at the top of a page, `Frontmatter`.
use super::ids;
use super::yaml::{self, Yaml};
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct Front {
    pub navigation: Option<Navigation>,
    /// Everything else, by its name.
    pub others: Vec<(Yaml, Yaml)>,
}

/// `FrontmatterNavigation`: where the page is in the list at the left.
#[derive(Clone, Debug)]
pub struct Navigation {
    pub title: String,
    pub parent: Option<Arc<str>>,
    pub position: i32,
    pub icon: Option<String>,
    pub icon_components: Option<Yaml>,
    pub max_depth: Option<i32>,
}

impl Front {
    pub fn other(&self, name: &str) -> Option<&Yaml> {
        self.others
            .iter()
            .find(|(key, _)| key.text() == Some(name))
            .map(|(_, value)| value)
    }

    /// `Frontmatter.parse`. The original writes in the log why it can't, and goes on without the settings.
    pub fn read(page: &str, text: &str) -> Result<Front, String> {
        let settings = yaml::load(text).map_err(|fail| fail.to_string())?;
        let Yaml::Map(settings) = settings else {
            return Err("The frontmatter isn't a map".to_owned());
        };
        let mut front = Front::default();
        for (key, value) in settings.iter() {
            if key.text() == Some("navigation") {
                front.navigation = navigation(page, value)?;
            } else if matches!(key, Yaml::Null) || matches!(value, Yaml::Null) {
                // `Map.copyOf` takes neither.
                return Err("Empty keys or values can't be used in the frontmatter".to_owned());
            } else {
                front.others.push((key.clone(), value.clone()));
            }
        }
        Ok(front)
    }
}

fn navigation(page: &str, value: &Yaml) -> Result<Option<Navigation>, String> {
    if matches!(value, Yaml::Null) {
        return Ok(None);
    }
    let map = value
        .map()
        .ok_or("The navigation key in the frontmatter has to be a map")?;
    let find = |name: &str| {
        map.iter()
            .find(|(key, _)| key.text() == Some(name))
            .map(|(_, value)| value)
    };
    let said = |name: &str| find(name).filter(|value| !matches!(value, Yaml::Null));
    let text = |name: &str| match said(name) {
        None => Ok(None),
        Some(value) => match value.text() {
            Some(text) => Ok(Some(text.to_owned())),
            None => Err(format!("Key {name} has to be a String!")),
        },
    };
    let number = |name: &str| match (find(name), said(name)) {
        (None, _) => Ok(None),
        (Some(_), None) => Err(format!("Key {name} is missing in navigation frontmatter")),
        (_, Some(value)) => value
            .int()
            .map(Some)
            .ok_or_else(|| format!("Key {name} has to be a number!")),
    };
    let title = text("title")?.ok_or("title is missing in navigation frontmatter")?;
    let parent = text("parent")?;
    let position = number("position")?.unwrap_or(0);
    let icon = text("icon")?;
    let icon_components = match said("icon_components") {
        // SnakeYAML's sets and pairs are no `Map`.
        Some(value) if value.map().is_none() => {
            return Err("Key icon_components has to be a map!".to_owned());
        }
        value => value.cloned(),
    };
    let max_depth = number("max_depth")?;
    if max_depth.is_some_and(|depth| depth < 0) {
        return Err("max_depth in navigation frontmatter must not be negative".to_owned());
    }
    let id = |text: Option<String>| {
        text.map(|text| ids::resolve(&text, ids::namespace(page)))
            .transpose()
            .map_err(|fail| match fail {
                ids::Fail::Name(why) | ids::Fail::Crash(why) => why,
            })
    };
    Ok(Some(Navigation {
        title,
        parent: id(parent)?.map(Arc::from),
        position,
        icon: id(icon)?,
        icon_components,
        max_depth,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Front, String> {
        Front::read("testmod:page.md", text)
    }

    /// `FrontmatterTest`.
    #[test]
    fn max_depth_as_in_the_original() {
        let depth = |text| read(text).unwrap().navigation.unwrap().max_depth;
        assert_eq!(depth("navigation:\n  title: Page\n"), None);
        assert_eq!(
            depth("navigation:\n  title: Page\n  max_depth: 0\n"),
            Some(0)
        );
        assert!(
            read("navigation:\n  title: Page\n  max_depth: -1\n")
                .unwrap_err()
                .contains("max_depth")
        );
    }

    #[test]
    fn the_rest_is_kept() {
        let front = read("item_ids: [a, b:c]\nnavigation:\n  title: T\n  parent: up.md\n  icon: stone\n  position: 3.9\n").unwrap();
        let navigation = front.navigation.as_ref().unwrap();
        assert_eq!(navigation.parent.as_deref(), Some("testmod:up.md"));
        assert_eq!(navigation.icon.as_deref(), Some("testmod:stone"));
        assert_eq!(navigation.position, 3);
        assert!(matches!(front.other("item_ids"), Some(Yaml::List(list)) if list.len() == 2));
        assert!(
            read("navigation:\n  title: 1\n")
                .unwrap_err()
                .contains("String")
        );
        assert!(read("a:\n").is_err());
        assert!(read("just text").is_err());
    }
}
