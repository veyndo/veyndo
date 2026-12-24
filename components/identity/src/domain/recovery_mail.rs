//! The message with a password link, in the interface languages; the account's address and the link are the only values it carries.

/// Subject, plain text and HTML of one message.
pub struct Text {
    pub subject: &'static str,
    pub text: String,
    pub html: String,
}

/// The interface language of a request; an unknown one gives English.
pub fn language(locale: &str) -> &'static str {
    match locale.get(..2) {
        Some("de") => "de",
        Some("fr") => "fr",
        Some("es") => "es",
        _ => "en",
    }
}

/// Subject, the sentence before the link and the one after it; `{email}`, `{host}` and `{minutes}` are filled in.
fn words(language: &str) -> (&'static str, &'static str, &'static str) {
    match language {
        "de" => (
            "Neues Passwort festlegen",
            "Für dein Konto {email} auf {host} wurde ein neues Passwort angefordert. Öffne diesen Link innerhalb von {minutes} Minuten, um es festzulegen:",
            "Der Link funktioniert einmal. Hast du nichts angefordert, kannst du diese Nachricht ignorieren. Dein Passwort bleibt dann unverändert.",
        ),
        "fr" => (
            "Définir un nouveau mot de passe",
            "Un nouveau mot de passe a été demandé pour ton compte {email} sur {host}. Ouvre ce lien dans les {minutes} minutes pour le définir :",
            "Le lien fonctionne une seule fois. Si tu n’as rien demandé, ignore ce message : ton mot de passe reste inchangé.",
        ),
        "es" => (
            "Establecer una nueva contraseña",
            "Se ha solicitado una nueva contraseña para tu cuenta {email} en {host}. Abre este enlace en un plazo de {minutes} minutos para establecerla:",
            "El enlace funciona una sola vez. Si no lo has solicitado, ignora este mensaje: tu contraseña no cambia.",
        ),
        _ => (
            "Set a new password",
            "A new password was requested for your account {email} at {host}. Open this link within {minutes} minutes to set it:",
            "The link works once. If you did not ask for it, ignore this message and your password stays as it is.",
        ),
    }
}

fn escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Writes the message for `email` with `link`, which opens this installation at `host`.
pub fn message(locale: &str, email: &str, host: &str, link: &str, minutes: i64) -> Text {
    let (subject, before, after) = words(language(locale));
    let fill = |email: &str, host: &str| {
        before
            .replace("{minutes}", &minutes.to_string())
            .replace("{host}", host)
            .replace("{email}", email)
    };
    let href = escape(link);
    Text {
        subject,
        text: format!("{}\n\n{link}\n\n{after}\n", fill(email, host)),
        html: format!(
            "<p>{}</p><p><a href=\"{href}\">{href}</a></p><p>{after}</p>",
            fill(&escape(email), &escape(host))
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_fills_every_value_and_escapes_the_address() {
        for locale in ["en", "de-DE", "fr", "es", "it", ""] {
            let m = message(
                locale,
                "a<b>@x.test",
                "shop.test",
                "https://shop.test/#recover/t",
                30,
            );
            for body in [&m.text, &m.html] {
                assert!(!body.contains('{') && body.contains("https://shop.test/#recover/t"));
                assert!(body.contains("30") && body.contains("shop.test"));
            }
            assert!(m.text.contains("a<b>@x.test"));
            assert!(m.html.contains("a&lt;b&gt;@x.test"));
        }
        assert_ne!(words("de").0, words("en").0);
    }
}
