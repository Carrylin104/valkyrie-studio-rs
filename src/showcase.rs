//! Curated, editable screen pairs. Layout previews, the editor and the two USB
//! renderers consume the same normalized snapshot. Browsing is read-only.
use crate::renderers::layout::Layout;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const PALETTES: &[&str] = &["iris", "frost", "lagoon", "rose", "pearl", "mist"];

#[derive(Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub title: String,
    pub category: String,
    pub subtitle: String,
    pub description: String,
    #[serde(default)]
    pub featured: bool,
    pub vk03: Layout,
    pub b360: Layout,
}

pub fn collection() -> &'static [Theme] {
    static CATALOG: OnceLock<Vec<Theme>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let data: Vec<Theme> = serde_json::from_str(include_str!("../assets/showcase.json"))
            .expect("invalid built-in theme catalog");
        data.into_iter()
            .map(|mut entry| {
                entry.vk03 = entry.vk03.normalize("vk03");
                entry.b360 = entry.b360.normalize("b360");
                entry
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderers::wallpaper::find_embedded_bytes;
    use std::collections::HashSet;
    #[test]
    fn all_pairs_are_editable_and_fit_their_screens() {
        let wallpapers: Vec<serde_json::Value> =
            serde_json::from_slice(find_embedded_bytes("catalog.json").unwrap()).unwrap();
        let raw: Vec<Theme> =
            serde_json::from_str(include_str!("../assets/showcase.json")).unwrap();
        let mut ids = HashSet::new();
        assert!(collection().iter().filter(|t| t.featured).count() >= 3);
        for (item, input) in collection().iter().zip(raw) {
            assert!(ids.insert(&item.id));
            assert!(["paper", "utility", "clock", "monitor", "music", "motion"]
                .contains(&item.category.as_str()));
            for (a, b) in [(&item.vk03, &input.vk03), (&item.b360, &input.b360)] {
                assert_eq!(
                    serde_json::to_value(a).unwrap(),
                    serde_json::to_value(b).unwrap(),
                    "{}",
                    item.id
                );
                if crate::renderers::desk::owns(&a.wallpaper) {
                    assert_eq!(item.category, "paper");
                    assert_eq!(item.id, a.wallpaper);
                    assert_eq!(a.background, "wallpaper");
                    assert!(wallpapers.iter().any(|v| v["id"] == item.id));
                    continue;
                }
                assert!(!a.elements.is_empty());
                if matches!(a.background.as_str(), "wallpaper" | "ambient") {
                    let w = wallpapers.iter().find(|x| x["id"] == a.wallpaper).unwrap();
                    for key in ["vk03_file", "b360_file"] {
                        assert!(find_embedded_bytes(w[key].as_str().unwrap()).is_some());
                    }
                }
            }
        }
        for tag in ["paper", "utility", "clock", "monitor", "music", "motion"] {
            assert!(collection().iter().any(|entry| entry.category == tag));
        }
    }
}
