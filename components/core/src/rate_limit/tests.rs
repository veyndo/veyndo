//! Token-bucket enforcement, replica shares, fairness between shops, headers and override validation.
use super::{
    Duration, HeaderMap, Instant, IpAddr, Mode, PLANS, RateLimiter, Rule, Surface, client_key,
    json, peer, plan, resolve, validate_overrides,
};

fn rules(rate: f64, burst: f64, client_rate: f64, client_burst: f64) -> [Rule; 3] {
    let r = Rule::new(rate, burst, client_rate, client_burst);
    [r, r, r]
}

#[test]
fn surfaces_cover_store_admin_and_mcp_but_not_sign_in_or_operators() {
    assert_eq!(Surface::of("/store-api/product"), Some(Surface::Store));
    assert_eq!(Surface::of("/ucp/checkout-sessions"), Some(Surface::Store));
    assert_eq!(Surface::of("/oauth/agent/token"), Some(Surface::Store));
    assert_eq!(Surface::of("/api/merchant/products"), Some(Surface::Admin));
    assert_eq!(Surface::of("/mcp"), Some(Surface::Mcp));
    assert_eq!(Surface::of("/onx/mcp"), Some(Surface::Mcp));
    for path in [
        "/health",
        "/api/auth/login",
        "/api/platform/metrics",
        "/assets/a.js",
    ] {
        assert_eq!(Surface::of(path), None, "{path}");
    }
}

#[test]
fn burst_then_refusal_with_retry_after_and_refill() {
    let limiter = RateLimiter::with_mode(Mode::Enforce);
    let r = rules(2.0, 4.0, 100.0, 100.0);
    let start = Instant::now();
    for n in 0..4 {
        let d = limiter
            .check("one", Surface::Store, None, &r, 1, start)
            .unwrap();
        assert!(d.allowed, "request {n}");
        assert_eq!(d.remaining, 3 - n);
        assert_eq!(d.limit, 4);
    }
    let refused = limiter
        .check("one", Surface::Store, None, &r, 1, start)
        .unwrap();
    assert!(!refused.allowed);
    assert_eq!(refused.scope, "shop");
    assert_eq!(refused.retry_after, 1);
    let mut headers = HeaderMap::new();
    refused.apply(&mut headers);
    assert_eq!(headers.get("ratelimit-limit").unwrap(), "4");
    assert_eq!(headers.get("ratelimit-remaining").unwrap(), "0");
    assert_eq!(headers.get("retry-after").unwrap(), "1");
    assert_eq!(
        headers.get("ratelimit-policy").unwrap(),
        "4;w=2;name=\"shop-store\""
    );
    // Half a second refills one token at 2 per second.
    let later = start + Duration::from_millis(500);
    assert!(
        limiter
            .check("one", Surface::Store, None, &r, 1, later)
            .unwrap()
            .allowed
    );
    // Surfaces have separate buckets.
    assert!(
        limiter
            .check("one", Surface::Admin, None, &r, 1, start)
            .unwrap()
            .allowed
    );
}

#[test]
fn one_shop_exhausting_its_bucket_does_not_limit_another() {
    let limiter = RateLimiter::with_mode(Mode::Enforce);
    let r = rules(10.0, 10.0, 100.0, 100.0);
    let now = Instant::now();
    let noisy = (0..1000)
        .filter(|_| {
            limiter
                .check("noisy", Surface::Store, None, &r, 1, now)
                .unwrap()
                .allowed
        })
        .count();
    assert_eq!(noisy, 10);
    let quiet = (0..10)
        .filter(|_| {
            limiter
                .check("quiet", Surface::Store, None, &r, 1, now)
                .unwrap()
                .allowed
        })
        .count();
    assert_eq!(quiet, 10);
}

#[test]
fn a_throttled_client_does_not_spend_the_shop_budget() {
    let limiter = RateLimiter::with_mode(Mode::Enforce);
    let r = rules(100.0, 20.0, 1.0, 5.0);
    let now = Instant::now();
    let mut client_refusals = 0;
    for _ in 0..50 {
        let d = limiter
            .check("shop", Surface::Admin, Some("key:a"), &r, 1, now)
            .unwrap();
        if !d.allowed {
            assert_eq!(d.scope, "client");
            client_refusals += 1;
        }
    }
    assert_eq!(client_refusals, 45);
    // The other client still has the shop's remaining 15 tokens.
    let other = (0..20)
        .filter(|_| {
            limiter
                .check("shop", Surface::Admin, Some("key:b"), &r, 1, now)
                .unwrap()
                .allowed
        })
        .count();
    assert_eq!(other, 5);
    let anonymous = (0..20)
        .filter(|_| {
            limiter
                .check("shop", Surface::Admin, None, &r, 1, now)
                .unwrap()
                .allowed
        })
        .count();
    assert_eq!(anonymous, 10);
}

#[test]
fn replicas_divide_the_fleet_limit_but_keep_one_request() {
    let limiter = RateLimiter::with_mode(Mode::Enforce);
    let r = rules(10.0, 20.0, 1.0, 1.0);
    let now = Instant::now();
    let allowed = (0..100)
        .filter(|_| {
            limiter
                .check("one", Surface::Mcp, None, &r, 4, now)
                .unwrap()
                .allowed
        })
        .count();
    assert_eq!(allowed, 5);
    // 1 / 8 of a one-request burst still admits one request per replica.
    assert!(
        limiter
            .check("two", Surface::Mcp, Some("user:u"), &r, 8, now)
            .unwrap()
            .allowed
    );
}

#[test]
fn observe_mode_sends_headers_without_refusing_and_off_skips() {
    let observe = RateLimiter::with_mode(Mode::Observe);
    let r = rules(1.0, 1.0, 1.0, 1.0);
    let now = Instant::now();
    observe.check("one", Surface::Store, None, &r, 1, now);
    let d = observe
        .check("one", Surface::Store, None, &r, 1, now)
        .unwrap();
    assert!(d.allowed);
    assert_eq!(d.remaining, 0);
    assert_eq!(
        observe.snapshot().pointer("/shopLimited/store"),
        Some(&json!(1))
    );
    let off = RateLimiter::with_mode(Mode::Off);
    assert!(off.check("one", Surface::Store, None, &r, 1, now).is_none());
}

#[test]
fn plans_grow_and_overrides_replace_single_values() {
    let mut previous = 0.0;
    for name in PLANS {
        let p = plan(name).unwrap();
        assert!(p[0].rate > previous);
        previous = p[0].rate;
        for rule in p {
            assert!(rule.burst >= rule.rate && rule.client_burst >= rule.client_rate);
            assert!(rule.client_rate <= rule.rate);
        }
    }
    assert!(plan("unlimited").is_none());
    let overrides = validate_overrides(&json!({"store":{"rate":500,"burst":900}})).unwrap();
    let r = resolve("standard", &overrides);
    assert_eq!(r[0].rate, 500.0);
    assert_eq!(r[0].burst, 900.0);
    assert_eq!(r[0].client_rate, plan("standard").unwrap()[0].client_rate);
    assert_eq!(r[1], plan("standard").unwrap()[1]);
    for bad in [
        json!([]),
        json!({"search":{"rate":1}}),
        json!({"store":{"rate":0}}),
        json!({"store":{"rate":"fast"}}),
        json!({"store":{"perMinute":5}}),
        json!({"store":{"rate":1000,"burst":10}}),
    ] {
        assert!(validate_overrides(&bad).is_err(), "{bad}");
    }
    // An unreadable stored value keeps the plan default.
    let r = resolve("growth", &json!({"admin":{"rate":-3}}));
    assert_eq!(r[1], plan("growth").unwrap()[1]);
}

#[test]
fn clients_are_keys_apps_users_or_public_addresses_only() {
    let mut p = crate::request_context::Principal::default();
    let public: IpAddr = "203.0.113.7".parse().unwrap();
    assert_eq!(
        client_key(&p, None, Some(public)),
        Some("ip:203.0.113.7".into())
    );
    for private in [
        "10.1.2.3",
        "127.0.0.1",
        "192.168.1.1",
        "100.64.0.1",
        "fd00::1",
    ] {
        assert_eq!(client_key(&p, None, Some(private.parse().unwrap())), None);
    }
    p.user = Some("u1".into());
    assert_eq!(client_key(&p, None, Some(public)), Some("user:u1".into()));
    // Two keys of one user are two clients; the token itself is never part of the key.
    let a = client_key(&p, Some("Bearer secret-a"), None).unwrap();
    let b = client_key(&p, Some("Bearer secret-b"), None).unwrap();
    assert!(a.starts_with("credential:") && a != b && !a.contains("secret"));
    p.agent_key = Some("k1".into());
    assert_eq!(client_key(&p, None, None), Some("key:k1".into()));
    let lb: IpAddr = "10.0.0.2".parse().unwrap();
    assert_eq!(
        peer(Some(lb), Some("198.51.100.1, 203.0.113.9"), &[lb]),
        Some("203.0.113.9".parse().unwrap())
    );
    assert_eq!(peer(Some(lb), Some("203.0.113.9"), &[]), Some(lb));
}

#[test]
fn a_visitor_is_a_public_address_or_ipv6_network() {
    let of = |ip: &str| super::visitor(Some(ip.parse().unwrap()));
    assert_eq!(of("203.0.113.7").as_deref(), Some("203.0.113.7"));
    assert_eq!(of("2001:db8:1:200::1"), of("2001:db8:1:2ff:9::2"));
    assert_ne!(of("2001:db8:1:200::1"), of("2001:db8:1:300::1"));
    assert_eq!(of("10.0.0.1"), None);
    assert_eq!(super::visitor(None), None);
}
