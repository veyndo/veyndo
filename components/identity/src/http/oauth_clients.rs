//! OAuth 2.0 client credentials: personal administrators create, rotate and revoke machine clients bounded by their own permissions; the token endpoint exchanges a client secret for a short-lived bearer token that the credential snapshot intersects with the creator's current membership. Every change and issuance is audited through the outbox.
use crate::store::oauth_clients::{self, NewClient};
use crate::types::events::OAuthClientAudited;
use crate::{merchant, permit, validate_permissions};
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::shop_scope::header as context_header;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, hash, uid};
use veyndo_runtime::tenant_scope::{Scope, scoped};

/// At most this many usable clients per shop.
const MAX_CLIENTS: i64 = 32;

/// A client to create.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateClient {
    pub name: String,
    pub scopes: Vec<String>,
    pub expires_in_days: u32,
    #[serde(default)]
    pub token_lifetime_seconds: Option<u32>,
}

/// A secret rotation; the previous secret stays valid for `graceSeconds` (0..=604800).
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rotate {
    #[serde(default)]
    pub grace_seconds: u32,
}

/// Client management needs a personal session that may manage the team.
fn personal(h: &RequestContext) -> Result<(String, String)> {
    let t = merchant(h)?;
    permit(h, "team.manage")?;
    let user = context_header(h, "x-rac-user")
        .filter(|u| *u != "bootstrap" && h.principal.personal_session)
        .ok_or(Error(
            StatusCode::FORBIDDEN,
            "A personal administrator session is required for OAuth clients".into(),
        ))?;
    Ok((t, user.to_owned()))
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

pub async fn list(State(a): State<veyndo_core::State>, h: RequestContext) -> Result<Json<Value>> {
    let (t, _) = personal(&h)?;
    let mut conn = a.db.begin().await?;
    let rows = oauth_clients::list(&mut conn, &t).await?;
    Ok(Json(json!({"elements": rows.iter().map(|r| json!({
        "id": r.id, "name": r.name, "userId": r.user_id, "scopes": r.scopes,
        "tokenLifetimeSeconds": r.token_lifetime_seconds, "expiresAt": r.expires_at,
        "revokedAt": r.revoked_at, "previousSecretValidUntil": r.previous_expires_at,
        "revision": r.revision, "lastUsedAt": r.last_used_at, "createdAt": r.created_at,
    })).collect::<Vec<_>>()})))
}

pub async fn create(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Json(input): Json<CreateClient>,
) -> Result<Json<Value>> {
    let (t, user) = personal(&h)?;
    if h.access.as_ref().is_some_and(|s| s.parent.is_some()) {
        return Err(bad(
            "Create OAuth clients in the live shop, not in a sandbox",
        ));
    }
    let name = Some(input.name.trim())
        .filter(|s| !s.is_empty() && s.len() <= 100)
        .ok_or(bad("Client name required (at most 100 characters)"))?;
    let scopes = validate_permissions(&h, &json!(input.scopes))?;
    if scopes.as_array().is_none_or(|v| v.is_empty()) {
        return Err(bad("Explicit client scopes required"));
    }
    let days = Some(input.expires_in_days)
        .filter(|d| (1..=365).contains(d))
        .ok_or(bad("Client expiry must be 1..365 days"))? as i32;
    let lifetime = input.token_lifetime_seconds.unwrap_or(3600);
    if !(60..=86400).contains(&lifetime) {
        return Err(bad("Token lifetime must be 60..86400 seconds"));
    }
    let id = format!("vyo_ci_{}", uid());
    let secret = format!("vyo_cs_{}{}", uid(), uid());
    let mut tx = a.db.begin().await?;
    veyndo_core::store::tenants::lock(&mut *tx, &t).await?;
    if oauth_clients::active_count(&mut tx, &t).await? >= MAX_CLIENTS {
        return Err(bad(format!("Maximum {MAX_CLIENTS} active OAuth clients")));
    }
    oauth_clients::create(
        &mut tx,
        NewClient {
            tenant: &t,
            id: &id,
            name,
            user: &user,
            scopes: &scopes,
            digest: &hash(&secret),
            lifetime: lifetime as i32,
            days,
        },
    )
    .await?;
    audit(&mut tx, &t, "oauth_client.created", &id, &user, &scopes, 1).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "id": id, "clientId": id, "clientSecret": secret, "scopes": scopes,
        "tokenLifetimeSeconds": lifetime, "workspace": t,
    })))
}

pub async fn rotate(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(id): Path<String>,
    body: Option<Json<Rotate>>,
) -> Result<Json<Value>> {
    let (t, user) = personal(&h)?;
    let grace = body.map(|Json(b)| b.grace_seconds).unwrap_or(0);
    if grace > 604_800 {
        return Err(bad("Grace period must be at most 7 days"));
    }
    let secret = format!("vyo_cs_{}{}", uid(), uid());
    let mut tx = a.db.begin().await?;
    let (revision, scopes) = oauth_clients::rotate(&mut tx, &t, &id, &hash(&secret), grace as i32)
        .await?
        .ok_or(Error(
            StatusCode::NOT_FOUND,
            "Usable OAuth client not found".into(),
        ))?;
    audit(
        &mut tx,
        &t,
        "oauth_client.rotated",
        &id,
        &user,
        &scopes,
        revision,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        json!({"id": id, "clientSecret": secret, "revision": revision, "graceSeconds": grace}),
    ))
}

pub async fn revoke(
    State(a): State<veyndo_core::State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let (t, user) = personal(&h)?;
    let mut tx = a.db.begin().await?;
    let revoked = oauth_clients::revoke(&mut tx, &t, &id).await?;
    if let Some((revision, scopes)) = &revoked {
        audit(
            &mut tx,
            &t,
            "oauth_client.revoked",
            &id,
            &user,
            scopes,
            *revision,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({"revoked": revoked.is_some()})))
}

async fn audit(
    conn: &mut sqlx::PgConnection,
    tenant: &str,
    kind: &str,
    id: &str,
    actor: &str,
    scopes: &Value,
    revision: i64,
) -> Result<()> {
    veyndo_core::events::emit_as(
        &mut *conn,
        tenant,
        kind,
        &OAuthClientAudited {
            client_id: id,
            actor,
            scopes: strings(scopes),
            revision,
        },
    )
    .await
}

/// An RFC 6749 error response; never cached.
fn oauth_error(status: StatusCode, code: &str, description: &str) -> Response {
    let mut r = (
        status,
        Json(json!({"error": code, "error_description": description})),
    )
        .into_response();
    let h = r.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    if status == StatusCode::UNAUTHORIZED {
        h.insert(
            header::WWW_AUTHENTICATE,
            HeaderValue::from_static("Basic realm=\"veyndo\""),
        );
    }
    r
}

/// Decodes one `application/x-www-form-urlencoded` component.
fn decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = s.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// The token request parameters, from a form or JSON body; a repeated parameter is refused.
fn parameters(
    headers: &HeaderMap,
    body: &[u8],
) -> std::result::Result<Vec<(String, String)>, &'static str> {
    let json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"));
    let pairs: Vec<(String, String)> = if json {
        let v: Value = serde_json::from_slice(body).map_err(|_| "Malformed JSON body")?;
        v.as_object()
            .ok_or("Body must be an object")?
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_owned()))
            .collect()
    } else {
        let text = std::str::from_utf8(body).map_err(|_| "Body must be UTF-8")?;
        text.split('&')
            .filter(|p| !p.is_empty())
            .map(|p| {
                let (k, v) = p.split_once('=').unwrap_or((p, ""));
                Ok((
                    decode(k).ok_or("Malformed form body")?,
                    decode(v).ok_or("Malformed form body")?,
                ))
            })
            .collect::<std::result::Result<_, &'static str>>()?
    };
    let mut seen = std::collections::BTreeSet::new();
    if pairs.iter().any(|(k, _)| !seen.insert(k.as_str())) {
        return Err("Repeated parameter");
    }
    Ok(pairs)
}

/// The client credentials of a request: HTTP Basic, or `client_id`/`client_secret` in the body, never both.
fn client_credentials(
    headers: &HeaderMap,
    params: &[(String, String)],
) -> std::result::Result<(String, String), &'static str> {
    let get = |k: &str| params.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    let basic = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Basic "));
    match (basic, get("client_secret")) {
        (Some(_), Some(_)) => Err("Use one client authentication method"),
        (Some(b), None) => {
            let raw = STANDARD
                .decode(b.trim())
                .map_err(|_| "Malformed Basic credentials")?;
            let text = String::from_utf8(raw).map_err(|_| "Malformed Basic credentials")?;
            let (id, secret) = text.split_once(':').ok_or("Malformed Basic credentials")?;
            Ok((
                decode(id).ok_or("Malformed Basic credentials")?,
                decode(secret).ok_or("Malformed Basic credentials")?,
            ))
        }
        (None, Some(secret)) => Ok((get("client_id").ok_or("client_id required")?, secret)),
        (None, None) => Err("Client authentication required"),
    }
}

/// `POST /api/oauth/token`: the client credentials grant (RFC 6749 §4.4).
pub async fn token(
    State(a): State<veyndo_core::State>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if body.len() > 8192 {
        return oauth_error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Token request exceeds 8 KiB",
        );
    }
    let params = match parameters(&headers, &body) {
        Ok(p) => p,
        Err(e) => return oauth_error(StatusCode::BAD_REQUEST, "invalid_request", e),
    };
    let get = |k: &str| params.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    match get("grant_type") {
        Some("client_credentials") => {}
        Some(_) => {
            return oauth_error(
                StatusCode::BAD_REQUEST,
                "unsupported_grant_type",
                "Only client_credentials is supported",
            );
        }
        None => {
            return oauth_error(
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "grant_type required",
            );
        }
    }
    let (id, secret) = match client_credentials(&headers, &params) {
        Ok(c) => c,
        Err(e) => return oauth_error(StatusCode::UNAUTHORIZED, "invalid_client", e),
    };
    if id.len() > 100 || secret.len() > 200 {
        return oauth_error(StatusCode::UNAUTHORIZED, "invalid_client", "Unknown client");
    }
    let bucket = hash(&format!("oauth-client:{id}"));
    match scoped(
        Scope::System,
        crate::store::attempts::reserve(&a, &bucket, 60),
    )
    .await
    {
        Ok(Some(_)) => {}
        Ok(None) => {
            let mut r = oauth_error(
                StatusCode::TOO_MANY_REQUESTS,
                "slow_down",
                "Too many token requests",
            );
            r.headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
            return r;
        }
        Err(e) => return e.into_response(),
    }
    let requested: Option<Vec<String>> = get("scope").map(|s| {
        s.split(' ')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    });
    let issued = scoped(Scope::System, issue(&a, &id, &secret, requested)).await;
    match issued {
        Ok(Ok(body)) => {
            let mut r = Json(body).into_response();
            r.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            r.headers_mut()
                .insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
            r
        }
        Ok(Err((status, code, description))) => oauth_error(status, code, description),
        Err(e) => e.into_response(),
    }
}

type Refusal = (StatusCode, &'static str, &'static str);

/// Authenticates the client and stores a token in one transaction; the token value exists only in the response.
async fn issue(
    a: &veyndo_core::State,
    id: &str,
    secret: &str,
    requested: Option<Vec<String>>,
) -> Result<std::result::Result<Value, Refusal>> {
    let mut tx = a.db.begin().await?;
    let Some(client) = oauth_clients::authenticate(&mut tx, id, &hash(secret)).await? else {
        return Ok(Err((
            StatusCode::UNAUTHORIZED,
            "invalid_client",
            "Unknown client or wrong secret",
        )));
    };
    if !client.member {
        return Ok(Err((
            StatusCode::UNAUTHORIZED,
            "invalid_client",
            "The client's creator is no longer a member",
        )));
    }
    let granted = strings(&client.scopes);
    let scopes = match requested {
        Some(r) if r.is_empty() => {
            return Ok(Err((
                StatusCode::BAD_REQUEST,
                "invalid_scope",
                "Empty scope",
            )));
        }
        Some(r) if r.iter().any(|s| !granted.contains(s)) => {
            return Ok(Err((
                StatusCode::BAD_REQUEST,
                "invalid_scope",
                "A requested scope exceeds the client's scopes",
            )));
        }
        Some(r) => r,
        None => granted,
    };
    let token = format!("vyo_at_{}{}", uid(), uid());
    let lifetime = client.token_lifetime_seconds;
    oauth_clients::issue(
        &mut tx,
        &client.tenant,
        id,
        &client.user_id,
        &hash(&token),
        &json!(scopes),
        lifetime,
    )
    .await?;
    audit(
        &mut tx,
        &client.tenant,
        "oauth_client.token_issued",
        id,
        id,
        &json!(scopes),
        client.revision,
    )
    .await?;
    tx.commit().await?;
    Ok(Ok(json!({
        "access_token": token, "token_type": "Bearer", "expires_in": lifetime,
        "scope": scopes.join(" "),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_and_basic_credentials_parse_strictly() {
        let h = HeaderMap::new();
        let p = parameters(
            &h,
            b"grant_type=client_credentials&scope=orders.read+catalog.read",
        )
        .unwrap();
        assert_eq!(p[1].1, "orders.read catalog.read");
        assert!(parameters(&h, b"scope=a&scope=b").is_err());
        assert!(parameters(&h, b"x=%zz").is_err());
        let mut basic = HeaderMap::new();
        basic.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Basic {}", STANDARD.encode("id:se%3Acret"))).unwrap(),
        );
        assert_eq!(
            client_credentials(&basic, &[]).unwrap(),
            ("id".into(), "se:cret".into())
        );
        let both = [("client_secret".to_owned(), "x".to_owned())];
        assert!(client_credentials(&basic, &both).is_err());
        assert!(client_credentials(&h, &[]).is_err());
    }
}
