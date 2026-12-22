//! Compares a need in the merchant's own words with what an entry says about itself, in whatever languages it says it. Local word matching: no model is asked and nothing is stored.
use std::collections::BTreeSet;

/// Words of the interface languages that say nothing about a need.
const FILLERS: &[&str] = &[
    // English
    "about", "all", "and", "any", "are", "can", "for", "from", "has", "have", "how", "into", "not",
    "our", "should", "that", "the", "their", "them", "this", "want", "what", "when", "which",
    "with", "you", "your", // German
    "alle", "auf", "aus", "bei", "das", "dass", "dem", "den", "der", "des", "die", "ein", "eine",
    "einem", "einen", "einer", "für", "ich", "ist", "mit", "nicht", "oder", "soll", "sollen",
    "über", "und", "unser", "unsere", "vom", "von", "wenn", "wie", "wir", "zum", "zur",
    // French
    "avec", "dans", "les", "nos", "notre", "pour", "quand", "que", "qui", "sont", "sur", "tous",
    "une", // Spanish
    "con", "cuando", "del", "las", "los", "nuestro", "nuestra", "para", "por", "sobre", "son",
    "una",
];
/// Words a need must share with one statement, or every word of a shorter need.
const SHARED: usize = 2;

fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() > 2)
        .map(str::to_lowercase)
        .filter(|word| !FILLERS.contains(&word.as_str()))
        .collect()
}
/// Whether two words are one word or inflections of it: three quarters of the longer one are shared from the start.
fn alike(a: &str, b: &str) -> bool {
    let shared = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let longer = a.chars().count().max(b.chars().count());
    a == b || shared >= 4 && shared * 4 >= longer * 3
}

/// How well an entry answers a need; a greater value answers it better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Fit {
    /// The words of the need its best single statement holds.
    covered: usize,
    /// The words of the need its own identifier holds.
    named: usize,
}
impl Fit {
    pub(super) fn any(self) -> bool {
        self.covered > 0
    }
}
/// A need, reduced to the words that carry it.
pub(super) struct Need(BTreeSet<String>);
impl Need {
    pub(super) fn new(text: &str) -> Self {
        Self(words(text))
    }
    fn covered(&self, text: &str) -> usize {
        let said = words(text);
        self.0
            .iter()
            .filter(|wanted| said.iter().any(|word| alike(wanted, word)))
            .count()
    }
    /// Compares the need with each statement for itself, so a large module does not win by its size.
    pub(super) fn fit<'a>(&self, id: &str, statements: impl Iterator<Item = &'a str>) -> Fit {
        Fit {
            covered: statements.map(|text| self.covered(text)).max().unwrap_or(0),
            named: self.covered(id),
        }
    }
    /// Whether this is an answer rather than a chance word.
    pub(super) fn met(&self, fit: Fit) -> bool {
        fit.any() && fit.covered >= SHARED.min(self.0.len())
    }
}

#[cfg(test)]
mod tests {
    use super::{Need, alike, words};

    #[test]
    fn inflections_are_one_word_and_other_words_are_not() {
        for (a, b) in [
            ("order", "orders"),
            ("bestellungen", "bestellung"),
            ("benachrichtigen", "benachrichtige"),
            ("pedido", "pedidos"),
            ("commandes", "commande"),
            ("crm", "crm"),
        ] {
            assert!(alike(a, b) && alike(b, a), "{a} {b}");
        }
        for (a, b) in [("new", "news"), ("price", "prison"), ("order", "ordinary")] {
            assert!(!alike(a, b), "{a} {b}");
        }
        assert!(words("Tell the team about it").len() == 2);
    }

    #[test]
    fn one_statement_has_to_carry_the_need() {
        let need = Need::new("Tell the team about large orders");
        let fit = |statements: &[&str]| need.fit("module", statements.iter().copied());
        let carried = fit(&["Tell the team about an order"]);
        assert!(need.met(carried));
        // The same words spread over a module are chance words.
        let scattered = fit(&["List an order", "Invite the team", "Tell a story"]);
        assert!(!need.met(scattered) && scattered.any() && scattered < carried);
        assert!(!need.met(fit(&[])));
        // A need of one word is met by that word, and an empty one by nothing.
        let short = Need::new("Slack");
        assert!(short.met(short.fit("app.slack", ["Slack notifications"].into_iter())));
        let empty = Need::new("the");
        assert!(!empty.met(empty.fit("app.slack", ["the"].into_iter())));
    }
}
