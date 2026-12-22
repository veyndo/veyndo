//! What replacing an app version or the provider of a port takes away from those already using it: refused unless a new major version announces it, and listed in the upgrade review either way.
use crate::domain::package_contract::{Contract, ProvidedPort};
use serde::Serialize;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::{Error, Result};

/// A package as its callers see it: everything it offers, or only the action behind one port.
#[derive(Clone, Copy)]
pub struct Offer<'a> {
    pub manifest: &'a Manifest,
    pub contract: Option<&'a Contract>,
    pub port: Option<&'a ProvidedPort>,
}
/// One incompatible difference between two offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// The operation or port that changes.
    pub capability: String,
    /// The broken rule, such as `type_changed`.
    pub kind: String,
    /// The field path, action, state or permission it concerns.
    pub subject: String,
    pub from: Option<String>,
    pub to: Option<String>,
    /// The same difference as an English sentence.
    pub reason: String,
}
/// An incompatible difference with the versions it lies between and the app it affects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Break {
    #[serde(flatten)]
    pub change: Change,
    /// The app that calls the port; none for the operations of the package itself.
    pub consumer: Option<String>,
    pub from_version: String,
    pub to_version: String,
    /// Whether a new major version announces the difference; anything else is refused.
    pub announced: bool,
}

/// The numeric part of a version; packages and ports always carry three numbers.
fn numbers(version: &str) -> [u64; 3] {
    let mut parts = version
        .split(['-', '+'])
        .next()
        .unwrap_or_default()
        .split('.')
        .map(|part| part.parse().unwrap_or(0));
    std::array::from_fn(|_| parts.next().unwrap_or(0))
}
/// Whether `new` is an earlier version than `old`: semantic versions when both are, numeric parts otherwise.
pub fn older(new: &str, old: &str) -> bool {
    match (semver::Version::parse(new), semver::Version::parse(old)) {
        (Ok(new), Ok(old)) => new < old,
        _ => numbers(new) < numbers(old),
    }
}
/// Whether two versions may differ incompatibly: another major version, or another minor one before 1.0.
fn announced(a: &str, b: &str) -> bool {
    let (a, b) = (numbers(a), numbers(b));
    a[0] != b[0] || (a[0] == 0 && a[1] != b[1])
}
/// The breaks between two versions of one interface. The earlier version is what callers may rely
/// on, so a rollback is measured like the upgrade it undoes: what the later one adds is no loss.
pub fn between(
    (current, next): (&str, &str),
    consumer: Option<&str>,
    compare: impl Fn(bool) -> Vec<Change>,
) -> Vec<Break> {
    let back = older(next, current);
    let (from, to) = if back {
        (next, current)
    } else {
        (current, next)
    };
    let announced = announced(from, to);
    compare(back)
        .into_iter()
        .map(|change| Break {
            change,
            consumer: consumer.map(Into::into),
            from_version: from.into(),
            to_version: to.into(),
            announced,
        })
        .collect()
}
/// Refuses a package change that breaks callers without announcing it.
pub fn admit(breaks: &[Break]) -> Result<()> {
    const SHOWN: usize = 5;
    let open: Vec<&Break> = breaks.iter().filter(|b| !b.announced).collect();
    let Some(first) = open.first() else {
        return Ok(());
    };
    let reasons: Vec<String> = open
        .iter()
        .take(SHOWN)
        .map(|b| {
            let user = b.consumer.as_ref().map(|app| format!(" used by {app}"));
            format!(
                "{}{} {} -> {}: {}",
                b.change.capability,
                user.unwrap_or_default(),
                b.from_version,
                b.to_version,
                b.change.reason
            )
        })
        .collect();
    let more = match open.len().saturating_sub(SHOWN) {
        0 => String::new(),
        n => format!("; and {n} more"),
    };
    let detail = format!(
        "Incompatible changes need a new major version: {}{more}",
        reasons.join("; ")
    );
    Err(Error::conflict_at(
        if first.consumer.is_some() {
            PORT_POINTER
        } else {
            VERSION_POINTER
        },
        detail,
    ))
}
/// Where a refused package has to change: its version number.
const VERSION_POINTER: &str = "/manifest/version";
/// Where a refused provider disagrees with another active app.
pub const PORT_POINTER: &str = "/contract/provides";

#[cfg(test)]
mod tests {
    use super::*;

    fn change() -> Change {
        Change {
            capability: "app.acme.quote".into(),
            kind: "type_changed".into(),
            subject: "output.total".into(),
            from: Some("integer".into()),
            to: Some("string".into()),
            reason: "'output.total' type changed: integer -> string".into(),
        }
    }

    #[test]
    fn only_a_new_major_version_announces_a_break() {
        let breaks = |current, next| between((current, next), None, |_| vec![change()]);
        for (current, next) in [("1.2.0", "1.3.0"), ("1.2.0", "1.2.1"), ("0.2.0", "0.2.1")] {
            let refused = admit(&breaks(current, next)).unwrap_err();
            assert_eq!(refused.0, veyndo_core::StatusCode::CONFLICT);
            assert!(refused.1.contains("integer -> string"), "{}", refused.1);
            assert_eq!(refused.problem()["pointer"], VERSION_POINTER);
            assert!(admit(&breaks(next, current)).is_err());
        }
        for (current, next) in [("1.2.0", "2.0.0"), ("2.0.0", "1.2.0"), ("0.2.0", "0.3.0")] {
            let announced = breaks(current, next);
            assert!(announced[0].announced);
            admit(&announced).unwrap();
        }
        assert!(admit(&[]).is_ok());
    }

    #[test]
    fn a_way_back_is_compared_from_the_earlier_version() {
        let seen = std::cell::RefCell::new(Vec::new());
        let compare = |back| {
            seen.borrow_mut().push(back);
            vec![change()]
        };
        let up = between(("1.0.0", "1.1.0"), Some("shop_ui"), compare);
        let down = between(("1.1.0", "1.0.0"), Some("shop_ui"), compare);
        assert_eq!(*seen.borrow(), [false, true]);
        assert_eq!(up, down);
        assert_eq!(
            (up[0].from_version.as_str(), up[0].to_version.as_str()),
            ("1.0.0", "1.1.0")
        );
        assert_eq!(admit(&down).unwrap_err().problem()["pointer"], PORT_POINTER);
        // Versions are ordered by number, not by text.
        assert!(older("1.9.0", "1.10.0") && !older("1.10.0", "1.9.0"));
        assert!(older("01.2.0", "1.10.0") && older("1.0.0-rc.1", "1.0.0"));
    }

    #[test]
    fn a_long_list_is_shortened_in_the_refusal() {
        let all = between(("1.0.0", "1.1.0"), None, |_| vec![change(); 7]);
        let refused = admit(&all).unwrap_err().1;
        assert_eq!(refused.matches("type changed").count(), 5);
        assert!(refused.ends_with("; and 2 more"), "{refused}");
    }
}
