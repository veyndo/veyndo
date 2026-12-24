//! A business as files that a Git repository can hold: one head that names every unit with its digest, one file per unit
//! and the signature of the publisher. A package has exactly one form. Whoever reads one writes it again and refuses any
//! difference, so the digest of the head covers every byte of every file. `docs/business-package.md` states the layout.
use crate::plan::digest;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The newest shape of a package; a change of its shape raises it. A package states the oldest shape that holds it, so an
/// installation that knows only that one still reads it.
pub const FORMAT: u32 = 2;
/// The shape in which an app is its definition alone. The next one holds the contract of an app beside it.
const PLAIN: u32 = 1;
/// The member of an app that is its contract.
pub const CONTRACT: &str = "contract";
/// The file that names all others.
pub const HEAD: &str = "business.json";
/// The file that says who published the head. It is no part of the digest.
pub const SIGNATURE: &str = "signature.json";
/// The most units of one package, as many as one release publishes.
pub const UNITS: usize = 2000;
/// The most bytes of all files together.
pub const BYTES: usize = 32 * 1024 * 1024;
/// Stands in a file for a text of several lines, one entry per line.
const LINES: &str = "$lines";
/// The kinds of units with the start of their keys and their folder. The longest start comes first.
const KINDS: [(&str, &str, &str); 11] = [
    ("page", "appdata:site_builder:pages:", "pages"),
    ("app", "app:", "apps"),
    ("flow", "flow:", "flows"),
    ("model", "model:", "models"),
    ("offer", "offer:", "offers"),
    ("pool", "pool:", "pools"),
    ("priceRule", "price-rule:", "price-rules"),
    ("product", "product:", "products"),
    ("promotion", "promotion:", "promotions"),
    ("rule", "rule:", "rules"),
    ("surface", "surface:", "surfaces"),
];

/// The files of a package by their path inside it.
pub type Files = BTreeMap<String, String>;

/// Something a business needs and does not bring: an app in exactly this version and digest, a capability in the range of
/// versions a model of the business accepts.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Needed {
    pub id: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Requires {
    pub capabilities: Vec<Needed>,
    pub apps: Vec<Needed>,
}

/// One unit as the head names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Unit {
    pub key: String,
    pub kind: String,
    pub digest: String,
    pub file: String,
}

/// What the business is, needs and consists of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Head {
    pub format: u32,
    /// Whoever signs it. The name and the version are the publisher's own; the next version of a business keeps both the
    /// publisher and the name.
    pub publisher: String,
    pub name: String,
    pub version: String,
    /// Title, description and licence.
    pub card: Value,
    /// The version and source commit of the server that packed it.
    pub software: Value,
    /// The main language of the shop it was packed in. Texts without a language are written in it.
    pub main_locale: String,
    /// The languages every translated text has.
    pub languages: Vec<String>,
    /// The currency all prices are stated in.
    pub currency: String,
    pub requires: Requires,
    /// The models on sale, each in one version.
    pub sells: Vec<Needed>,
    /// The values the receiving shop states itself, by name with their kind.
    pub inputs: BTreeMap<String, String>,
    pub units: Vec<Unit>,
}

/// Who published a head, for the people and programs that check it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Signature {
    pub publisher: String,
    pub key_id: String,
    pub digest: String,
    pub signature: String,
}

/// Why the files are no package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// A file the head names is not there, or there is no head.
    Missing,
    /// No head names this file.
    Unknown,
    /// The file is not written the one way a package is written.
    Layout,
    /// The content is not the one the head or the signature states.
    Digest,
    /// Signed by somebody else than the publisher the head names.
    Publisher,
    /// Another shape of packages than this software reads.
    Format,
    /// More files or bytes than one package may have.
    Size,
}
impl Fault {
    pub fn name(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Unknown => "unknown",
            Self::Layout => "layout",
            Self::Digest => "digest",
            Self::Publisher => "publisher",
            Self::Format => "format",
            Self::Size => "size",
        }
    }
}
/// A fault with the file it concerns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub fault: Fault,
    pub file: String,
}
fn problem(fault: Fault, file: &str) -> Problem {
    Problem {
        fault,
        file: file.to_owned(),
    }
}

/// A business with the values of its units.
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub head: Head,
    /// The value of every unit by key.
    pub units: BTreeMap<String, Value>,
}

/// Whether a package can be called this: publisher and name in small letters, digits, `-` and `_`, the version as
/// `1.0.0`.
pub fn named(publisher: &str, name: &str, version: &str) -> bool {
    let word = |text: &str| {
        let fits = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_');
        (1..=64).contains(&text.len())
            && text.as_bytes()[0].is_ascii_alphanumeric()
            && text.bytes().all(fits)
    };
    word(publisher) && word(name) && version.len() <= 64 && semver::Version::parse(version).is_ok()
}

/// The oldest shape that holds these units.
fn shape(units: &BTreeMap<String, Value>) -> u32 {
    let contracted = |(key, value): (&String, &Value)| {
        matches!(unit(key), Some(("app", _))) && value.get(CONTRACT).is_some()
    };
    if units.iter().any(contracted) {
        FORMAT
    } else {
        PLAIN
    }
}

/// The kind of a unit and what its key names; `None` for a unit that is no part of a package.
pub fn unit(key: &str) -> Option<(&'static str, &str)> {
    KINDS.iter().find_map(|(kind, start, _)| {
        let id = key.strip_prefix(start)?;
        (!id.is_empty()).then_some((*kind, id))
    })
}

/// The folders of units. Whatever else lies in a repository is no part of the package.
pub fn folders() -> impl Iterator<Item = &'static str> {
    KINDS.iter().map(|(_, _, folder)| *folder)
}

/// Where the file of a unit lies. A name that is no plain file name on every system gets a part of the digest of its key.
pub fn file(key: &str) -> Option<String> {
    let (kind, id) = unit(key)?;
    let (_, _, folder) = KINDS.iter().find(|(name, ..)| *name == kind)?;
    // Offers carry the name of the model they sell.
    let named = match kind {
        "offer" => id.strip_prefix("offer:"),
        _ => Some(id),
    };
    let fits = |c: char| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.' | '@')
    };
    let plain = named.filter(|name| {
        name.len() <= 100 && !name.starts_with(['.', '-']) && name.chars().all(fits)
    });
    let name = plain.map_or_else(
        || {
            let readable: String = id
                .chars()
                .take(48)
                .map(|c| c.to_ascii_lowercase())
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            format!("{}-{}", readable.trim_matches('-'), &digest(&key)[..12])
        },
        str::to_owned,
    );
    Some(format!("{folder}/{name}.json"))
}

/// A value the way a file writes it: texts of several lines as a list of lines.
fn in_lines(value: &Value) -> Value {
    match value {
        Value::String(text) if text.contains('\n') => {
            json!({LINES: text.split('\n').collect::<Vec<_>>()})
        }
        Value::Array(items) => items.iter().map(in_lines).collect(),
        Value::Object(fields) => fields
            .iter()
            .map(|(name, value)| (name.clone(), in_lines(value)))
            .collect(),
        _ => value.clone(),
    }
}
/// The value a file states.
fn from_lines(value: Value) -> Value {
    let text = |fields: &Map<String, Value>| {
        let lines = fields
            .get(LINES)
            .filter(|_| fields.len() == 1)?
            .as_array()?;
        let lines: Option<Vec<&str>> = lines.iter().map(Value::as_str).collect();
        Some(lines?.join("\n"))
    };
    match value {
        Value::Object(fields) => match text(&fields) {
            Some(text) => Value::String(text),
            None => fields
                .into_iter()
                .map(|(name, value)| (name, from_lines(value)))
                .collect(),
        },
        Value::Array(items) => items.into_iter().map(from_lines).collect(),
        other => other,
    }
}
/// The one text of a file: names in order, two spaces per level and a line break at the end.
fn written(value: &impl Serialize) -> String {
    let mut value = in_lines(&serde_json::to_value(value).expect("serializable package"));
    value.sort_all_objects();
    format!("{value:#}\n")
}
/// Reads a file and refuses one that is written in any other way.
fn read<T: Serialize + for<'de> Deserialize<'de>>(name: &str, text: &str) -> Result<T, Problem> {
    let layout = || problem(Fault::Layout, name);
    let value: Value = serde_json::from_str(text).map_err(|_| layout())?;
    let read: T = serde_json::from_value(from_lines(value)).map_err(|_| layout())?;
    if written(&read) == text {
        Ok(read)
    } else {
        Err(layout())
    }
}

impl Package {
    /// Packs units under a head that does not name them yet. `None` when a unit is no part of a package.
    pub fn new(mut head: Head, units: BTreeMap<String, Value>) -> Option<Self> {
        head.format = shape(&units);
        head.units = units
            .iter()
            .map(|(key, value)| {
                Some(Unit {
                    key: key.clone(),
                    kind: unit(key)?.0.to_owned(),
                    digest: digest(value),
                    file: file(key)?,
                })
            })
            .collect::<Option<_>>()?;
        Some(Self { head, units })
    }

    /// The digest a publisher signs and an approval is bound to.
    pub fn digest(&self) -> String {
        digest(&self.head)
    }

    /// Every file of the package without the signature.
    pub fn files(&self) -> Files {
        let units = self
            .head
            .units
            .iter()
            .filter_map(|unit| Some((unit.file.clone(), written(self.units.get(&unit.key)?))));
        units
            .chain([(HEAD.to_owned(), written(&self.head))])
            .collect()
    }

    /// Reads a package and checks that every byte of it is the one its head stands for.
    pub fn read(files: &Files) -> Result<(Self, Option<Signature>), Problem> {
        let bytes = files.values().map(String::len).sum::<usize>();
        if files.len() > UNITS + 2 || bytes > BYTES {
            return Err(problem(Fault::Size, ""));
        }
        let text = |name: &str| files.get(name).ok_or_else(|| problem(Fault::Missing, name));
        let stated: Value =
            serde_json::from_str(text(HEAD)?).map_err(|_| problem(Fault::Layout, HEAD))?;
        let known = u64::from(PLAIN)..=u64::from(FORMAT);
        let stated = stated.get("format").and_then(Value::as_u64);
        if !stated.is_some_and(|stated| known.contains(&stated)) {
            return Err(problem(Fault::Format, HEAD));
        }
        let head: Head = read(HEAD, text(HEAD)?)?;
        if !named(&head.publisher, &head.name, &head.version) {
            return Err(problem(Fault::Layout, HEAD));
        }
        let mut units = BTreeMap::new();
        let mut known = BTreeSet::from([HEAD, SIGNATURE]);
        let mut last = "";
        for listed in &head.units {
            let place = file(&listed.key);
            let kind = unit(&listed.key).map(|(kind, _)| kind);
            if kind != Some(&listed.kind)
                || place.as_ref() != Some(&listed.file)
                || listed.key.as_str() <= last
                || !known.insert(&listed.file)
            {
                return Err(problem(Fault::Layout, HEAD));
            }
            last = &listed.key;
            let value: Value = read(&listed.file, text(&listed.file)?)?;
            if digest(&value) != listed.digest {
                return Err(problem(Fault::Digest, &listed.file));
            }
            units.insert(listed.key.clone(), value);
        }
        if head.format != shape(&units) {
            return Err(problem(Fault::Layout, HEAD));
        }
        if let Some(name) = files.keys().find(|name| !known.contains(name.as_str())) {
            return Err(problem(Fault::Unknown, name));
        }
        let package = Self { head, units };
        let signature: Option<Signature> = match files.get(SIGNATURE) {
            Some(text) => Some(read(SIGNATURE, text)?),
            None => None,
        };
        if signature
            .as_ref()
            .is_some_and(|s| s.digest != package.digest())
        {
            return Err(problem(Fault::Digest, SIGNATURE));
        }
        if signature
            .as_ref()
            .is_some_and(|s| s.publisher != package.head.publisher)
        {
            return Err(problem(Fault::Publisher, SIGNATURE));
        }
        Ok((package, signature))
    }
}

/// The exact bytes a publisher signs for a package of this shape.
pub fn message(format: u32, publisher: &str, key_id: &str, digest: &str) -> Vec<u8> {
    let statement = json!({
        "statement": format!("veyndo-business-package/{format}"),
        "publisher": publisher,
        "keyId": key_id,
        "digest": digest,
    });
    crate::plan::canonical(&statement).into_bytes()
}

/// The file of a signature.
pub fn signature_file(signature: &Signature) -> String {
    written(signature)
}

#[cfg(test)]
mod tests {
    //! One form per package: what is written reads back the same, and every other byte is refused.
    use super::*;

    fn package() -> Package {
        let units = [
            (
                "rule:loyal",
                json!({"name":{"de":"Stammkunden"},"active":true,"amount":0.1}),
            ),
            (
                "offer:offer:fleet@1.0.0",
                json!({"id":"offer:fleet@1.0.0","parameters":{"unitMinor":11900}}),
            ),
            (
                "appdata:site_builder:pages:home",
                json!({"slug":"home","text":"a\nb\n"}),
            ),
            (
                "surface:storefront",
                json!({"files":{"src/App.tsx":"const a = 1;\n\nexport {};"}}),
            ),
        ];
        let head = Head {
            format: 0,
            publisher: "studio".into(),
            name: "fleet".into(),
            version: "1.0.0".into(),
            card: json!({"title":"Fleet","description":"","license":"MIT"}),
            software: json!({"version":"1.0.0"}),
            main_locale: "de".into(),
            languages: vec!["de".into()],
            currency: "EUR".into(),
            requires: Requires::default(),
            sells: vec![],
            inputs: BTreeMap::from([("image".into(), "address".into())]),
            units: vec![],
        };
        let units = units.map(|(key, value)| (key.to_owned(), value)).into();
        Package::new(head, units).unwrap()
    }
    fn refused(files: &Files) -> (Fault, String) {
        let found = Package::read(files).unwrap_err();
        (found.fault, found.file)
    }

    #[test]
    fn a_package_reads_back_as_it_was_written() {
        let package = package();
        let files = package.files();
        assert_eq!(
            files.keys().collect::<Vec<_>>(),
            [
                "business.json",
                "offers/fleet@1.0.0.json",
                "pages/home.json",
                "rules/loyal.json",
                "surfaces/storefront.json"
            ]
        );
        assert_eq!(
            files["pages/home.json"],
            "{\n  \"slug\": \"home\",\n  \"text\": {\n    \"$lines\": [\n      \"a\",\n      \"b\",\n      \"\"\n    ]\n  }\n}\n"
        );
        let (read, signature) = Package::read(&files).unwrap();
        assert_eq!((&read, signature), (&package, None));
        assert_eq!(read.files(), files);
        assert_eq!(read.digest(), package.digest());
    }

    #[test]
    fn every_changed_byte_is_refused_with_the_file_it_is_in() {
        let files = package().files();
        for (name, text) in &files {
            for at in 0..text.len() {
                let mut bytes = text.clone().into_bytes();
                bytes[at] = if bytes[at] == b'1' { b'2' } else { b'1' };
                let mut changed = files.clone();
                changed.insert(name.clone(), String::from_utf8(bytes).unwrap());
                assert!(
                    Package::read(&changed).is_err() || name == HEAD,
                    "{name} {at}"
                );
            }
            let mut spaced = files.clone();
            spaced.get_mut(name).unwrap().push('\n');
            assert_eq!(refused(&spaced), (Fault::Layout, name.clone()));
            let mut without = files.clone();
            without.remove(name);
            assert_eq!(refused(&without), (Fault::Missing, name.clone()));
        }
        let mut other = files.clone();
        *other.get_mut("rules/loyal.json").unwrap() =
            files["rules/loyal.json"].replace("0.1", "0.2");
        assert_eq!(refused(&other), (Fault::Digest, "rules/loyal.json".into()));
        let mut more = files.clone();
        more.insert("rules/other.json".into(), "{}\n".into());
        assert_eq!(refused(&more), (Fault::Unknown, "rules/other.json".into()));
        for (stated, fault) in [
            ("2", Fault::Layout),
            ("3", Fault::Format),
            ("0", Fault::Format),
        ] {
            let mut other = files.clone();
            let head = other[HEAD].replace("\"format\": 1", &format!("\"format\": {stated}"));
            other.insert(HEAD.into(), head);
            assert_eq!(refused(&other), (fault, HEAD.into()));
        }
    }

    /// A business says how new the software has to be that reads it, and nothing newer than what is in it.
    #[test]
    fn an_app_with_its_contract_needs_the_newer_shape_and_no_other_package_states_it() {
        let packed = |app: Value| {
            let units = [("app:notes".to_owned(), app)].into();
            Package::new(package().head, units).unwrap()
        };
        let alone = packed(json!({"id": "notes"}));
        let both = packed(json!({"id": "notes", "contract": {"app": "notes"}}));
        assert_eq!((alone.head.format, both.head.format), (1, 2));
        for package in [&alone, &both] {
            assert_eq!(&Package::read(&package.files()).unwrap().0, package);
        }
        let mut files = both.files();
        let head = files[HEAD].replace("\"format\": 2", "\"format\": 1");
        files.insert(HEAD.into(), head);
        assert_eq!(refused(&files), (Fault::Layout, HEAD.into()));
        let signed = |format| message(format, "studio", "first", "digest");
        assert_ne!(signed(1), signed(2));
    }

    #[test]
    fn a_changed_head_has_another_digest_than_the_one_that_was_signed() {
        let package = package();
        let signature = Signature {
            publisher: "studio".into(),
            key_id: "first".into(),
            digest: package.digest(),
            signature: "c2ln".into(),
        };
        let mut files = package.files();
        files.insert(SIGNATURE.into(), signature_file(&signature));
        assert_eq!(Package::read(&files).unwrap().1.as_ref(), Some(&signature));
        let other = Signature {
            publisher: "somebody".into(),
            ..signature
        };
        let mut passed_on = files.clone();
        passed_on.insert(SIGNATURE.into(), signature_file(&other));
        assert_eq!(refused(&passed_on), (Fault::Publisher, SIGNATURE.into()));
        let head = files[HEAD].replace("\"EUR\"", "\"USD\"");
        files.insert(HEAD.into(), head);
        assert_eq!(refused(&files), (Fault::Digest, SIGNATURE.into()));
    }

    #[test]
    fn a_business_has_a_plain_name_and_a_version() {
        assert!(named("studio", "fleet-2_a", "1.0.0-beta.1"));
        for (publisher, name, version) in [
            ("Studio", "fleet", "1.0.0"),
            ("studio", "../fleet", "1.0.0"),
            ("studio", "", "1.0.0"),
            ("studio", "-fleet", "1.0.0"),
            ("studio", "fleet", "1.0"),
        ] {
            assert!(
                !named(publisher, name, version),
                "{publisher} {name} {version}"
            );
        }
        let mut other = package();
        other.head.name = "Fleet".into();
        assert_eq!(refused(&other.files()), (Fault::Layout, HEAD.into()));
    }

    #[test]
    fn a_unit_has_one_place_on_every_file_system() {
        assert_eq!(
            file("model:fleet@1.0.0").unwrap(),
            "models/fleet@1.0.0.json"
        );
        assert_eq!(file("settings"), None);
        assert_eq!(file("appdata:shop:orders:1"), None);
        assert_eq!(file("rule:"), None);
        let odd = [
            "pool:Cars",
            "pool:cars",
            "pool:../cars",
            "pool:a b",
            "offer:fleet",
        ];
        let places: BTreeSet<_> = odd.iter().map(|key| file(key).unwrap()).collect();
        assert_eq!(places.len(), odd.len());
        for place in places {
            assert_eq!(place.matches('/').count(), 1, "{place}");
            assert!(
                !place.contains("..") && place == place.to_lowercase(),
                "{place}"
            );
        }
    }
}
