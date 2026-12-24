//! The HTML document of the native interface, with the public addresses of this installation. The browser code has no built-in host names; without configured addresses it stays on the origin that served it.
use axum::extract::Request;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tower::ServiceExt;
use veyndo_core::host_names::{domain, valid_origin};
use veyndo_core::process_config::Addresses;
use veyndo_core::{Error, Result};

/// The addresses the operator configured. An unusable one stops the start.
pub(crate) fn addresses(setting: impl Fn(&str) -> Option<String>) -> Addresses {
    let set = |name: &str| {
        let value = setting(name).filter(|value| !value.trim().is_empty())?;
        Some(value.trim_end_matches('/').to_owned())
    };
    let found = Addresses {
        shop_domain: set("SHOP_DOMAIN_SUFFIX"),
        studio_origin: set("COMMERCE_PUBLIC_ORIGIN"),
        experience_origin: set("EXPERIENCE_ORIGIN"),
        documentation_url: set("DOCUMENTATION_URL"),
    };
    assert!(
        found.shop_domain.as_deref().is_none_or(domain),
        "SHOP_DOMAIN_SUFFIX must be a host name"
    );
    assert!(
        found.experience_origin.as_deref().is_none_or(valid_origin),
        "EXPERIENCE_ORIGIN must be an origin, for example https://pages.example.com"
    );
    assert!(
        found
            .documentation_url
            .as_deref()
            .is_none_or(plain_https_address),
        "DOCUMENTATION_URL must be a plain HTTPS address"
    );
    found
}

fn plain_https_address(address: &str) -> bool {
    reqwest::Url::parse(address).is_ok_and(|url| {
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
    })
}

/// The address of a page of the handbook this installation names, if it names one.
pub(crate) fn documentation(page: &str) -> Option<String> {
    let addresses = &crate::runtime_config::get().addresses;
    let folder = addresses.documentation_url.as_deref()?;
    Some(format!("{folder}/{page}.html"))
}

fn with_addresses(html: &str, addresses: &Addresses) -> String {
    let content = serde_json::to_string(addresses)
        .unwrap_or_default()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;");
    html.replacen(
        "</head>",
        &format!("<meta name=\"veyndo-installation\" content=\"{content}\" /></head>"),
        1,
    )
}

/// The document as every native page serves it.
pub(crate) async fn html(unavailable: &str) -> Result<String> {
    let file = crate::project::web_root().join("index.html");
    let html = tokio::fs::read_to_string(file)
        .await
        .map_err(|_| Error(StatusCode::SERVICE_UNAVAILABLE, unavailable.into()))?;
    Ok(with_addresses(
        &html,
        &crate::runtime_config::get().addresses,
    ))
}

/// The built interface files; the document itself carries the addresses, every other file is served as built.
pub(crate) async fn assets(request: Request) -> Response {
    let document = matches!(request.uri().path(), "/" | "/index.html");
    if document && matches!(*request.method(), Method::GET | Method::HEAD) {
        return match html("Interface unavailable").await {
            Ok(html) => (
                [
                    (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                    (header::CACHE_CONTROL, "no-cache"),
                ],
                html,
            )
                .into_response(),
            Err(_) => StatusCode::NOT_FOUND.into_response(),
        };
    }
    // The built files hold no data and no credential. Another website loads the embeddable elements from here, and
    // a browser runs a module script of another origin only when that origin admits it.
    let embeddable = request.uri().path().starts_with("/assets/");
    let mut response = match crate::performance::delivery::assets()
        .oneshot(request)
        .await
    {
        Ok(response) => response.into_response(),
        Err(never) => match never {},
    };
    if embeddable && response.status().is_success() {
        response.headers_mut().insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn from(rows: &[(&str, &str)]) -> Addresses {
        addresses(|name| {
            let row = rows.iter().find(|(key, _)| *key == name);
            row.map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn the_page_names_only_configured_addresses() {
        assert_eq!(from(&[("SHOP_DOMAIN_SUFFIX", "")]), Addresses::default());
        assert_eq!(json!(Addresses::default()), json!({}));
        assert_eq!(
            json!(from(&[
                ("SHOP_DOMAIN_SUFFIX", "shops.example.test"),
                ("COMMERCE_PUBLIC_ORIGIN", "https://studio.example.test/"),
                ("EXPERIENCE_ORIGIN", "https://pages.example.test"),
                ("DOCUMENTATION_URL", "https://docs.example.test/handbook/"),
            ])),
            json!({
                "shopDomain":"shops.example.test",
                "studioOrigin":"https://studio.example.test",
                "experienceOrigin":"https://pages.example.test",
                "documentationUrl":"https://docs.example.test/handbook"
            })
        );
    }

    #[test]
    #[should_panic(expected = "EXPERIENCE_ORIGIN must be an origin")]
    fn an_unusable_address_stops_the_start() {
        from(&[("EXPERIENCE_ORIGIN", "https://pages.example.test/path")]);
    }

    #[test]
    fn the_document_carries_them_once_and_escaped() {
        let html = "<head><title>x</title></head><body></head></body>";
        let hostile = Addresses {
            shop_domain: Some("\"><script>&".into()),
            ..Addresses::default()
        };
        let page = with_addresses(html, &hostile);
        assert_eq!(page.matches("veyndo-installation").count(), 1);
        assert!(!page.contains("<script>"));
        assert!(page.contains("&quot;shopDomain&quot;:&quot;\\&quot;>&lt;script>&amp;&quot;"));
        assert!(page.find("veyndo-installation").unwrap() < page.find("<body>").unwrap());
    }
}
