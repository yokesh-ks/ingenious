//! A small client for S3-compatible storage (AWS S3, Cloudflare R2, MinIO,
//! Backblaze B2 and the like), enough to keep backups there: list, upload
//! in parts, download and delete (PRD 2.0 §15 Backup & Export).
//!
//! Requests are signed with AWS Signature Version 4. Every body is hashed
//! and the hash signed, so a request cannot be changed on the way. An
//! upload goes in parts of [`PART_SIZE`], so a backup of any size passes
//! through a bounded amount of memory; a download is written as it comes.

use std::path::Path;

use reqwest::{Method, Url};
use ring::{digest, hmac};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Bytes per uploaded part. S3 takes parts of 5 MiB or more, but the last.
pub const PART_SIZE: usize = 16 * 1024 * 1024;
/// How long one request may take before it is given up.
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);
/// The hash of an empty body.
const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

#[derive(Debug, thiserror::Error)]
pub enum S3Error {
    #[error("The storage address is not valid: {0}")]
    Address(String),
    #[error("The storage could not be reached: {0}")]
    Network(String),
    #[error("The storage refused the request ({code}): {message}")]
    Refused { code: String, message: String },
    #[error("{0}")]
    Io(String),
}

impl From<std::io::Error> for S3Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

impl From<reqwest::Error> for S3Error {
    fn from(e: reqwest::Error) -> Self {
        Self::Network(e.to_string())
    }
}

/// Where the bucket is and the keys that reach it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct S3Config {
    /// `https://s3.us-east-1.amazonaws.com`, `https://<account>.r2.cloudflarestorage.com`, …
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    /// `https://host/bucket/key` rather than `https://bucket.host/key`.
    pub path_style: bool,
    pub access_key: String,
    pub secret_key: String,
}

/// One object in the bucket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteObject {
    pub key: String,
    pub size: u64,
    /// Unix milliseconds.
    pub modified: i64,
}

/// Check an endpoint: `https`, or `http` only to this machine, so keys are
/// never sent in the clear over a network.
pub fn checked_endpoint(endpoint: &str) -> Result<Url, S3Error> {
    let url = Url::parse(endpoint.trim()).map_err(|e| S3Error::Address(e.to_string()))?;
    let local = matches!(
        url.host_str(),
        Some("localhost") | Some("127.0.0.1") | Some("[::1]") | Some("::1")
    );
    match url.scheme() {
        "https" => {}
        "http" if local => {}
        _ => {
            return Err(S3Error::Address(
                "use https, or http only to this machine".into(),
            ))
        }
    }
    if url.host_str().is_none() || url.query().is_some() {
        return Err(S3Error::Address("give only the scheme and host".into()));
    }
    Ok(url)
}

/// Percent-encode as SigV4 asks: everything but `A-Z a-z 0-9 - _ . ~`, and
/// `/` too unless `keep_slash`.
pub fn uri_encode(text: &str, keep_slash: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b'/' if keep_slash => out.push('/'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The SHA-256 of `body`, in hex.
pub fn sha256_hex(body: &[u8]) -> String {
    hex(digest::digest(&digest::SHA256, body).as_ref())
}

fn hmac_sha256(key: &[u8], data: &str) -> Vec<u8> {
    let key = hmac::Key::new(hmac::HMAC_SHA256, key);
    hmac::sign(&key, data.as_bytes()).as_ref().to_vec()
}

/// What a request signs.
pub struct ToSign<'a> {
    pub method: &'a str,
    /// Already encoded, from `/`.
    pub path: &'a str,
    /// Not yet encoded.
    pub query: &'a [(String, String)],
    /// Lowercase names, with `host`, `x-amz-date` and
    /// `x-amz-content-sha256` among them.
    pub headers: &'a [(String, String)],
    pub payload_hash: &'a str,
    /// `YYYYMMDDTHHMMSSZ`.
    pub amz_date: &'a str,
    pub region: &'a str,
    pub access_key: &'a str,
    pub secret_key: &'a str,
}

/// The `Authorization` header for `request`.
pub fn authorization(request: &ToSign<'_>) -> String {
    let mut query: Vec<(String, String)> = request
        .query
        .iter()
        .map(|(k, v)| (uri_encode(k, false), uri_encode(v, false)))
        .collect();
    query.sort();
    let query = query
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");
    let mut headers: Vec<(String, String)> = request
        .headers
        .iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    headers.sort();
    let canonical_headers: String = headers.iter().map(|(k, v)| format!("{k}:{v}\n")).collect();
    let signed = headers
        .iter()
        .map(|(k, _)| k.as_str())
        .collect::<Vec<_>>()
        .join(";");
    let canonical = format!(
        "{}\n{}\n{}\n{}\n{}\n{}",
        request.method, request.path, query, canonical_headers, signed, request.payload_hash
    );
    let day = &request.amz_date[..8];
    let scope = format!("{day}/{}/s3/aws4_request", request.region);
    let to_sign = format!(
        "AWS4-HMAC-SHA256\n{}\n{scope}\n{}",
        request.amz_date,
        sha256_hex(canonical.as_bytes())
    );
    let key = hmac_sha256(format!("AWS4{}", request.secret_key).as_bytes(), day);
    let key = hmac_sha256(&key, request.region);
    let key = hmac_sha256(&key, "s3");
    let key = hmac_sha256(&key, "aws4_request");
    let signature = hex(&hmac_sha256(&key, &to_sign));
    format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed}, Signature={signature}",
        request.access_key
    )
}

fn amz_date(now_ms: i64) -> String {
    jiff::Timestamp::from_millisecond(now_ms)
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
        .strftime("%Y%m%dT%H%M%SZ")
        .to_string()
}

/// The text of the first `<tag>…</tag>` in `xml`.
fn tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    tags(xml, name).into_iter().next()
}

/// The text of every `<tag>…</tag>` in `xml`, in order.
fn tags<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let mut found = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after = &rest[start + open.len()..];
        let Some(end) = after.find(&close) else { break };
        found.push(&after[..end]);
        rest = &after[end + close.len()..];
    }
    found
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The objects in a `ListObjectsV2` answer, and the token for the next page.
fn parse_list(xml: &str) -> (Vec<RemoteObject>, Option<String>) {
    let objects = tags(xml, "Contents")
        .into_iter()
        .filter_map(|item| {
            Some(RemoteObject {
                key: unescape(tag(item, "Key")?),
                size: tag(item, "Size")?.trim().parse().ok()?,
                modified: tag(item, "LastModified")
                    .and_then(|t| t.trim().parse::<jiff::Timestamp>().ok())
                    .map_or(0, |t| t.as_millisecond()),
            })
        })
        .collect();
    let truncated = tag(xml, "IsTruncated").is_some_and(|t| t.trim() == "true");
    let next = tag(xml, "NextContinuationToken")
        .filter(|_| truncated)
        .map(unescape);
    (objects, next)
}

/// A client for one bucket.
#[derive(Clone)]
pub struct S3 {
    http: reqwest::Client,
    endpoint: Url,
    config: S3Config,
    part_size: usize,
    clock: fn() -> i64,
}

impl S3 {
    pub fn new(config: S3Config) -> Result<Self, S3Error> {
        let endpoint = checked_endpoint(&config.endpoint)?;
        if config.bucket.trim().is_empty() || config.region.trim().is_empty() {
            return Err(S3Error::Address("a bucket and a region are needed".into()));
        }
        let http = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .map_err(S3Error::from)?;
        Ok(Self {
            http,
            endpoint,
            config,
            part_size: PART_SIZE,
            clock: services::projects::now_ms,
        })
    }

    /// Upload in parts of `bytes`, for tests.
    #[cfg(test)]
    pub fn with_part_size(mut self, bytes: usize) -> Self {
        self.part_size = bytes;
        self
    }

    /// The host and the encoded path for `key` (or the bucket itself).
    fn target(&self, key: Option<&str>) -> (String, String) {
        let mut host = self.endpoint.host_str().unwrap_or_default().to_string();
        if let Some(port) = self.endpoint.port() {
            host = format!("{host}:{port}");
        }
        let key = key.map(|k| uri_encode(k, true)).unwrap_or_default();
        if self.config.path_style {
            let bucket = uri_encode(&self.config.bucket, false);
            (host, format!("/{bucket}/{key}"))
        } else {
            (format!("{}.{host}", self.config.bucket), format!("/{key}"))
        }
    }

    async fn send(
        &self,
        method: Method,
        key: Option<&str>,
        query: &[(String, String)],
        body: Vec<u8>,
    ) -> Result<reqwest::Response, S3Error> {
        let (host, path) = self.target(key);
        let hash = if body.is_empty() {
            EMPTY.to_string()
        } else {
            sha256_hex(&body)
        };
        let date = amz_date((self.clock)());
        let headers = vec![
            ("host".to_string(), host.clone()),
            ("x-amz-content-sha256".to_string(), hash.clone()),
            ("x-amz-date".to_string(), date.clone()),
        ];
        let auth = authorization(&ToSign {
            method: method.as_str(),
            path: &path,
            query,
            headers: &headers,
            payload_hash: &hash,
            amz_date: &date,
            region: &self.config.region,
            access_key: &self.config.access_key,
            secret_key: &self.config.secret_key,
        });
        let mut url = format!("{}://{host}{path}", self.endpoint.scheme());
        if !query.is_empty() {
            let encoded: Vec<String> = query
                .iter()
                .map(|(k, v)| format!("{}={}", uri_encode(k, false), uri_encode(v, false)))
                .collect();
            url.push('?');
            url.push_str(&encoded.join("&"));
        }
        let response = self
            .http
            .request(method, url)
            .header("x-amz-content-sha256", hash)
            .header("x-amz-date", date)
            .header("authorization", auth)
            .body(body)
            .send()
            .await?;
        if response.status().is_success() {
            return Ok(response);
        }
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        Err(refusal(status, &text))
    }

    /// The objects whose keys start with `prefix`, every page of them.
    pub async fn list(&self, prefix: &str) -> Result<Vec<RemoteObject>, S3Error> {
        let mut all = Vec::new();
        let mut token: Option<String> = None;
        loop {
            let mut query = vec![
                ("list-type".to_string(), "2".to_string()),
                ("prefix".to_string(), prefix.to_string()),
            ];
            if let Some(t) = &token {
                query.push(("continuation-token".to_string(), t.clone()));
            }
            let text = self
                .send(Method::GET, None, &query, Vec::new())
                .await?
                .text()
                .await?;
            let (objects, next) = parse_list(&text);
            all.extend(objects);
            match next {
                Some(next) if Some(&next) != token.as_ref() => token = Some(next),
                _ => break,
            }
        }
        Ok(all)
    }

    /// Upload the file at `path` as `key`: in one request when it fits in a
    /// part, else as a multipart upload that is aborted if any part fails.
    pub async fn upload(&self, key: &str, path: &Path) -> Result<(), S3Error> {
        let mut file = tokio::fs::File::open(path).await?;
        let first = read_part(&mut file, self.part_size).await?;
        if first.len() < self.part_size {
            self.send(Method::PUT, Some(key), &[], first).await?;
            return Ok(());
        }
        let started = self
            .send(
                Method::POST,
                Some(key),
                &[("uploads".into(), String::new())],
                Vec::new(),
            )
            .await?
            .text()
            .await?;
        let upload_id = tag(&started, "UploadId")
            .map(unescape)
            .ok_or_else(|| S3Error::Io("the storage gave no upload id".into()))?;
        let result = self.upload_parts(key, &upload_id, &mut file, first).await;
        if result.is_err() {
            let _ = self
                .send(
                    Method::DELETE,
                    Some(key),
                    &[("uploadId".into(), upload_id.clone())],
                    Vec::new(),
                )
                .await;
        }
        result
    }

    async fn upload_parts(
        &self,
        key: &str,
        upload_id: &str,
        file: &mut tokio::fs::File,
        first: Vec<u8>,
    ) -> Result<(), S3Error> {
        let mut etags = Vec::new();
        let mut part = first;
        let mut number = 1u32;
        loop {
            let query = [
                ("partNumber".to_string(), number.to_string()),
                ("uploadId".to_string(), upload_id.to_string()),
            ];
            let response = self.send(Method::PUT, Some(key), &query, part).await?;
            let etag = response
                .headers()
                .get("etag")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| S3Error::Io("the storage gave no part tag".into()))?
                .to_string();
            etags.push((number, etag));
            part = read_part(file, self.part_size).await?;
            if part.is_empty() {
                break;
            }
            number += 1;
        }
        let mut body = String::from("<CompleteMultipartUpload>");
        for (number, etag) in &etags {
            body.push_str(&format!(
                "<Part><PartNumber>{number}</PartNumber><ETag>{}</ETag></Part>",
                escape(etag)
            ));
        }
        body.push_str("</CompleteMultipartUpload>");
        let done = self
            .send(
                Method::POST,
                Some(key),
                &[("uploadId".into(), upload_id.to_string())],
                body.into_bytes(),
            )
            .await?
            .text()
            .await?;
        // S3 can answer 200 and still fail the upload.
        if done.contains("<Error>") {
            return Err(refusal(reqwest::StatusCode::OK, &done));
        }
        Ok(())
    }

    /// Download `key` to `to`, writing as it arrives. A failed download
    /// leaves no file behind.
    pub async fn download(&self, key: &str, to: &Path) -> Result<(), S3Error> {
        let mut response = self.send(Method::GET, Some(key), &[], Vec::new()).await?;
        let mut file = tokio::fs::File::create(to).await?;
        let written: Result<(), S3Error> = async {
            while let Some(chunk) = response.chunk().await? {
                file.write_all(&chunk).await?;
            }
            file.flush().await?;
            Ok(())
        }
        .await;
        if written.is_err() {
            let _ = tokio::fs::remove_file(to).await;
        }
        written
    }

    pub async fn delete(&self, key: &str) -> Result<(), S3Error> {
        self.send(Method::DELETE, Some(key), &[], Vec::new())
            .await?;
        Ok(())
    }
}

async fn read_part(file: &mut tokio::fs::File, size: usize) -> Result<Vec<u8>, S3Error> {
    let mut part = vec![0u8; size];
    let mut filled = 0;
    while filled < size {
        let n = file.read(&mut part[filled..]).await?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    part.truncate(filled);
    Ok(part)
}

fn refusal(status: reqwest::StatusCode, body: &str) -> S3Error {
    S3Error::Refused {
        code: tag(body, "Code")
            .map(unescape)
            .unwrap_or_else(|| status.as_u16().to_string()),
        message: tag(body, "Message")
            .map(unescape)
            .unwrap_or_else(|| status.canonical_reason().unwrap_or("error").to_string()),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use axum::{
        body::Bytes,
        extract::{Query, State},
        http::{HeaderMap, StatusCode, Uri},
        response::{IntoResponse, Response},
        Router,
    };
    use std::{
        collections::{BTreeMap, HashMap},
        sync::{Arc, Mutex},
    };

    /// AWS's own worked example for signing a GET with a Range header.
    #[test]
    fn signs_like_the_aws_example() {
        let headers = vec![
            (
                "host".to_string(),
                "examplebucket.s3.amazonaws.com".to_string(),
            ),
            ("range".to_string(), "bytes=0-9".to_string()),
            ("x-amz-content-sha256".to_string(), EMPTY.to_string()),
            ("x-amz-date".to_string(), "20130524T000000Z".to_string()),
        ];
        let auth = authorization(&ToSign {
            method: "GET",
            path: "/test.txt",
            query: &[],
            headers: &headers,
            payload_hash: EMPTY,
            amz_date: "20130524T000000Z",
            region: "us-east-1",
            access_key: "AKIAIOSFODNN7EXAMPLE",
            secret_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        });
        assert_eq!(
            auth,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
             SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, \
             Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    #[test]
    fn endpoints_must_be_private_to_send_keys_in_the_clear() {
        assert!(checked_endpoint("https://s3.example.com").is_ok());
        assert!(checked_endpoint("http://127.0.0.1:9000").is_ok());
        assert!(checked_endpoint("http://minio.lan:9000").is_err());
        assert!(checked_endpoint("ftp://x").is_err());
        assert!(checked_endpoint("https://s3.example.com/?a=b").is_err());
        assert_eq!(uri_encode("a b/ü~", true), "a%20b/%C3%BC~");
        assert_eq!(uri_encode("a/b", false), "a%2Fb");
    }

    #[derive(Default)]
    pub(crate) struct Bucket {
        pub objects: BTreeMap<String, Vec<u8>>,
        uploads: HashMap<String, BTreeMap<u32, Vec<u8>>>,
        pub requests: Vec<String>,
    }

    /// A stand-in for S3: path-style, one bucket, checks that every request
    /// is signed with the expected key.
    pub(crate) async fn fake(access_key: &'static str) -> (Arc<Mutex<Bucket>>, String) {
        let bucket = Arc::new(Mutex::new(Bucket::default()));
        let app = Router::new()
            .fallback(handle)
            .with_state((bucket.clone(), access_key));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (bucket, format!("http://127.0.0.1:{}", addr.port()))
    }

    async fn handle(
        State((bucket, access_key)): State<(Arc<Mutex<Bucket>>, &'static str)>,
        method: axum::http::Method,
        uri: Uri,
        headers: HeaderMap,
        Query(query): Query<HashMap<String, String>>,
        body: Bytes,
    ) -> Response {
        let auth = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        if !auth.starts_with(&format!("AWS4-HMAC-SHA256 Credential={access_key}/")) {
            return (
                StatusCode::FORBIDDEN,
                "<Error><Code>InvalidAccessKeyId</Code><Message>Unknown key</Message></Error>",
            )
                .into_response();
        }
        let hash = headers
            .get("x-amz-content-sha256")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        if hash != sha256_hex(&body) {
            return (
                StatusCode::BAD_REQUEST,
                "<Error><Code>BadDigest</Code></Error>",
            )
                .into_response();
        }
        let path = percent_decode(uri.path());
        let mut parts = path.trim_start_matches('/').splitn(2, '/');
        let _bucket_name = parts.next().unwrap_or_default();
        let key = parts.next().unwrap_or_default().to_string();
        let mut b = bucket.lock().unwrap();
        b.requests.push(format!("{method} {key}"));
        match (method.as_str(), key.is_empty()) {
            ("GET", true) => {
                let prefix = query.get("prefix").cloned().unwrap_or_default();
                let mut xml = String::from("<ListBucketResult><IsTruncated>false</IsTruncated>");
                for (k, v) in b.objects.iter().filter(|(k, _)| k.starts_with(&prefix)) {
                    xml.push_str(&format!(
                        "<Contents><Key>{}</Key><LastModified>2026-12-17T10:00:00.000Z</LastModified><Size>{}</Size></Contents>",
                        escape(k),
                        v.len()
                    ));
                }
                xml.push_str("</ListBucketResult>");
                xml.into_response()
            }
            ("PUT", false) => match (query.get("partNumber"), query.get("uploadId")) {
                (Some(n), Some(id)) => {
                    let n: u32 = n.parse().unwrap();
                    b.uploads.get_mut(id).unwrap().insert(n, body.to_vec());
                    ([("etag", format!("\"part{n}\""))], "").into_response()
                }
                _ => {
                    b.objects.insert(key, body.to_vec());
                    "".into_response()
                }
            },
            ("POST", false) if query.contains_key("uploads") => {
                b.uploads.insert("up1".into(), BTreeMap::new());
                "<InitiateMultipartUploadResult><UploadId>up1</UploadId></InitiateMultipartUploadResult>"
                    .into_response()
            }
            ("POST", false) => {
                let id = query.get("uploadId").cloned().unwrap_or_default();
                let parts = b.uploads.remove(&id).unwrap();
                let text = String::from_utf8_lossy(&body).into_owned();
                assert_eq!(tags(&text, "Part").len(), parts.len());
                let whole: Vec<u8> = parts.into_values().flatten().collect();
                b.objects.insert(key, whole);
                "<CompleteMultipartUploadResult/>".into_response()
            }
            ("GET", false) => match b.objects.get(&key) {
                Some(v) => v.clone().into_response(),
                None => (
                    StatusCode::NOT_FOUND,
                    "<Error><Code>NoSuchKey</Code><Message>The key does not exist</Message></Error>",
                )
                    .into_response(),
            },
            ("DELETE", false) => {
                b.objects.remove(&key);
                StatusCode::NO_CONTENT.into_response()
            }
            _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
        }
    }

    fn percent_decode(text: &str) -> String {
        let bytes = text.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 3 <= bytes.len() {
                let hexed = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap();
                out.push(u8::from_str_radix(hexed, 16).unwrap());
                i += 3;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        String::from_utf8(out).unwrap()
    }

    pub(crate) fn config(endpoint: &str, access_key: &str) -> S3Config {
        S3Config {
            endpoint: endpoint.to_string(),
            region: "auto".into(),
            bucket: "backups".into(),
            path_style: true,
            access_key: access_key.into(),
            secret_key: "secret".into(),
        }
    }

    #[tokio::test]
    async fn uploads_lists_downloads_and_deletes() {
        let (bucket, endpoint) = fake("AK").await;
        let s3 = S3::new(config(&endpoint, "AK"))
            .unwrap()
            .with_part_size(1000);
        let dir = std::env::temp_dir().join(format!("ingenious-s3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let small = dir.join("small.bin");
        let big = dir.join("big.bin");
        std::fs::write(&small, b"hello").unwrap();
        let data: Vec<u8> = (0..2500u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&big, &data).unwrap();

        s3.upload("ingenious/a b.ingbak", &small).await.unwrap();
        s3.upload("ingenious/big.ingbak", &big).await.unwrap();
        s3.upload("other/x", &small).await.unwrap();
        assert_eq!(bucket.lock().unwrap().objects["ingenious/big.ingbak"], data);
        assert!(
            bucket
                .lock()
                .unwrap()
                .requests
                .iter()
                .filter(|r| r.starts_with("PUT ingenious/big"))
                .count()
                == 3
        );

        let listed = s3.list("ingenious/").await.unwrap();
        let keys: Vec<&str> = listed.iter().map(|o| o.key.as_str()).collect();
        assert_eq!(keys, vec!["ingenious/a b.ingbak", "ingenious/big.ingbak"]);
        assert_eq!(listed[1].size, 2500);
        assert!(listed[1].modified > 0);

        let back = dir.join("back.bin");
        s3.download("ingenious/big.ingbak", &back).await.unwrap();
        assert_eq!(std::fs::read(&back).unwrap(), data);
        let missing = s3.download("ingenious/none", &dir.join("none")).await;
        assert!(matches!(missing, Err(S3Error::Refused { ref code, .. }) if code == "NoSuchKey"));
        assert!(!dir.join("none").exists());

        s3.delete("ingenious/a b.ingbak").await.unwrap();
        assert_eq!(s3.list("ingenious/").await.unwrap().len(), 1);

        let wrong = S3::new(config(&endpoint, "OTHER")).unwrap();
        let refused = wrong.list("").await.unwrap_err().to_string();
        assert!(refused.contains("InvalidAccessKeyId"), "{refused}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_a_list_answer() {
        let xml = "<ListBucketResult><IsTruncated>true</IsTruncated><NextContinuationToken>t&amp;1</NextContinuationToken>\
            <Contents><Key>a&amp;b</Key><LastModified>2009-10-12T17:50:30.000Z</LastModified><Size>434234</Size></Contents>\
            </ListBucketResult>";
        let (objects, next) = parse_list(xml);
        assert_eq!(objects[0].key, "a&b");
        assert_eq!(objects[0].size, 434_234);
        assert_eq!(objects[0].modified, 1_255_369_830_000);
        assert_eq!(next.as_deref(), Some("t&1"));
    }
}
