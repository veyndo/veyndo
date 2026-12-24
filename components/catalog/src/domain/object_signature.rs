//! AWS Signature Version 4 for S3-compatible object storage: signed uploads and presigned downloads, free of I/O.
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

/// The access key of the media bucket and its region.
pub struct Credentials<'a> {
    pub access_key: &'a str,
    pub secret: &'a str,
    pub region: &'a str,
}

/// Hash of an empty or unsigned payload as S3 names it in presigned URLs.
const UNSIGNED: &str = "UNSIGNED-PAYLOAD";

fn hmac(key: &[u8], data: &str) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Hex SHA-256 of a payload, as `x-amz-content-sha256` carries it.
pub fn payload_hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// RFC 3986 encoding as SigV4 canonicalizes it; `/` stays literal in paths.
pub fn encode(text: &str, path: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'~')
            || (path && b == b'/')
        {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn scope(c: &Credentials, date: &str) -> String {
    format!("{}/{}/s3/aws4_request", &date[..8], c.region)
}

fn signature(c: &Credentials, date: &str, canonical: &str) -> String {
    let to_sign = format!(
        "AWS4-HMAC-SHA256\n{date}\n{}\n{}",
        scope(c, date),
        hex(&Sha256::digest(canonical.as_bytes()))
    );
    let key = [&date[..8], c.region, "s3", "aws4_request"]
        .iter()
        .fold(format!("AWS4{}", c.secret).into_bytes(), |k, part| {
            hmac(&k, part)
        });
    hex(&hmac(&key, &to_sign))
}

/// The query string of a presigned GET of `path` (already absolute, unencoded) on `host`, valid
/// `expires` seconds from `date` (`YYYYMMDDTHHMMSSZ`). `extra` adds response overrides.
pub fn presign_get(
    c: &Credentials,
    host: &str,
    path: &str,
    date: &str,
    expires: u64,
    extra: &[(&str, &str)],
) -> String {
    let credential = format!("{}/{}", c.access_key, scope(c, date));
    let expires = expires.to_string();
    let mut query: Vec<(String, String)> = [
        ("X-Amz-Algorithm", "AWS4-HMAC-SHA256"),
        ("X-Amz-Credential", credential.as_str()),
        ("X-Amz-Date", date),
        ("X-Amz-Expires", expires.as_str()),
        ("X-Amz-SignedHeaders", "host"),
    ]
    .iter()
    .chain(extra)
    .map(|(k, v)| (encode(k, false), encode(v, false)))
    .collect();
    query.sort();
    let query = query
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");
    let canonical = format!(
        "GET\n{}\n{query}\nhost:{host}\n\nhost\n{UNSIGNED}",
        encode(path, true)
    );
    format!("{query}&X-Amz-Signature={}", signature(c, date, &canonical))
}

/// The headers of a signed PUT of a payload with hash `hash` and `content_type` to `path` on `host`.
pub fn sign_put(
    c: &Credentials,
    host: &str,
    path: &str,
    date: &str,
    hash: &str,
    content_type: &str,
) -> Vec<(&'static str, String)> {
    let signed = "content-type;host;x-amz-content-sha256;x-amz-date";
    let canonical = format!(
        "PUT\n{}\n\ncontent-type:{content_type}\nhost:{host}\nx-amz-content-sha256:{hash}\nx-amz-date:{date}\n\n{signed}\n{hash}",
        encode(path, true)
    );
    vec![
        (
            "authorization",
            format!(
                "AWS4-HMAC-SHA256 Credential={}/{},SignedHeaders={signed},Signature={}",
                c.access_key,
                scope(c, date),
                signature(c, date, &canonical)
            ),
        ),
        ("x-amz-date", date.to_owned()),
        ("x-amz-content-sha256", hash.to_owned()),
        ("content-type", content_type.to_owned()),
    ]
}

/// The headers of a signed DELETE of `path` on `host`.
pub fn sign_delete(
    c: &Credentials,
    host: &str,
    path: &str,
    date: &str,
) -> Vec<(&'static str, String)> {
    let signed = "host;x-amz-content-sha256;x-amz-date";
    let hash = payload_hash(&[]);
    let canonical = format!(
        "DELETE\n{}\n\nhost:{host}\nx-amz-content-sha256:{hash}\nx-amz-date:{date}\n\n{signed}\n{hash}",
        encode(path, true)
    );
    vec![
        (
            "authorization",
            format!(
                "AWS4-HMAC-SHA256 Credential={}/{},SignedHeaders={signed},Signature={}",
                c.access_key,
                scope(c, date),
                signature(c, date, &canonical)
            ),
        ),
        ("x-amz-date", date.to_owned()),
        ("x-amz-content-sha256", hash),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const AWS: Credentials = Credentials {
        access_key: "AKIAIOSFODNN7EXAMPLE",
        secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        region: "us-east-1",
    };

    #[test]
    fn presigned_get_matches_the_published_aws_example() {
        // Amazon S3 documentation, "Authenticating Requests: Using Query Parameters".
        let query = presign_get(
            &AWS,
            "examplebucket.s3.amazonaws.com",
            "/test.txt",
            "20130524T000000Z",
            86400,
            &[],
        );
        assert!(query.ends_with(
            "X-Amz-Signature=aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404"
        ));
    }

    #[test]
    fn encoding_keeps_unreserved_and_path_separators_only() {
        assert_eq!(encode("a b/ü~.pdf", true), "a%20b/%C3%BC~.pdf");
        assert_eq!(
            encode("attachment; filename=\"a\"", false),
            "attachment%3B%20filename%3D%22a%22"
        );
    }

    #[test]
    fn a_changed_payload_changes_the_upload_signature() {
        let sign = |hash: &str| sign_put(&AWS, "h", "/b/k", "20130524T000000Z", hash, "image/png");
        assert_ne!(
            sign(&payload_hash(b"a"))[0].1,
            sign(&payload_hash(b"b"))[0].1
        );
        assert_eq!(
            payload_hash(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
