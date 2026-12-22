//! Password recovery by mail without an identity service: a signed, one-time link to the account's own address and the password change it admits.
use crate::domain::clock::now;
use crate::domain::credentials::hash_password;
use crate::domain::{recovery_mail, recovery_token};
use crate::store::{broker, sessions};
use crate::types::events::PasswordChanged;
use veyndo_core::{Error, Result, State, StatusCode};

/// One message to the account's own address, ready for the mail service.
pub struct Mail {
    pub to: String,
    pub text: recovery_mail::Text,
    /// The delivery key: the same account, language and time window give the same message once.
    pub request_key: String,
}

fn key() -> Result<recovery_token::Key> {
    std::env::var("PLATFORM_SECRET_KEY")
        .ok()
        .and_then(|secret| recovery_token::Key::derive(&secret))
        .ok_or(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Password recovery needs PLATFORM_SECRET_KEY (64 hexadecimal characters)".into(),
        ))
}

/// The message for the account behind `email`; none when there is no such account. `origin` is the address of this installation.
pub async fn prepare(a: &State, email: &str, locale: &str, origin: &str) -> Result<Option<Mail>> {
    let key = key()?;
    let mut tx = a.db.begin().await?;
    let account = broker::lock_by_email(&mut tx, email).await?;
    tx.commit().await?;
    let Some(account) = account else {
        return Ok(None);
    };
    let at = now();
    let revision = account.credential_revision;
    let Some(token) = recovery_token::issue(&key, &account.id, revision, at) else {
        return Ok(None);
    };
    let host = origin.split_once("://").map_or(origin, |(_, host)| host);
    let link = format!("{origin}/#recover/{token}");
    Ok(Some(Mail {
        to: email.to_owned(),
        text: recovery_mail::message(locale, email, host, &link, recovery_token::MINUTES),
        request_key: format!(
            "account-recovery:{}:{revision}:{}:{}",
            account.id,
            recovery_token::window(at),
            recovery_mail::language(locale)
        ),
    }))
}

/// Sets the password of the account the link names, ends its sessions and every sign-in begun with the old password, and records the change. The person signs in afterwards, with the second factor if the account has one.
pub async fn complete(a: &State, token: &str, password: String) -> Result<()> {
    let refused = || {
        Error(
            StatusCode::UNAUTHORIZED,
            "This password link is invalid, used or expired; request a new one".into(),
        )
    };
    let (user, revision) = recovery_token::read(&key()?, token, now()).ok_or_else(refused)?;
    let saved = hash_password(password).await?;
    let mut tx = a.db.begin().await?;
    // The row lock makes the revision check and the change one step: of two uses of a link exactly one passes.
    let current = broker::lock_revision(&mut tx, &user).await?;
    if current != Some(revision) {
        return Err(refused());
    }
    broker::set_password(&mut tx, &user, saved).await?;
    // Opening the link proves access to the mailbox.
    broker::mark_verified(&mut tx, &user).await?;
    sessions::revoke_all(&mut tx, &user).await?;
    if let Some(shop) = broker::workspaces(&mut tx, &user).await?.first() {
        let changed = PasswordChanged {
            user_id: &user,
            action: "password.changed",
            credential_revision: revision + 1,
        };
        veyndo_core::events::emit(&mut *tx, &shop.id, &changed).await?;
    }
    tx.commit().await?;
    Ok(())
}
