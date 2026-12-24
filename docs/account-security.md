# Personal identity, recovery and two-factor sign-in

The native Rust account remains the owner of merchant passwords, active workspace
membership and personal sessions. There are two ways to recover a password:

| Way | For | What it needs |
| --- | --- | --- |
| [A mailed link](#recovery-by-mail) | Every installation | The Email app of one shop the operator names |
| An identity service | Installations that already run one, such as the hosted system | `IDENTITY_BROKER_KEY`, `IDENTITY_BROKER_ISSUER`, `IDENTITY_RECOVERY_URL` |

The rest of this section describes the identity service. The private Experience
service verifies email
through its existing transactional email transport and sends short-lived signed
identity assertions. Neither an email link nor an app integration key is a Studio
session. Personal security is operational state, never sandbox configuration.

```mermaid
sequenceDiagram
  actor Merchant
  participant Entry as Start / Experience
  participant Mail as Existing email transport
  participant Core as Rust identity owner
  participant Studio
  Merchant->>Entry: Request recovery
  Entry->>Mail: Existing bounded email code
  Merchant->>Entry: Verify code
  Entry->>Core: Signed recovery lookup
  Core-->>Entry: Own workspaces and credential revision
  Merchant->>Entry: Choose new password
  Entry->>Core: Reset with expected revision
  Core->>Core: Revoke sessions and handoffs
  alt MFA enabled
    Core-->>Entry: Expiring challenge, no session
    Merchant->>Entry: Authenticator or unused recovery code
    Entry->>Core: Verify second factor
  end
  Core-->>Entry: Verified personal session
  Entry->>Core: One-use Studio handoff
  Entry-->>Merchant: Studio redirect
  Merchant->>Studio: Redeem handoff
```

## Recovery by mail

A person opens **Forgot your password?** on the sign-in page, enters an address and
gets a link that sets a new password. No service outside the installation is needed.

1. Choose a shop that only operators manage. Its Email app sends the mail, and whoever
   controls that app also controls the messages with the links.
2. Allow its mail server: `EMAIL_SMTP_HOSTS=mail.example.com` for the connector service.
3. Connect the Email app in that shop and switch delivery on.
4. Set `ACCOUNT_MAIL_SHOP=<shop ID>` for the commerce service and restart it. The
   server refuses to start when `COMMERCE_PUBLIC_ORIGIN` is missing, because the links
   lead there.

What holds for every link:

- It names the account and its current credential revision, ends after 30 to 40 minutes
  and is signed with a key derived from `PLATFORM_SECRET_KEY`. Any password change makes
  it unusable, so it works once.
- It leads to `COMMERCE_PUBLIC_ORIGIN`. A request cannot choose another address.
- Using it ends all sessions of the account and every sign-in begun with the old
  password, and signs nobody in. Two-factor sign-in stays switched on and is asked for
  at the next sign-in.
- The answer to a request is the same for a known and an unknown address. Requests are
  limited per network and per account like sign-in attempts.

When recovery cannot work, `POST /api/auth/recovery` answers `503` and names the reason:
no shop is set, or its Email app is missing, switched off or in test mode.
`GET /api/auth/recovery` tells the sign-in page which way exists.

This covers accounts of Studio and the operator console. Customer accounts of a
storefront have no recovery by mail; signed-in customers can change their password.

## Merchant and operator interfaces

**Team & access → Account security** and the operator console's **Account security**
view share one component and one native contract. Enter the current password,
add the displayed setup key to an authenticator (SHA-1, six digits, 30 seconds),
and confirm a current code. Eight random recovery codes are shown once. Store
them privately; each can be used once. Enrollment revokes older sessions, and
returns one newly verified session so the codes can be displayed before signing out.
Disabling protection requires the current password, a current authenticator or
unused recovery code and the current security revision.

Password login, verified email/social entry, welcome password setup, recovery,
additional-shop creation and Studio handoff all preserve the same factor gate.
A pending challenge never goes into merchant/operator bearer storage. Native
session responses carry `user.emailVerified`; local direct registration does not
pretend that an email was verified. Hosted Start/Experience use verified identity.

## Operator configuration

Keep `IDENTITY_BROKER_KEY` and `IDENTITY_BROKER_ISSUER` consistent between the native
owner and its approved private identity service. Set `IDENTITY_RECOVERY_URL` to
an HTTPS recovery entry without embedded credentials, query or fragment. There is no
built-in address: without this setting the sign-in page offers the mailed link, or says
that recovery is off when `ACCOUNT_MAIL_SHOP` is unset too. Mail always goes through the
existing Email app and its delivery queue. Back up the existing native encryption key with PostgreSQL;
factor secrets use the existing authenticated encryption owner.

The identity baseline (`components/identity/migrations/0001-baseline.sql`) holds factor and
challenge state, email verification, credential revisions and handoff-to-parent-session
references. These identity records use forced system-only RLS and are excluded from shop release/history
restore. A schema administrator still has trusted system authority. Password,
authenticator secret and recovery codes must never enter audit history or logs.

## Failure and admission behavior

- Factor challenges expire after five minutes, allow at most five attempts and are
  consumed with their verified code in the native transaction. An authenticator
  time step or recovery code cannot be reused. Drift is limited to one adjacent step.
- Enrollment expires after ten minutes; stale revisions roll back without consuming
  a recovery code. MFA can only be configured in a live personal workspace.
- A password reset compares the credential revision captured after verified email;
  a stale recovery continuation cannot overwrite a newer password. MFA stays enabled.
- App/integration credentials cannot configure personal MFA or mint a personal
  Studio handoff. A handoff is bound to a live parent personal session and expires
  after sixty seconds; logout/recovery/factor changes revoke it with that session.
- Experience continuation data is encrypted and expires. GET only renders a form;
  same-origin POST performs the action. A failed Studio handoff can resume after
  successful reset/factor verification, without repeating those mutations.
- A private Experience cookie is rechecked against its current native proof.
  Revoked proof cannot retain access to original Storyfront editors. Multiple auth
  reads of one HTTP request share admission; there is no cross-request rights cache.
- Creation retries refresh the current authenticated proof. Jobs preflight identity
  before paid brand/model work and pause for reauthentication if a factor is required.

## Source owners and verification

`components/identity/src/{domain/totp,domain/recovery_token,service/recovery,store/mfa,store/sessions,store/handoffs}.rs`
and `src/auth/{mfa,handoff,recovery_entry,broker_recovery,broker_session,broker_credentials}.rs`
share the existing native account and middleware owners. `frontend/src/shared/auth/`
is the common merchant/operator client. Private forms, continuations, email-code
entry and current-cookie admission live in the private Experience repository.
Provider credentials and private source are not copied into this repository.

The registered `account_security` and `identity_broker` HTTP/PostgreSQL suites cover
native effects, foreign/forged/revoked proof, attempt/expiry/replay races, stale
recovery revisions, cross-shop admission and process restart. Frontend regressions
cover challenge/enrollment controls and storage boundaries. The private suite covers
email-code → recovery → MFA → interrupted handoff → one-use completion with actual
isolated storage and synthetic providers. These tests send no live email.

Lean covers the extracted Boolean factor-admission policy only. Cryptography,
PostgreSQL, email delivery, browser behavior and broker integration remain tested
trust boundaries; this is not a claim of universal identity-provider certification.
