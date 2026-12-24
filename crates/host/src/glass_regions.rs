//! Regions of Glass sources a rebuild must respect: `locked` ones are protected, `manual` ones were edited by a person, `editable` ones may be generated again.
//!
//! A region stands between two marker lines, `@veyndo:<kind>:start:<id>` and `@veyndo:<kind>:end:<id>`, in the
//! comment form of its file: `//` and `/* */` in TypeScript, `{/* */}` in JSX, `<!-- -->` in HTML.
use crate::Check;
use crate::glass::{LockedRegionEntry, sha256_bytes};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Source of a standard experience page; its regions reach the served document unchanged.
pub const PAGE: &str = "src/index.html";
/// The document the shop serves.
pub const DOCUMENT: &str = "dist/index.html";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RegionKind {
    /// Artifacts of earlier releases stored locked regions without naming the kind.
    #[default]
    Locked,
    Manual,
    Editable,
}

impl RegionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Locked => "locked",
            Self::Manual => "manual",
            Self::Editable => "editable",
        }
    }
}

const KINDS: [RegionKind; 3] = [RegionKind::Locked, RegionKind::Manual, RegionKind::Editable];

/// One region as found in a file, with the byte ranges a replacement touches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub id: String,
    pub kind: RegionKind,
    pub content: String,
    start_kind: Range<usize>,
    body: Range<usize>,
    end_kind: Range<usize>,
}

/// The id behind a marker: everything up to the end of the comment.
fn marker_id(rest: &str) -> &str {
    rest.split(|c: char| c.is_whitespace() || c == '*' || c == '}')
        .next()
        .unwrap_or("")
        .trim_end_matches("-->")
}

/// Every region of one file, in order. Unclosed, nested and repeated regions are errors.
pub fn regions_of(file: &str, body: &str) -> Check<Vec<Region>> {
    let mut found: Vec<Region> = Vec::new();
    let mut open: Option<(String, RegionKind, Range<usize>, usize)> = None;
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        let line_start = offset;
        offset += line.len();
        let Some(at) = line.find("@veyndo:") else {
            continue;
        };
        let rest = &line[at + "@veyndo:".len()..];
        let Some(kind) = KINDS
            .into_iter()
            .find(|k| rest.starts_with(k.as_str()) && rest[k.as_str().len()..].starts_with(':'))
        else {
            continue;
        };
        let kind_at = line_start + at + "@veyndo:".len();
        let kind_range = kind_at..kind_at + kind.as_str().len();
        let rest = &rest[kind.as_str().len() + 1..];
        if let Some(id) = rest.strip_prefix("start:").map(marker_id) {
            if id.is_empty() || !line.ends_with('\n') {
                return Err(format!("{file}: malformed region marker"));
            }
            if open.is_some() || found.iter().any(|r| r.id == id) {
                return Err(format!("{file}: region '{id}' is nested or repeated"));
            }
            open = Some((id.to_string(), kind, kind_range, offset));
        } else if let Some(id) = rest.strip_prefix("end:").map(marker_id) {
            let Some((opened, opened_kind, start_kind, start)) = open.take() else {
                return Err(format!("{file}: region '{id}' ends without a start"));
            };
            if opened != id || opened_kind != kind {
                return Err(format!("{file}: region '{opened}' has no matching end"));
            }
            found.push(Region {
                id: opened,
                kind,
                content: body[start..line_start].to_string(),
                start_kind,
                body: start..line_start,
                end_kind: kind_range,
            });
        }
    }
    match open {
        Some((id, ..)) => Err(format!("{file}: region '{id}' has no matching end")),
        None => Ok(found),
    }
}

fn entry(file: &str, region: &Region) -> (String, LockedRegionEntry) {
    let key = format!("{file}::{}", region.id);
    (
        key.clone(),
        LockedRegionEntry {
            id: key,
            sha256: sha256_bytes(region.content.as_bytes()),
            content: region.content.clone(),
            kind: region.kind,
        },
    )
}

/// The locked and manual regions of all files, keyed `file::id`.
pub fn protected_regions(
    sources: &BTreeMap<String, String>,
) -> Check<BTreeMap<String, LockedRegionEntry>> {
    let mut out = BTreeMap::new();
    for (file, body) in sources {
        for region in regions_of(file, body)? {
            if region.kind != RegionKind::Editable {
                out.extend([entry(file, &region)]);
            }
        }
    }
    Ok(out)
}

/// The region name without its file.
pub fn region_id(key: &str) -> &str {
    key.rsplit_once("::").map_or(key, |(_, id)| id)
}

fn is_markup(file: &str) -> bool {
    file.ends_with(".html")
}

/// JSX and HTML name the class attribute differently; everything else is carried over verbatim.
fn convert(content: &str, from: &str, to: &str) -> String {
    match (is_markup(from), is_markup(to)) {
        (false, true) => content.replace("className=", "class="),
        (true, false) if to.ends_with("x") => content.replace(" class=", " className="),
        _ => content.to_string(),
    }
}

/// Replaces one region and sets its kind, in the marker lines too.
pub fn replace_region(
    sources: &mut BTreeMap<String, String>,
    file: &str,
    id: &str,
    content: &str,
    kind: RegionKind,
) -> Check<()> {
    if content.contains("@veyndo:") || content.contains("<!--vy:") {
        return Err(format!("region '{id}' may not contain build markers"));
    }
    let body = sources
        .get(file)
        .ok_or_else(|| format!("unknown target file '{file}'"))?;
    let region = regions_of(file, body)?
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| format!("region '{id}' does not exist in '{file}'"))?;
    let newline = if content.is_empty() || content.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let next = [
        &body[..region.start_kind.start],
        kind.as_str(),
        &body[region.start_kind.end..region.body.start],
        content,
        newline,
        &body[region.body.end..region.end_kind.start],
        kind.as_str(),
        &body[region.end_kind.end..],
    ]
    .concat();
    sources.insert(file.to_string(), next);
    Ok(())
}

/// The tagline earlier releases generated inside a locked region; nobody wrote it, so nobody protects it.
fn is_generated_default(entry: &LockedRegionEntry) -> bool {
    entry
        .content
        .trim_start()
        .starts_with("<p className=\"vy-tagline\" data-locked-region=\"brandHero\">")
}

/// Drops duplicates of a region (source page and served document) and generated defaults of earlier releases.
pub fn carried_regions(
    regions: &BTreeMap<String, LockedRegionEntry>,
) -> BTreeMap<String, LockedRegionEntry> {
    let mut seen = BTreeSet::new();
    regions
        .iter()
        .rev()
        .filter(|(key, entry)| {
            entry.kind != RegionKind::Editable
                && !is_generated_default(entry)
                && !key.starts_with("dist/")
                && seen.insert(region_id(key).to_string())
        })
        .map(|(key, entry)| (key.clone(), entry.clone()))
        .collect()
}

/// Names of the locked regions of the live page that `next` lacks, writes differently or no longer locks.
///
/// A region keeps its lock in another file, too, written the way `carry_regions` writes it there.
pub fn lost_locks(
    live: &BTreeMap<String, LockedRegionEntry>,
    next: &BTreeMap<String, LockedRegionEntry>,
) -> Vec<String> {
    /// Sources end every region with a line break, a request may leave it out.
    fn text(content: &str) -> &str {
        content.strip_suffix('\n').unwrap_or(content)
    }
    let place = |key: &str| {
        let (file, id) = key.rsplit_once("::").unwrap_or((PAGE, key));
        (file.to_string(), id.to_string())
    };
    let kept = |(from, id): &(String, String), old: &LockedRegionEntry| {
        next.iter().any(|(key, new)| {
            let (to, name) = place(key);
            name == *id
                && new.kind == RegionKind::Locked
                && !to.starts_with("dist/")
                && text(&new.content) == text(&convert(&old.content, from, &to))
        })
    };
    carried_regions(live)
        .iter()
        .filter(|(_, old)| old.kind == RegionKind::Locked)
        .map(|(key, old)| (place(key), old))
        .filter(|(at, old)| !kept(at, old))
        .map(|((_, id), _)| id)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Puts protected regions of an earlier artifact into freshly generated sources. A region without a place is an error.
///
/// Only markup may move to another file: program code of a custom frontend would become text on a generated page.
pub fn carry_regions(
    sources: &mut BTreeMap<String, String>,
    regions: &BTreeMap<String, LockedRegionEntry>,
) -> Check<()> {
    for (key, wanted) in carried_regions(regions) {
        let (from, id) = key.rsplit_once("::").unwrap_or((PAGE, key.as_str()));
        let movable = wanted.content.trim_start().starts_with('<');
        let mut place = None;
        for (file, body) in sources.iter().filter(|(file, _)| *file == from || movable) {
            if regions_of(file, body)?.iter().any(|r| r.id == id) {
                place = Some(file.clone());
                if file == from {
                    break;
                }
            }
        }
        let Some(file) = place else {
            return Err(format!(
                "the {} region '{id}' of the active experience has no place in this build; keep its markers or release it with releaseRegions",
                wanted.kind.as_str()
            ));
        };
        let content = convert(&wanted.content, from, &file);
        replace_region(sources, &file, id, &content, wanted.kind)?;
    }
    Ok(())
}

/// Locked entries for contents a caller names directly, as `region` or `file::region`.
pub fn locked_entries(overrides: &BTreeMap<String, String>) -> BTreeMap<String, LockedRegionEntry> {
    overrides
        .iter()
        .map(|(key, content)| {
            let key = if key.contains("::") {
                key.clone()
            } else {
                format!("{PAGE}::{key}")
            };
            let entry = LockedRegionEntry {
                id: key.clone(),
                sha256: sha256_bytes(content.as_bytes()),
                content: content.clone(),
                kind: RegionKind::Locked,
            };
            (key, entry)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{
        RegionKind, carried_regions, carry_regions, locked_entries, lost_locks, protected_regions,
        regions_of, replace_region,
    };
    use std::collections::BTreeMap;

    fn page(kind: &str, content: &str) -> String {
        format!(
            "<main>\n<!-- @veyndo:{kind}:start:brandHero -->\n{content}\n<!-- @veyndo:{kind}:end:brandHero -->\n</main>\n"
        )
    }

    #[test]
    fn every_comment_form_marks_a_region() {
        for (file, open, close) in [
            ("a.tsx", "{/* ", " */}"),
            ("a.html", "<!-- ", " -->"),
            ("a.ts", "// ", ""),
            ("a.css", "/* ", " */"),
            ("b.html", "<!--", "-->"),
        ] {
            let body = format!(
                "x\n{open}@veyndo:locked:start:hero{close}\nkeep\n{open}@veyndo:locked:end:hero{close}\ny\n"
            );
            let found = regions_of(file, &body).unwrap();
            assert_eq!(found.len(), 1, "{file}");
            assert_eq!(
                (found[0].id.as_str(), found[0].content.as_str()),
                ("hero", "keep\n")
            );
        }
    }

    #[test]
    fn broken_or_smuggled_markers_are_refused() {
        for body in [
            "// @veyndo:locked:start:a\nx\n",
            "// @veyndo:locked:end:a\n",
            "// @veyndo:locked:start:a\n// @veyndo:manual:end:a\n",
            "// @veyndo:locked:start:a\n// @veyndo:locked:start:b\n// @veyndo:locked:end:b\n",
        ] {
            assert!(regions_of("a.ts", body).is_err(), "{body}");
        }
        let mut sources = BTreeMap::from([("src/index.html".into(), page("editable", "old"))]);
        let smuggled = "<b>x</b>\n<!-- @veyndo:locked:end:brandHero -->";
        assert!(
            replace_region(
                &mut sources,
                "src/index.html",
                "brandHero",
                smuggled,
                RegionKind::Locked
            )
            .is_err()
        );
    }

    #[test]
    fn protected_content_moves_into_a_new_page_with_its_kind() {
        let old = BTreeMap::from([
            ("src/index.html".to_string(), page("manual", "<b>Mine</b>")),
            ("dist/index.html".to_string(), page("manual", "<b>Mine</b>")),
        ]);
        let kept = protected_regions(&old).unwrap();
        assert_eq!(kept.len(), 2);
        assert_eq!(carried_regions(&kept).len(), 1);
        let mut fresh =
            BTreeMap::from([("src/index.html".to_string(), page("editable", "generated"))]);
        carry_regions(&mut fresh, &kept).unwrap();
        assert_eq!(fresh["src/index.html"], page("manual", "<b>Mine</b>"));

        let code = locked_entries(&BTreeMap::from([(
            "src/App.tsx::brandHero".to_string(),
            "const title = 1;\n".to_string(),
        )]));
        assert!(carry_regions(&mut fresh, &code).is_err());

        let mut without = BTreeMap::from([("src/index.html".to_string(), "<main></main>".into())]);
        let refused = carry_regions(&mut without, &kept).unwrap_err();
        assert!(refused.contains("has no place"), "{refused}");
    }

    #[test]
    fn a_lock_is_kept_only_by_the_same_locked_content() {
        let of = |file: &str, body: String| {
            protected_regions(&BTreeMap::from([(file.to_string(), body)])).unwrap()
        };
        let hero = "<b class=\"mine\">Since 1904</b>";
        let live = of("src/index.html", page("locked", hero));
        let lost = ["brandHero".to_string()];
        assert_eq!(lost_locks(&live, &live), [""; 0]);
        for next in [
            BTreeMap::new(),
            of("src/index.html", page("editable", hero)),
            // The content alone is no lock: the next build could change it.
            of("src/index.html", page("manual", hero)),
            of("src/index.html", page("locked", "<b>Other</b>")),
            // Only the source of a page is protected, so a document alone keeps nothing.
            of("dist/index.html", page("locked", hero)),
        ] {
            assert_eq!(lost_locks(&live, &next), lost, "{next:?}");
        }
        // What nobody locked may change, and a page may lock more than the one before it.
        let manual = of("src/index.html", page("manual", hero));
        assert_eq!(lost_locks(&manual, &BTreeMap::new()), [""; 0]);
        assert_eq!(lost_locks(&BTreeMap::new(), &live), [""; 0]);
    }

    #[test]
    fn a_lock_moves_to_another_file_the_way_a_build_carries_it() {
        let source = "{/* @veyndo:locked:start:brandHero */}\n<b className=\"mine\">Since 1904</b>\n{/* @veyndo:locked:end:brandHero */}\n";
        let written = BTreeMap::from([("src/App.tsx".to_string(), source.to_string())]);
        let written = protected_regions(&written).unwrap();
        let mut generated = BTreeMap::from([("src/index.html".to_string(), page("editable", "x"))]);
        carry_regions(&mut generated, &written).unwrap();
        let generated = protected_regions(&generated).unwrap();
        assert_eq!(lost_locks(&written, &generated), [""; 0]);
        assert_eq!(lost_locks(&generated, &written), [""; 0]);
        // A request names the content without the line break the source ends it with.
        let named = locked_entries(&BTreeMap::from([(
            "brandHero".to_string(),
            "<b class=\"mine\">Since 1904</b>".to_string(),
        )]));
        assert_eq!(lost_locks(&generated, &named), [""; 0]);
    }

    #[test]
    fn regions_of_earlier_releases_are_read_and_their_generated_tagline_is_not_protected() {
        let written = locked_entries(&BTreeMap::from([(
            "src/App.tsx::brandHero".to_string(),
            "<div className=\"mine\">Hand made</div>".to_string(),
        )]));
        let mut fresh = BTreeMap::from([("src/index.html".to_string(), page("editable", "x"))]);
        carry_regions(&mut fresh, &written).unwrap();
        assert_eq!(
            fresh["src/index.html"],
            page("locked", "<div class=\"mine\">Hand made</div>")
        );
        let generated = locked_entries(&BTreeMap::from([(
            "src/App.tsx::brandHero".to_string(),
            "          <p className=\"vy-tagline\" data-locked-region=\"brandHero\">A · B</p>\n"
                .to_string(),
        )]));
        assert!(carried_regions(&generated).is_empty());
    }
}
