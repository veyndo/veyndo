//! Shapes of values that name a person, an account, a credential or a place in the web. One list for the reviews of an
//! app and for everything that leaves a shop; a shape is evidence for a decision, never proof that a text is harmless.
use regex::Regex;
use std::sync::LazyLock;

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("fixed value pattern")
}

/// Shapes of credentials that never belong into something others can read.
static SECRETS: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    [
        ("private key", r"-----BEGIN [A-Z ]*PRIVATE KEY-----"),
        (
            "api key",
            r"\b(sk|pk|rk)[-_](live|test|proj|ant)[-_][A-Za-z0-9_-]{12,}",
        ),
        ("access key", r"\bAKIA[0-9A-Z]{16}\b"),
        (
            "token",
            r"\b(ghp|gho|ghs|github_pat|glpat|xox[abpr])[-_][A-Za-z0-9_-]{16,}",
        ),
        // The keys and the webhook secrets this platform issues itself; payment providers use the second form as well.
        ("integration key", r"\brac_[0-9a-f]{32,}"),
        ("webhook secret", r"\bwhsec_[A-Za-z0-9+/=_-]{16,}"),
        ("bearer token", r"(?i)\bbearer\s+[A-Za-z0-9._~+/-]{20,}"),
        (
            "signed token",
            r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.",
        ),
        (
            "password",
            r#"(?i)\b(password|passwort|pwd|secret|api[_-]?key)\s*[:=]\s*[^\s"',;]{8,}"#,
        ),
    ]
    .into_iter()
    .map(|(name, text)| (name, pattern(text)))
    .collect()
});
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(?i)\bhttps?://([^\s"'<>/\\)]+)"#));
/// An address under any scheme, or one that takes the scheme of the page it stands in.
static CALLED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?i)\b[a-z][a-z0-9+.-]*://[^\s"'<>/\\)]+|^\s*//(?:[a-z0-9-]+\.)+[a-z]{2,}(?:[:/?#]|\s*$)"#,
    )
});
/// A host with any ending, when a path follows.
static PLACE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)(?:^|[\s(\[,;=])(?:[a-z0-9-]+\.)+[a-z]{2,}(?::\d+)?/[^\s/]"));
static HOST: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)\b(?:www\.[a-z0-9-]+(?:\.[a-z0-9-]+)+|(?:[a-z0-9-]+\.)+(?:com|net|org|de|at|ch|eu|fr|es|it|nl|be|pl|uk|shop|store|info|biz|io))\b",
    )
});
static MAIL: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"[\p{L}0-9._%+-]+(?:@|\s?[(\[]\s?at\s?[)\]]\s?)[\p{L}0-9-]+(?:\.[\p{L}0-9-]+)+")
});
/// What follows the sign of a mail address in the name of an interface: a version such as `1.0.0`.
static VERSION: LazyLock<Regex> = LazyLock::new(|| pattern(r"@\d+\.\d+\.\d+(?:-[\w.-]+)?$"));
/// An instruction of a program in the text form of WebAssembly, which ends like a host name.
static INSTRUCTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[if](?:32|64)\.store$"));
static PHONE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?:^|[^\w.+-])((?:\+|00)[1-9][\d\s()/.-]{6,}\d|\(?0[1-9]\d{1,4}\)?[\s/-]{1,3}\d[\d\s-]{3,}\d|0[1-9]\d{7,10})(?:$|[^\w])",
    )
});
static IBAN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){2,7}(?: ?[A-Z0-9]{1,3})?\b"));
static CARD: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b\d(?:[ -]?\d){12,18}\b"));
static WORD: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z0-9_+/=-]{24,}"));

/// How many shapes of credentials are known.
pub fn secret_shapes() -> usize {
    SECRETS.len()
}
/// The kinds of credentials a text has the shape of.
pub fn secrets(text: &str) -> impl Iterator<Item = &'static str> {
    SECRETS
        .iter()
        .filter(move |(_, shape)| shape.is_match(text))
        .map(|(name, _)| *name)
}
/// The hosts of the web addresses a text states with their scheme, in lower case.
pub fn addresses(text: &str) -> impl Iterator<Item = String> {
    ADDRESS
        .captures_iter(text)
        .filter_map(|found| found.get(1))
        .map(|host| host.as_str().to_ascii_lowercase())
}

/// What a text gives away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trace {
    Secret,
    Mail,
    Phone,
    Account,
    Web,
    /// A long value nobody typed: an identifier, a key or a token of unknown origin.
    Random,
}

/// The remainder of an account number written as the check of ISO 13616 wants it; a valid one leaves 1.
fn iban(text: &str) -> bool {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let (head, tail) = compact.split_at(4);
    let digit = |c: char| c.to_digit(36).map(u64::from);
    let rest = tail.chars().chain(head.chars()).try_fold(0, |rest, c| {
        let value = digit(c)?;
        Some((rest * if value > 9 { 100 } else { 10 } + value) % 97)
    });
    rest == Some(1)
}
/// The check digit of card numbers.
fn card(text: &str) -> bool {
    let digits: Vec<u32> = text.chars().filter_map(|c| c.to_digit(10)).collect();
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(at, digit)| match at % 2 {
            0 => *digit,
            _ => digit * 2 / 10 + digit * 2 % 10,
        })
        .sum();
    digits.iter().any(|digit| *digit != 0) && sum.is_multiple_of(10)
}
/// Upper case, lower case and digits mixed, or a long hexadecimal number: words do not look like this.
fn random(word: &str) -> bool {
    let has = |class: fn(&char) -> bool| word.chars().any(|c| class(&c));
    let digits = word.chars().filter(char::is_ascii_digit).count();
    let mixed = has(char::is_ascii_uppercase) && has(char::is_ascii_lowercase) && digits >= 4;
    let hexadecimal = digits >= 4
        && word.len() >= 32
        && word
            .chars()
            .all(|c| c.is_ascii_hexdigit() || matches!(c, '-'));
    mixed || hexadecimal
}

/// Everything a text gives away by its form. `prose` also looks for what is ordinary in an identifier or a number of
/// a definition but not in a sentence: phone numbers, host names without a scheme and random values.
pub fn traces(text: &str, prose: bool) -> Vec<Trace> {
    let phone = |text: &str| {
        // The groups of an account number can look like one.
        PHONE
            .captures_iter(&IBAN.replace_all(text, " "))
            .filter_map(|found| found.get(1))
            .any(|number| {
                let digits = number.as_str().chars().filter(char::is_ascii_digit).count();
                (8..=16).contains(&digits)
            })
    };
    let account = |text: &str| {
        IBAN.find_iter(text).any(|found| iban(found.as_str()))
            || prose && CARD.find_iter(text).any(|found| card(found.as_str()))
    };
    let mail = |text: &str| {
        let mut found = MAIL.find_iter(text);
        found.any(|address| !VERSION.is_match(address.as_str()))
    };
    // A mail address names a host as well; it is one trace, not two.
    let host = |text: &str| {
        let text = MAIL.replace_all(text, " ");
        let mut found = HOST.find_iter(&text);
        found.any(|host| !INSTRUCTION.is_match(host.as_str()))
    };
    let web = |text: &str| CALLED.is_match(text) || prose && (host(text) || PLACE.is_match(text));
    let mut found = vec![];
    for (trace, there) in [
        (Trace::Secret, secrets(text).next().is_some()),
        (Trace::Mail, mail(text)),
        (Trace::Account, account(text)),
        (Trace::Phone, prose && phone(text)),
        (Trace::Web, web(text)),
    ] {
        if there {
            found.push(trace);
        }
    }
    let unknown = || WORD.find_iter(text).any(|word| random(word.as_str()));
    if prose && found.is_empty() && unknown() {
        found.push(Trace::Random);
    }
    found
}

#[cfg(test)]
mod tests {
    //! What each shape finds, and ordinary texts of a definition that name nothing.
    use super::{Trace, addresses, secrets, traces};

    #[test]
    fn contact_data_accounts_and_credentials_are_found_in_a_sentence() {
        for (text, trace) in [
            ("Write to anna.muster@acme.test first", Trace::Mail),
            ("Write to anna (at) acme.test", Trace::Mail),
            ("Grüße an jörg@müller.test", Trace::Mail),
            ("Call +49 2555 92885-0 before noon", Trace::Phone),
            ("Tel. 02555 928850", Trace::Phone),
            ("Tel. 0255592885 or by mail", Trace::Phone),
            ("Mobile 015112345678", Trace::Phone),
            ("Pay to DE89 3704 0044 0532 0130 00", Trace::Account),
            ("Card 4111 1111 1111 1111", Trace::Account),
            ("See https://collect.acme.test/x", Trace::Web),
            ("See www.acme.test", Trace::Web),
            ("wss://bell.acme.test:8443/ring", Trace::Web),
            ("ftp://acme.test", Trace::Web),
            ("//collect.acme.test/x", Trace::Web),
            ("collect.acme.dev/x", Trace::Web),
            ("i32.store writes to depot.store", Trace::Web),
            ("Write to root@192.168.0.17", Trace::Mail),
            ("See intranet.acme.de for details", Trace::Web),
            ("key sk_live_0123456789abcdef", Trace::Secret),
            ("ghp_0123456789abcdefghij0123", Trace::Secret),
            ("glpat-0123456789abcdefghij", Trace::Secret),
            ("login shop, pwd: Winter-2026!", Trace::Secret),
            ("use q7Rt91LmZx04PvKe88YwBn2s", Trace::Random),
            ("7f1c3a9e5b7d4c2f8a6e1d3b5c7f9a2e", Trace::Random),
        ] {
            assert_eq!(traces(text, true), [trace], "{text}");
        }
        assert_eq!(
            secrets("Bearer abcdefghijklmnopqrstuvwxyz").next(),
            Some("bearer token")
        );
        assert_eq!(
            addresses("HTTPS://Shop.Test/a").next().as_deref(),
            Some("shop.test")
        );
    }

    /// The forms `integrations`, `credentials` and `webhook_subscriptions` give what they issue.
    #[test]
    fn a_key_this_platform_issues_is_a_credential_in_every_place() {
        let id = "0f3a9c5e7b1d4826a0c4e8f213579bdf";
        for (key, kind) in [
            (format!("rac_{id}{id}"), "integration key"),
            (format!("whsec_{id}{id}"), "webhook secret"),
        ] {
            for text in [key.clone(), format!("Use {key} for the import")] {
                assert_eq!(secrets(&text).collect::<Vec<_>>(), [kind], "{text}");
                assert_eq!(traces(&text, true), [Trace::Secret], "{text}");
                assert_eq!(traces(&text, false), [Trace::Secret], "{text}");
            }
        }
    }

    #[test]
    fn ordinary_words_numbers_and_identifiers_name_nothing() {
        for text in [
            "Three years of warranty from 100,00 EUR on 24.12.2026",
            "One percent of 10000 for orders of 2026-12-22",
            "app.engraving.save_rules",
            "calculate_the_shipping_discount_for_groups",
            "DE89 3704 0044 0532 0130 02 has a wrong check number",
            "0000 0000 0000 0000",
            "2026 4815 4711 1002",
            "Deliver from 01012027 on",
            "rac_orders",
            "order.created and/or order.paid, e.g. by post",
            "// a comment of a program",
            "Read node.js 1.2/3",
            "(export \"veyndo:kernel/evaluator@1.0.0\")",
            "(i32.store (local.get $at) (i64.const 1))",
        ] {
            assert_eq!(traces(text, true), [], "{text}");
        }
        // The digest of a definition is a part of it, not a credential.
        assert!(traces(&"6f".repeat(32), false).is_empty());
    }
}
