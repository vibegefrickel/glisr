//! The reqwest client and its test server with JSON fixtures.

use std::time::Duration;

use anyhow::Context;
use serde::de::DeserializeOwned;

#[cfg(test)]
pub(crate) mod server;

/// Open-Meteo asks for no key. Nominatim requires a User-Agent that names the application. It
/// holds the repository URL and no email address.
pub(crate) const USER_AGENT: &str = concat!(
    "glisr/",
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("CARGO_PKG_REPOSITORY"),
    ")"
);

/// A clone shares the connections of the client. The connect gets the whole `timeout`.
pub(crate) fn http_client(timeout: Duration) -> anyhow::Result<reqwest::Client> {
    http_client_with_connect(timeout, timeout)
}

/// The client of `http_client` that also stops a connection that does not open within
/// `connect`, so a stalled connection fails as a connect error and not as a slow answer. The
/// client needs the TLS provider, so the function installs it. A second install does nothing,
/// and the tests rely on this.
pub(crate) fn http_client_with_connect(
    timeout: Duration,
    connect: Duration,
) -> anyhow::Result<reqwest::Client> {
    crate::install_tls_provider();
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(timeout)
        .connect_timeout(connect)
        .build()
        .context("build the HTTP client")
}

/// The URL of `base` and `path` with the query parameters encoded. `base` has no trailing
/// slash, so a test can point it at the test server.
pub(crate) fn url(
    base: &str,
    path: &str,
    parameters: &[(&str, &str)],
) -> anyhow::Result<reqwest::Url> {
    reqwest::Url::parse_with_params(&format!("{base}{path}"), parameters)
        .with_context(|| format!("build the URL {base}{path}"))
}

/// Open-Meteo explains an error in the `reason` key, for example `Daily API request limit
/// exceeded`. The result is `: <reason>`, else empty for a body without a reason.
fn reason(body: &[u8]) -> String {
    #[derive(serde::Deserialize)]
    struct ErrorBody {
        reason: Option<String>,
    }
    serde_json::from_slice::<ErrorBody>(body)
        .ok()
        .and_then(|error| error.reason)
        .map_or_else(String::new, |reason| format!(": {reason}"))
}

/// Gets a JSON answer. A status other than 2xx, a timeout and a body that does not parse are
/// errors that name the host. Nominatim answers a blocked client with the status 629.
pub(crate) async fn get_json<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: reqwest::Url,
) -> anyhow::Result<T> {
    get_json_with_backoff(client, url, &[]).await
}

/// The statuses of a busy service: 429 Too Many Requests, 502 Bad Gateway and 504 Gateway
/// Timeout. Overpass gives them while all its slots are taken. Since 2026-11, overpass-api.de
/// answers 502 when its request queue is full, and its answer asks for a retry with a backoff.
const BUSY: [u16; 3] = [429, 502, 504];

/// A status other than 2xx, with the text of the error.
#[derive(Debug)]
struct Status {
    code: u16,
    text: String,
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for Status {}

/// The status of `error`, if a server answered with a status other than 2xx.
fn status_of(error: &anyhow::Error) -> Option<u16> {
    error
        .chain()
        .find_map(|cause| cause.downcast_ref::<Status>())
        .map(|status| status.code)
}

/// Tells if `error` is a status of `BUSY` that the waits did not clear.
pub(crate) fn busy(error: &anyhow::Error) -> bool {
    status_of(error).is_some_and(|code| BUSY.contains(&code))
}

/// Tells if another server of the same service can answer: the request got no answer, the
/// answer was 429 or a 5xx status, or its body was no JSON. A broken Overpass instance sends
/// an HTML error page with the status 200.
pub(crate) fn server_failed(error: &anyhow::Error) -> bool {
    match status_of(error) {
        Some(code) => code == 429 || code >= 500,
        None => error
            .chain()
            .any(|cause| cause.is::<reqwest::Error>() || cause.is::<serde_json::Error>()),
    }
}

/// Gets a JSON answer as `get_json` does. After a status of `BUSY`, the request waits for the
/// next entry of `waits` and asks again. Without a wait left, the status is the error.
pub(crate) async fn get_json_with_backoff<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: reqwest::Url,
    waits: &[Duration],
) -> anyhow::Result<T> {
    let host = url.host_str().unwrap_or_default().to_owned();
    json_with_backoff(&host, waits, || client.get(url.clone())).await
}

/// Posts `parameters` as a form and reads the JSON answer, with the waits of
/// `get_json_with_backoff`. A long Overpass query does not fit into the request line of a GET
/// request.
pub(crate) async fn post_form_with_backoff<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: reqwest::Url,
    parameters: &[(&str, &str)],
    waits: &[Duration],
) -> anyhow::Result<T> {
    let host = url.host_str().unwrap_or_default().to_owned();
    let body = form(parameters);
    json_with_backoff(&host, waits, || {
        client
            .post(url.clone())
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(body.clone())
    })
    .await
}

/// Sends the request of `request` until the answer is not busy or no wait is left, and parses
/// the JSON answer of `host`.
async fn json_with_backoff<T: DeserializeOwned>(
    host: &str,
    waits: &[Duration],
    request: impl Fn() -> reqwest::RequestBuilder,
) -> anyhow::Result<T> {
    let mut waits = waits.iter();
    loop {
        let response = request()
            .send()
            .await
            .with_context(|| format!("request to {host}"))?;
        let status = response.status();
        if BUSY.contains(&status.as_u16())
            && let Some(wait) = waits.next()
        {
            tracing::info!(%status, ?wait, host, "the service is busy, ask again later");
            tokio::time::sleep(*wait).await;
            continue;
        }
        if !status.is_success() {
            let body = response.bytes().await.unwrap_or_default();
            return Err(Status {
                code: status.as_u16(),
                text: format!("request to {host}: HTTP status {status}{}", reason(&body)),
            }
            .into());
        }
        let bytes = response
            .bytes()
            .await
            .with_context(|| format!("read the answer of {host}"))?;
        return serde_json::from_slice(&bytes)
            .with_context(|| format!("parse the answer of {host}"));
    }
}

/// The body of a form, `application/x-www-form-urlencoded`.
fn form(parameters: &[(&str, &str)]) -> String {
    parameters
        .iter()
        .map(|(name, value)| format!("{}={}", form_encoded(name), form_encoded(value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// `text` as a name or a value of a form: a letter, a digit and `*-._` stay, a space becomes `+`,
/// and every other byte becomes `%` and two hex digits.
pub(crate) fn form_encoded(text: &str) -> String {
    percent_encoded(text, kept, Some('+'))
}

/// `text` for a part of a URL: a letter, a digit and the `-._~` of RFC 3986 stay, and every
/// other byte becomes `%` and two hex digits, also a space. bahn.de reads a `+` as a plus.
pub(crate) fn uri_encoded(text: &str) -> String {
    let unreserved = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
    percent_encoded(text, unreserved, None)
}

/// `text` with each byte that `keep` refuses as `%` and two hex digits. With `space`, a space
/// becomes that character.
fn percent_encoded(text: &str, keep: impl Fn(u8) -> bool, space: Option<char>) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        match (byte, space) {
            (b' ', Some(space)) => encoded.push(space),
            _ if keep(byte) => encoded.push(char::from(byte)),
            _ => {
                encoded.push('%');
                for nibble in [byte >> 4, byte & 0x0f] {
                    encoded.push(char::from(
                        HEX.get(usize::from(nibble)).copied().unwrap_or(b'0'),
                    ));
                }
            }
        }
    }
    encoded
}

/// The length of `form_encoded(text)` without the text: 3 bytes for each byte that becomes `%`
/// and two hex digits, else 1. The fit of the Overpass queries measures often and long texts.
pub(crate) fn form_encoded_len(text: &str) -> usize {
    text.bytes()
        .map(|byte| if byte == b' ' || kept(byte) { 1 } else { 3 })
        .sum()
}

/// A byte that stays as it is in a form.
fn kept(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"*-._".contains(&byte)
}

#[cfg(test)]
mod tests;
