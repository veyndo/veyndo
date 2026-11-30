//! Public navigation: a hidden category hides its whole branch, and every entry is shown in the visitor's language.
use crate::domain::content::translated_object;
use crate::types::category::{Category, CategoryData, CategoryText};
use serde_json::{Value, json};
use std::collections::HashMap;
use veyndo_core::document::view;

/// The entries of the navigation in the given order, without hidden categories and their descendants.
pub fn entries(tree: &[Category], locale: &str, main: &str) -> Vec<Value> {
    // A hidden ancestor hides its entire navigation branch; direct active listings remain available.
    let parents: HashMap<&str, (Option<&str>, bool)> = tree
        .iter()
        .map(|c| {
            (
                c.id.as_str(),
                (
                    c.parent_id.as_deref(),
                    view::<CategoryData>(&c.data).visible != false,
                ),
            )
        })
        .collect();
    let visible = |id: &str| {
        let mut next = Some(id);
        while let Some(current) = next {
            match parents.get(current) {
                Some((parent, true)) => next = *parent,
                Some((_, false)) => return false,
                None => break,
            }
        }
        true
    };
    tree.iter()
        .filter(|c| visible(&c.id))
        .map(|c| {
            let data: CategoryData = view(&c.data);
            let tr: CategoryText = view(&translated_object(&data.translations, locale, main));
            json!({"id":c.id,"parentId":c.parent_id,"name":tr.name,"description":tr.description,"slug":tr.slug,"type":data.r#type,"url":data.url,"position":c.position})
        })
        .collect()
}

/// The part of a projected path (`chain`, top first) from the navigation `root` down to `id`, when
/// every category on it is active and each one is the parent of the next; otherwise `None`.
/// A missing or moved ancestor breaks the parent links, so a stale path never admits.
pub fn admissible_chain(chain: Vec<Category>, root: &str, id: &str) -> Option<Vec<Category>> {
    let start = chain.iter().position(|c| c.id == root)?;
    let chain: Vec<Category> = chain.into_iter().skip(start).collect();
    let linked = chain
        .windows(2)
        .all(|pair| pair[1].parent_id.as_deref() == Some(pair[0].id.as_str()));
    let active = chain
        .iter()
        .all(|c| c.data.get("active") == Some(&Value::Bool(true)));
    (linked && active && chain.last().is_some_and(|c| c.id == id)).then_some(chain)
}

/// At most `max` categories of a breadth-first read of at most `max + 1` rows with their levels: everything when it fits,
/// otherwise only the levels above the one the read was cut in (`false`: not complete).
pub fn complete_levels(levels: Vec<(Category, i32)>, max: usize) -> (Vec<Category>, bool) {
    if levels.len() <= max {
        return (levels.into_iter().map(|(c, _)| c).collect(), true);
    }
    let cut = levels.last().map(|(_, level)| *level).unwrap_or(0);
    (
        levels
            .into_iter()
            .filter(|(_, level)| *level < cut)
            .map(|(c, _)| c)
            .collect(),
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::{admissible_chain, complete_levels, entries};
    use crate::types::category::Category;
    use serde_json::{Value, json};

    fn category(id: &str, parent: Option<&str>, data: Value) -> Category {
        Category {
            id: id.into(),
            parent_id: parent.map(str::to_owned),
            position: 0,
            revision: 1,
            data,
        }
    }

    #[test]
    fn a_hidden_category_hides_its_branch_and_names_inherit_the_main_language() {
        let tree = [
            category(
                "root",
                None,
                json!({"type":"page","translations":{"es":{"name":"Catálogo"}}}),
            ),
            category(
                "lamps",
                Some("root"),
                json!({"type":"page","translations":{"es":{"name":"Lámparas","slug":"lamparas"},"de":{"name":"Leuchten"}}}),
            ),
            category(
                "hidden",
                Some("root"),
                json!({"visible":false,"type":"page","translations":{"es":{"name":"Oculto"}}}),
            ),
            category(
                "below",
                Some("hidden"),
                json!({"type":"page","translations":{"es":{"name":"Debajo"}}}),
            ),
        ];
        let list = entries(&tree, "de-DE", "es-ES");
        let ids: Vec<&str> = list.iter().map(|e| e["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["root", "lamps"]);
        assert_eq!(list[0]["name"], "Catálogo");
        assert_eq!(list[1]["name"], "Leuchten");
        assert_eq!(list[1]["slug"], "lamparas");
        assert_eq!(list[1]["parentId"], "root");
    }

    #[test]
    fn a_chain_admits_only_an_active_linked_path_below_the_root() {
        let path = || {
            vec![
                category("top", None, json!({"active":true})),
                category("root", Some("top"), json!({"active":true})),
                category("lamps", Some("root"), json!({"active":true})),
                category("desk", Some("lamps"), json!({"active":true})),
            ]
        };
        let ids = |c: Option<Vec<super::Category>>| {
            c.map(|c| c.into_iter().map(|c| c.id).collect::<Vec<_>>())
        };
        assert_eq!(
            ids(admissible_chain(path(), "root", "desk")),
            Some(vec!["root".into(), "lamps".into(), "desk".into()])
        );
        // Outside the channel's root, a different target or an inactive ancestor: refused.
        assert!(admissible_chain(path(), "elsewhere", "desk").is_none());
        assert!(admissible_chain(path(), "root", "lamps").is_none());
        let mut inactive = path();
        inactive[2].data = json!({"active":false});
        assert!(admissible_chain(inactive, "root", "desk").is_none());
        // A deleted ancestor leaves a gap in the parent links.
        let mut gap = path();
        gap.remove(2);
        assert!(admissible_chain(gap, "root", "desk").is_none());
        // The inactive category above the root does not matter.
        let mut above = path();
        above[0].data = json!({"active":false});
        assert!(admissible_chain(above, "root", "desk").is_some());
    }

    #[test]
    fn a_cut_breadth_first_read_keeps_only_its_complete_levels() {
        let rows: Vec<(super::Category, i32)> =
            [("r", 0), ("a", 1), ("b", 1), ("a1", 2), ("a2", 2)]
                .into_iter()
                .map(|(id, level)| (category(id, None, json!({})), level))
                .collect();
        let ids = |r: (Vec<super::Category>, bool)| {
            (r.0.into_iter().map(|c| c.id).collect::<Vec<_>>(), r.1)
        };
        let all = || {
            rows.iter()
                .map(|(c, l)| (category(&c.id, None, json!({})), *l))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ids(complete_levels(all(), 5)),
            (
                vec!["r".into(), "a".into(), "b".into(), "a1".into(), "a2".into()],
                true
            )
        );
        assert_eq!(
            ids(complete_levels(all(), 4)),
            (vec!["r".into(), "a".into(), "b".into()], false)
        );
        assert_eq!(
            ids(complete_levels(all().into_iter().take(3).collect(), 2)),
            (vec!["r".into()], false)
        );
    }
}
