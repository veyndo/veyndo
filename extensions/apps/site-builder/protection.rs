//! Protected sections: a section a person protected keeps its content and its place when a model or an external agent writes the page. People edit protected sections like any other section.
use super::commands::{Command, Refusal, shape};
use serde_json::{Value, json};

/// Whether the section itself carries the merchant's protection.
fn marked(block: &Value) -> bool {
    block["protected"] == true
}
fn id(value: &Value) -> &str {
    value["id"].as_str().unwrap_or_default()
}
fn list<'v>(value: &'v Value, key: &str) -> &'v [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}
fn sections(page: &Value) -> &[Value] {
    list(&page["content"], "blocks")
}
/// The sections inside the columns of a section.
fn inner(block: &Value) -> impl Iterator<Item = &Value> {
    list(block, "cells").iter().flat_map(|c| list(c, "blocks"))
}
/// Whether this section or one in its columns is protected, so that it cannot be moved or removed.
fn pinned(block: &Value) -> bool {
    marked(block) || inner(block).any(marked)
}
fn pinned_cell(cell: &Value) -> bool {
    list(cell, "blocks").iter().any(marked)
}
/// The sections a person protected, by id; a protected column grid stands for everything inside it.
pub(crate) fn protected(page: &Value) -> Vec<&str> {
    sections(page)
        .iter()
        .flat_map(|b| {
            if marked(b) {
                vec![id(b)]
            } else {
                inner(b).filter(|x| marked(x)).map(id).collect()
            }
        })
        .collect()
}
/// Whether a section is protected itself or sits in a protected column grid.
pub(crate) fn covers(page: &Value, target: &str) -> bool {
    sections(page).iter().any(|b| {
        (marked(b) && (id(b) == target || inner(b).any(|x| id(x) == target)))
            || inner(b).any(|x| marked(x) && id(x) == target)
    })
}
/// A section with its defaults filled in; one this release cannot read is compared as it is written.
fn whole(block: &Value) -> Value {
    shape(block).unwrap_or_else(|| block.clone())
}
/// Where a section sits (its column, if any, and its position there) and its full saved shape.
fn located(page: &Value, target: &str) -> Option<(Value, usize, Value)> {
    for (i, block) in sections(page).iter().enumerate() {
        if id(block) == target {
            return Some((Value::Null, i, whole(block)));
        }
        for cell in list(block, "cells") {
            for (k, x) in list(cell, "blocks").iter().enumerate() {
                if id(x) == target {
                    return Some((json!([block["id"], cell["id"]]), k, whole(x)));
                }
            }
        }
    }
    None
}
/// Only people protect sections: the mark is removed wherever machine output sets it.
pub(crate) fn unmark(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(unmark),
        Value::Object(map) => {
            map.remove("protected");
            for key in ["cells", "blocks"] {
                if let Some(nested) = map.get_mut(key) {
                    unmark(nested);
                }
            }
        }
        _ => {}
    }
}

/// Puts pinned items back at their place in a rewritten list. A place is counted from the top; items that
/// close the list keep closing it, so a page that grows or shrinks keeps its protected opening and ending.
fn place(
    before: &[Value],
    after: &[Value],
    pins: fn(&Value) -> bool,
    restore: &dyn Fn(&Value, Option<&Value>) -> Value,
) -> Vec<Value> {
    let saved = |item: &Value| restore(item, after.iter().find(|a| id(a) == id(item)));
    let opening = before.iter().take_while(|b| pins(b)).count();
    let closing = before[opening..]
        .iter()
        .rev()
        .take_while(|b| pins(b))
        .count();
    let (middle, end) = before[opening..].split_at(before.len() - opening - closing);
    let mut out = before[..opening].iter().map(saved).collect::<Vec<_>>();
    out.extend(
        after
            .iter()
            .filter(|a| !before.iter().any(|b| pins(b) && id(b) == id(a)))
            .cloned(),
    );
    for (offset, item) in middle.iter().enumerate().filter(|(_, b)| pins(b)) {
        out.insert((opening + offset).min(out.len()), saved(item));
    }
    out.extend(end.iter().map(saved));
    out
}
/// A column that holds a protected section keeps its width and that section's place.
fn restore_cell(before: &Value, after: Option<&Value>) -> Value {
    let mut cell = before.clone();
    cell["blocks"] = Value::Array(place(
        list(before, "blocks"),
        after.map_or(&[], |a| list(a, "blocks")),
        marked,
        &|saved, _| saved.clone(),
    ));
    cell
}
/// A protected section returns to its saved form; a grid around a protected section stays that grid.
fn restore_section(before: &Value, after: Option<&Value>) -> Value {
    let mut block = before.clone();
    if !marked(before) {
        block["cells"] = Value::Array(place(
            list(before, "cells"),
            after.map_or(&[], |a| list(a, "cells")),
            pinned_cell,
            &restore_cell,
        ));
    }
    block
}

/// Restores every protected section in a page a machine wrote and names those it had changed, moved or
/// dropped. Everything else in `after` stays as written and is still untrusted.
pub fn keep(before: &Value, after: &mut Value) -> Vec<String> {
    // Machine output is unchecked here: nothing may be added to a malformed page, the validator refuses it.
    let Some(list) = after
        .pointer_mut("/content/blocks")
        .filter(|blocks| blocks.is_array())
    else {
        return vec![];
    };
    unmark(list);
    let names = protected(before);
    if names.is_empty() {
        return vec![];
    }
    let written = after.clone();
    // A protected section exists once: copies of it elsewhere (another column, the top level) are dropped.
    let locked = |b: &Value| covers(before, id(b));
    let top = sections(before);
    let mut blocks = sections(after).to_vec();
    blocks.retain(|b| !locked(b) || top.iter().any(|t| id(t) == id(b)));
    for block in &mut blocks {
        let cells = block.get_mut("cells").and_then(Value::as_array_mut);
        for cell in cells.into_iter().flatten() {
            if let Some(list) = cell.get_mut("blocks").and_then(Value::as_array_mut) {
                list.retain(|b| !locked(b));
            }
        }
    }
    after["content"]["blocks"] = Value::Array(place(top, &blocks, pinned, &restore_section));
    names
        .into_iter()
        .filter(|name| {
            located(&written, name).as_ref() != located(after, name).map(unmarked).as_ref()
        })
        .map(str::to_string)
        .collect()
}
/// The comparison ignores the mark itself, which machine output never carries.
fn unmarked((parent, index, mut block): (Value, usize, Value)) -> (Value, usize, Value) {
    unmark(&mut block);
    (parent, index, block)
}

/// What of a pinned section must stay: all of a protected one; of a grid around protected sections its own
/// settings, the columns that hold them and the protected sections themselves.
fn frame(block: &Value) -> Value {
    let mut frame = block.clone();
    if !marked(block) {
        let cells = list(block, "cells").iter().filter(|c| pinned_cell(c));
        frame["cells"] = cells
            .map(|cell| {
                let mut cell = cell.clone();
                cell["blocks"] = list(&cell, "blocks")
                    .iter()
                    .filter(|b| marked(b))
                    .cloned()
                    .collect();
                cell
            })
            .collect();
    }
    frame
}
/// Whether a machine-written command may apply: `after` is the page with the command already applied. A
/// refusal names the protected section. Sections around it stay editable; nothing goes above a protected opening.
pub(crate) fn admits(
    before: &Value,
    command: &Command,
    after: &Value,
) -> std::result::Result<(), Refusal> {
    let target = command.target();
    let refused = |block: &Value| {
        let name = if covers(before, &target) {
            &target
        } else {
            inner(block)
                .find(|b| marked(b))
                .filter(|_| !marked(block))
                .map_or(id(block), id)
        };
        Err(Refusal {
            code: "protectedSection",
            field: name.to_string(),
        })
    };
    let moving = matches!(command, Command::MoveSection { .. });
    if matches!(command, Command::SetProtected { .. }) || (moving && covers(before, &target)) {
        return refused(&json!({ "id": target }));
    }
    for block in sections(before).iter().filter(|b| pinned(b)) {
        let now = sections(after).iter().find(|b| id(b) == id(block));
        if (moving && id(block) == target) || now.map(frame) != Some(frame(block)) {
            return refused(block);
        }
    }
    let opening = sections(before).iter().take_while(|b| pinned(b));
    if let Some((block, _)) = opening
        .zip(sections(after))
        .find(|(was, now)| id(was) != id(now))
    {
        return refused(block);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands;

    fn text(id: &str, value: &str) -> Value {
        json!({"id":id,"kind":"text","text":{"en-GB":value}})
    }
    fn locked(id: &str, value: &str) -> Value {
        json!({"id":id,"kind":"text","text":{"en-GB":value},"protected":true})
    }
    fn page(blocks: Vec<Value>) -> Value {
        json!({"slug":"home","content":{"blocks":blocks},"theme":{}})
    }
    fn order(page: &Value) -> Vec<&str> {
        sections(page).iter().map(id).collect()
    }

    #[test]
    fn a_rewritten_page_keeps_protected_sections_word_for_word_and_in_place() {
        let before = page(vec![
            locked("hero", "By hand"),
            text("a", "A"),
            locked("story", "Our story"),
            text("b", "B"),
            locked("legal", "Note"),
        ]);
        // Changed, moved and dropped: every protected section returns, everything else is the new page.
        let mut after = page(vec![
            text("new", "New"),
            text("story", "Rewritten"),
            text("hero", "Rewritten"),
            text("a", "A2"),
            text("more", "More"),
        ]);
        assert_eq!(keep(&before, &mut after), ["hero", "story", "legal"]);
        assert_eq!(
            order(&after),
            ["hero", "new", "story", "a", "more", "legal"]
        );
        for name in ["hero", "story", "legal"] {
            assert_eq!(
                located(&after, name).unwrap().2,
                located(&before, name).unwrap().2
            );
        }
        assert_eq!(after["content"]["blocks"][3]["text"]["en-GB"], "A2");
        // A page that already respects them is not reported, and restoring twice changes nothing.
        let settled = after.clone();
        assert!(keep(&before, &mut after).is_empty());
        assert_eq!(after, settled);
        // An empty rewrite still leaves the protected sections, in order.
        let mut empty = page(vec![]);
        keep(&before, &mut empty);
        assert_eq!(order(&empty), ["hero", "story", "legal"]);
    }

    #[test]
    fn a_machine_neither_sets_nor_lifts_protection() {
        let before = page(vec![locked("hero", "By hand"), text("a", "A")]);
        let mut after = page(vec![text("hero", "By hand"), locked("a", "A")]);
        assert!(
            keep(&before, &mut after).is_empty(),
            "same words, same place"
        );
        assert_eq!(protected(&after), ["hero"]);
    }

    #[test]
    fn sections_of_the_new_page_stay_exactly_as_written_and_malformed_output_is_left_to_the_validator()
     {
        let before = page(vec![locked("hero", "By hand"), text("a", "A")]);
        let mut after = page(vec![text("new", "New"), text("a", "A2")]);
        keep(&before, &mut after);
        assert_eq!(
            after,
            page(vec![
                locked("hero", "By hand"),
                text("new", "New"),
                text("a", "A2")
            ])
        );
        for broken in [
            json!("page"),
            json!(7),
            json!({}),
            json!({"content":"text"}),
            json!({"content":{"blocks":"text"}}),
        ] {
            let mut after = broken.clone();
            assert!(keep(&before, &mut after).is_empty(), "{broken}");
            assert_eq!(after, broken);
        }
        let mut odd = page(vec![
            json!("text"),
            json!(3),
            json!({"id":"g","cells":["x",{"blocks":7}]}),
        ]);
        keep(&before, &mut odd);
        assert_eq!(odd["content"]["blocks"][0], locked("hero", "By hand"));
    }

    fn grid(style: &str, cells: Value) -> Value {
        json!({"id":"pair","kind":"columns","text":{"en-GB":style},"cells":cells})
    }

    #[test]
    fn a_protected_section_keeps_its_column_while_its_neighbours_change() {
        let before = page(vec![
            text("a", "A"),
            grid(
                "Shell",
                json!([
                {"id":"left","span":{"base":2},"blocks":[text("x","X"),locked("story","Our story")]},
                {"id":"right","blocks":[text("y","Y")]}]),
            ),
        ]);
        let mut after = page(vec![
            text("story", "Moved to the top"),
            grid(
                "Hidden",
                json!([
                {"id":"right","blocks":[text("y","Y2")]},
                {"id":"left","span":{"base":6},"blocks":[text("x","X2")]}]),
            ),
            text("a", "A2"),
        ]);
        assert_eq!(keep(&before, &mut after), ["story"]);
        assert_eq!(
            order(&after),
            ["a", "pair"],
            "the page's closing grid closes it again"
        );
        let pair = &after["content"]["blocks"][1];
        assert_eq!(pair["text"]["en-GB"], "Shell");
        assert_eq!(pair["cells"][0]["id"], "left");
        assert_eq!(pair["cells"][0]["span"]["base"], 2);
        assert_eq!(
            pair["cells"][0]["blocks"],
            json!([text("x", "X2"), locked("story", "Our story")])
        );
        assert_eq!(pair["cells"][1]["blocks"][0]["text"]["en-GB"], "Y2");
        // Without the grid in the new page it stays with the protected section only.
        let mut gone = page(vec![text("a", "A")]);
        assert_eq!(keep(&before, &mut gone), ["story"]);
        assert_eq!(order(&gone), ["a", "pair"]);
        assert_eq!(
            gone["content"]["blocks"][1]["cells"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn typed_commands_change_the_page_around_a_protected_section_only() {
        let mut grid = grid(
            "Grid",
            json!([{"id":"left","blocks":[locked("note","N"),text("z","Z")]}]),
        );
        let before = page(vec![
            locked("hero", "By hand"),
            text("a", "A"),
            locked("story", "S"),
            grid.take(),
        ]);
        let run = |command: Value| {
            let command = commands::parse(&command).unwrap();
            let mut after = before.clone();
            commands::apply(&mut after, &command, None).unwrap();
            admits(&before, &command, &after).map_err(|r| (r.code, r.field))
        };
        let refused = |name: &str| Err(("protectedSection", name.to_string()));
        for (command, name) in [
            (
                json!({"op":"setText","target":"hero","language":"en-GB","value":"New"}),
                "hero",
            ),
            (
                json!({"op":"setStyle","target":"hero","breakpoint":"mobile","style":{"hidden":true}}),
                "hero",
            ),
            (json!({"op":"removeSection","target":"story"}), "story"),
            (json!({"op":"moveSection","target":"story","to":1}), "story"),
            (
                json!({"op":"insertSection","at":0,"block":text("top","T")}),
                "hero",
            ),
            (json!({"op":"moveSection","target":"a","to":0}), "hero"),
            (
                json!({"op":"nestSections","block":{"id":"g","kind":"columns","text":{}},"cells":[{"id":"c","members":["story"]}]}),
                "story",
            ),
            (
                json!({"op":"setProtected","target":"hero","protected":false}),
                "hero",
            ),
            (
                json!({"op":"setProtected","target":"a","protected":true}),
                "a",
            ),
            // The grid around a protected section: its own settings, its column width, its place.
            (
                json!({"op":"setStyle","target":"pair","breakpoint":"base","style":{"hidden":true}}),
                "note",
            ),
            (
                json!({"op":"setCellSpan","target":"pair","cell":"left","breakpoint":"base","span":1}),
                "note",
            ),
            (json!({"op":"moveSection","target":"pair","to":1}), "note"),
            (json!({"op":"unnestSection","target":"pair"}), "note"),
            (json!({"op":"removeSection","target":"pair"}), "note"),
            (
                json!({"op":"moveSection","target":"note","to":1,"parent":{"section":"pair","cell":"left"}}),
                "note",
            ),
        ] {
            assert_eq!(run(command.clone()), refused(name), "{command}");
        }
        for command in [
            json!({"op":"setText","target":"a","language":"en-GB","value":"New"}),
            json!({"op":"removeSection","target":"a"}),
            json!({"op":"insertSection","at":1,"block":text("usp","U")}),
            json!({"op":"insertSection","at":4,"block":text("end","E")}),
            json!({"op":"duplicateSection","target":"hero","id":"hero_2"}),
            json!({"op":"setText","target":"z","language":"en-GB","value":"New"}),
            json!({"op":"setTheme","token":"accent","value":"#112233"}),
        ] {
            assert_eq!(run(command.clone()), Ok(()), "{command}");
        }
    }
}
