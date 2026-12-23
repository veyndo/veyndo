//! What stands inside the envelope: a manifest, then table by table every row of the shop. Each row carries the hash of all rows before it, so a row that was changed, left out or put elsewhere is named by its table and its place.
use super::envelope::hex;
use crate::store::move_rows::{Access, Owed};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use veyndo_core::{Result, bad};

/// What the archive says about itself before the first row.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Manifest {
    pub shop: String,
    #[serde(rename = "move")]
    pub id: String,
    pub name: String,
    /// The status the shop had before it began to move, and gets back when it opens.
    pub status: String,
    /// The migrations of the source with their checksums.
    pub schema: Vec<String>,
    pub languages: Vec<String>,
    /// The tables in the order they stand in the archive.
    pub tables: Vec<String>,
    /// What the shop owes and holds.
    pub statement: Vec<Owed>,
    /// Accounts, secrets, keys and people that stay behind.
    pub access: Vec<Access>,
    /// What the history of the kernel rebuilds.
    pub replay: serde_json::Value,
    /// What the target answers the source with, and what the source then opens it with.
    pub arrival_code: String,
    pub opening_digest: String,
}

/// The running hash over the rows of one table.
pub(super) struct Chain {
    state: [u8; 32],
    pub rows: u64,
}

impl Chain {
    pub(super) fn new(table: &str) -> Self {
        Self {
            state: Sha256::digest(table.as_bytes()).into(),
            rows: 0,
        }
    }
    pub(super) fn add(&mut self, content: &str) -> String {
        self.state = Sha256::new_with_prefix(self.state)
            .chain_update(content.as_bytes())
            .finalize()
            .into();
        self.rows += 1;
        self.digest()
    }
    pub(super) fn digest(&self) -> String {
        hex(&self.state)
    }
}

pub(super) fn manifest_line(manifest: &Manifest) -> Result<String> {
    Ok(format!(
        "M {}\n",
        serde_json::to_string(manifest).map_err(|e| bad(e.to_string()))?
    ))
}
pub(super) fn table_line(table: &str) -> String {
    format!("T {table}\n")
}
/// JSON text contains no tab and no line break of its own, so both can separate.
pub(super) fn row_line(chain: &mut Chain, numbers: &str, content: &str) -> String {
    format!("R {}\t{numbers}\t{content}\n", chain.add(content))
}
pub(super) fn table_end(chain: &Chain) -> String {
    format!("E {} {}\n", chain.rows, chain.digest())
}
pub(super) const END: &str = "Z\n";

/// One thing read out of the archive.
pub(super) enum Entry {
    Manifest(Box<Manifest>),
    Begins(String),
    Row {
        numbers: String,
        content: String,
    },
    /// The end of a table, with the number of its rows and their digest.
    Ends {
        rows: u64,
        digest: String,
    },
}

/// Reads the archive line by line and refuses the first line that does not fit.
#[derive(Default)]
pub(super) struct Reader {
    waiting: Vec<u8>,
    tables: Option<Vec<String>>,
    place: usize,
    open: Option<(String, Chain)>,
    finished: bool,
}

impl Reader {
    /// Takes the next plain text and gives what it completes.
    pub(super) fn push(&mut self, text: &[u8]) -> Result<Vec<Entry>> {
        let searched = self.waiting.len();
        self.waiting.extend_from_slice(text);
        let mut entries = Vec::new();
        let mut start = 0;
        let waiting = std::mem::take(&mut self.waiting);
        while let Some(end) = waiting[start.max(searched)..]
            .iter()
            .position(|b| *b == b'\n')
            .map(|i| i + start.max(searched))
        {
            let line = std::str::from_utf8(&waiting[start..end])
                .map_err(|_| bad("The archive holds a line that is no text"))?;
            entries.extend(self.line(line)?);
            start = end + 1;
        }
        self.waiting = waiting[start..].to_vec();
        Ok(entries)
    }

    pub(super) fn finish(&self) -> Result<()> {
        if self.finished && self.waiting.is_empty() {
            return Ok(());
        }
        Err(bad(match &self.open {
            Some((table, chain)) => format!(
                "The archive ends inside the table {table}, after row {}",
                chain.rows
            ),
            None => "The archive ends before its last table".into(),
        }))
    }

    fn line(&mut self, line: &str) -> Result<Option<Entry>> {
        if self.finished {
            return Err(bad("The archive goes on after its last table"));
        }
        let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
        match (kind, &mut self.tables, &mut self.open) {
            ("M", tables @ None, None) => {
                let manifest: Manifest = serde_json::from_str(rest)
                    .map_err(|e| bad(format!("The manifest cannot be read: {e}")))?;
                *tables = Some(manifest.tables.clone());
                Ok(Some(Entry::Manifest(Box::new(manifest))))
            }
            ("T", Some(tables), open @ None) => {
                if tables.get(self.place).map(String::as_str) != Some(rest) {
                    return Err(bad(match tables.get(self.place) {
                        Some(expected) => format!("The table {expected} is missing in the archive"),
                        None => format!("The archive holds a table it does not name: {rest}"),
                    }));
                }
                self.place += 1;
                *open = Some((rest.to_owned(), Chain::new(rest)));
                Ok(Some(Entry::Begins(rest.to_owned())))
            }
            ("R", Some(_), Some((table, chain))) => {
                let mut parts = rest.splitn(3, '\t');
                let (Some(hash), Some(numbers), Some(content)) =
                    (parts.next(), parts.next(), parts.next())
                else {
                    return Err(bad(format!(
                        "Row {} of {table} cannot be read",
                        chain.rows + 1
                    )));
                };
                if chain.add(content) != hash {
                    return Err(bad(format!(
                        "The archive does not hold what left the source: row {} of {table} was changed or a row before it is missing. The row is {}",
                        chain.rows,
                        shown(content)
                    )));
                }
                Ok(Some(Entry::Row {
                    numbers: numbers.to_owned(),
                    content: content.to_owned(),
                }))
            }
            ("E", Some(_), open @ Some(_)) => {
                let Some((table, chain)) = open.take() else {
                    return Err(bad("The archive cannot be read"));
                };
                if rest != format!("{} {}", chain.rows, chain.digest()) {
                    return Err(bad(format!(
                        "The archive does not hold what left the source: the last rows of {table} are missing or were changed after row {}",
                        chain.rows
                    )));
                }
                Ok(Some(Entry::Ends {
                    rows: chain.rows,
                    digest: chain.digest(),
                }))
            }
            ("Z", Some(tables), None) => {
                if let Some(missing) = tables.get(self.place) {
                    return Err(bad(format!(
                        "The table {missing} is missing in the archive"
                    )));
                }
                self.finished = true;
                Ok(None)
            }
            _ => Err(bad(match &self.open {
                Some((table, chain)) => format!(
                    "The archive cannot be read in the table {table} after row {}",
                    chain.rows
                ),
                None => "The archive cannot be read between two tables".into(),
            })),
        }
    }
}

/// The names a row is known by, for a message: its identifiers, never its content.
pub(super) fn shown(content: &str) -> String {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(content) else {
        return "not readable".into();
    };
    let row = value.get("row").unwrap_or(&value);
    let names: Vec<String> = ["id", "agreement_id", "order_id", "product_id", "key", "seq"]
        .iter()
        .filter_map(|name| {
            row.get(name)
                .filter(|v| v.is_string() || v.is_number())
                .map(|v| {
                    format!(
                        "{name}={}",
                        v.as_str().map_or_else(|| v.to_string(), str::to_owned)
                    )
                })
        })
        .take(3)
        .collect();
    if names.is_empty() {
        "without an identifier".into()
    } else {
        names.join(", ")
    }
}

/// The first difference between what the source owed and what has arrived, named.
pub(super) fn difference(left: &[Owed], arrived: &[Owed]) -> Option<String> {
    let key = |o: &Owed| (o.section.clone(), o.item.clone());
    let here: std::collections::BTreeMap<_, _> =
        arrived.iter().map(|o| (key(o), &o.value)).collect();
    let there: std::collections::BTreeMap<_, _> = left.iter().map(|o| (key(o), &o.value)).collect();
    for (name, value) in &there {
        match here.get(name) {
            None => return Some(format!("{} {} is missing", name.0, name.1)),
            Some(found) if found != value => {
                return Some(format!("{} {} is {found}, not {value}", name.0, name.1));
            }
            Some(_) => {}
        }
    }
    here.keys()
        .find(|name| !there.contains_key(*name))
        .map(|name| {
            format!(
                "{} {} is not in the statement of the source",
                name.0, name.1
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(tables: &[&str]) -> Manifest {
        Manifest {
            shop: "s".into(),
            id: "m".into(),
            name: "Shop".into(),
            status: "active".into(),
            schema: Vec::new(),
            languages: Vec::new(),
            tables: tables.iter().map(|t| (*t).into()).collect(),
            statement: Vec::new(),
            access: Vec::new(),
            replay: serde_json::Value::Null,
            arrival_code: String::new(),
            opening_digest: String::new(),
        }
    }

    fn lines() -> Vec<String> {
        let mut out = vec![manifest_line(&manifest(&["a", "b"])).unwrap()];
        out.push(table_line("a"));
        let mut chain = Chain::new("a");
        for id in 1..=3 {
            out.push(row_line(
                &mut chain,
                "{}",
                &format!(r#"{{"row": {{"id": "r{id}"}}}}"#),
            ));
        }
        out.push(table_end(&chain));
        out.push(table_line("b"));
        out.push(table_end(&Chain::new("b")));
        out.push(END.into());
        out
    }

    fn read(lines: &[String]) -> Result<usize> {
        let text = lines.concat().into_bytes();
        let mut reader = Reader::default();
        let mut rows = 0;
        for part in text.chunks(7) {
            rows += reader
                .push(part)?
                .iter()
                .filter(|e| matches!(e, Entry::Row { .. }))
                .count();
        }
        reader.finish()?;
        Ok(rows)
    }

    #[test]
    fn an_archive_reads_back_row_by_row() {
        assert_eq!(read(&lines()).unwrap(), 3);
    }

    #[test]
    fn a_missing_changed_or_swapped_row_is_named_by_table_and_place() {
        let mut missing = lines();
        missing.remove(3);
        let refused = read(&missing).unwrap_err().1;
        assert!(refused.contains("row 2 of a"), "{refused}");
        assert!(refused.contains("id=r3"), "{refused}");
        let mut last = lines();
        last.remove(4);
        assert!(read(&last).unwrap_err().1.contains("last rows of a"));
        let mut changed = lines();
        changed[2] = changed[2].replace("r1", "r9");
        assert!(read(&changed).unwrap_err().1.contains("row 1 of a"));
        let mut table = lines();
        table.drain(6..8);
        assert!(read(&table).unwrap_err().1.contains("table b is missing"));
        assert!(
            read(&lines()[..4])
                .unwrap_err()
                .1
                .contains("ends inside the table a, after row 2")
        );
    }

    #[test]
    fn the_first_difference_of_two_statements_is_named() {
        let owed = |item: &str, value: &str| Owed {
            section: "obligation".into(),
            item: item.into(),
            value: value.into(),
        };
        let left = [owed("a", "1"), owed("b", "2")];
        assert!(difference(&left, &left).is_none());
        assert_eq!(
            difference(&left, &left[..1]).unwrap(),
            "obligation b is missing"
        );
        assert_eq!(
            difference(&left, &[owed("a", "3"), owed("b", "2")]).unwrap(),
            "obligation a is 3, not 1"
        );
        assert!(
            difference(&left[..1], &left)
                .unwrap()
                .contains("not in the statement")
        );
    }
}
