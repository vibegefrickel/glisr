//! The reqwest client and its test server with JSON fixtures.

use std::time::Duration;

use anyhow::{Context, bail};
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

/// A clone shares the connections of the client. The client needs the TLS provider, so the
/// function installs it. A second install does nothing, and the tests rely on this.
pub(crate) fn http_client(timeout: Duration) -> anyhow::Result<reqwest::Client> {
    crate::install_tls_provider();
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(timeout)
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
/// exceeded`. The result is `: <reason>`, or nothing if the body has no reason.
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

/// The statuses of a busy service: 429 Too Many Requests and 504 Gateway Timeout. Overpass
/// gives them while all its slots are taken.
const BUSY: [u16; 2] = [429, 504];

/// Gets a JSON answer as `get_json` does. After a status of `BUSY`, the request waits for the
/// next entry of `waits` and asks again. Without a wait left, the status is the error.
pub(crate) async fn get_json_with_backoff<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: reqwest::Url,
    waits: &[Duration],
) -> anyhow::Result<T> {
    let host = url.host_str().unwrap_or_default().to_owned();
    let mut waits = waits.iter();
    loop {
        let response = client
            .get(url.clone())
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
            bail!("request to {host}: HTTP status {status}{}", reason(&body));
        }
        let bytes = response
            .bytes()
            .await
            .with_context(|| format!("read the answer of {host}"))?;
        return serde_json::from_slice(&bytes)
            .with_context(|| format!("parse the answer of {host}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::server::{Reply, Server};

    fn client() -> reqwest::Client {
        http_client(Duration::from_millis(500)).unwrap()
    }

    async fn get(server: &Server, path: &str) -> anyhow::Result<Vec<u32>> {
        get_json(&client(), url(server.base(), path, &[])?).await
    }

    #[test]
    fn the_user_agent_names_glisr_and_holds_no_email_address() {
        assert!(USER_AGENT.starts_with("glisr/"));
        assert!(USER_AGENT.contains("https://"));
        assert!(!USER_AGENT.contains('@'));
    }

    #[test]
    fn the_url_encodes_the_parameters() {
        let encoded = url(
            "http://example.test",
            "/v1/search",
            &[("name", "Bad Ems&Co")],
        )
        .unwrap();
        assert_eq!(
            encoded.as_str(),
            "http://example.test/v1/search?name=Bad+Ems%26Co"
        );
        url("not a base", "/x", &[]).unwrap_err();
    }

    #[tokio::test]
    async fn a_good_answer_parses() {
        let server = Server::start(vec![("/ok", Reply::ok("[1, 2, 3]"))]).await;
        assert_eq!(get(&server, "/ok").await.unwrap(), [1, 2, 3]);
        assert!(server.requests()[0].starts_with("/ok"));
    }

    #[tokio::test]
    async fn a_status_500_is_an_error() {
        let server = Server::start(vec![("/", Reply::status(500))]).await;
        let text = format!("{:#}", get(&server, "/x").await.unwrap_err());
        assert!(text.contains("500"), "{text}");
    }

    #[tokio::test]
    async fn the_reason_of_an_error_answer_is_in_the_error() {
        let body = r#"{"error":true,"reason":"Daily API request limit exceeded"}"#;
        let server = Server::start(vec![("/", Reply::status(429).body(body))]).await;
        let text = format!("{:#}", get(&server, "/x").await.unwrap_err());
        assert!(text.contains("429 Too Many Requests"), "{text}");
        assert!(
            text.contains(": Daily API request limit exceeded"),
            "{text}"
        );
    }

    #[tokio::test]
    async fn a_status_429_is_an_error() {
        let server = Server::start(vec![("/", Reply::status(429))]).await;
        let text = format!("{:#}", get(&server, "/x").await.unwrap_err());
        assert!(text.contains("429"), "{text}");
    }

    #[tokio::test]
    async fn a_busy_service_gets_one_more_request_per_wait() {
        let server = Server::start(vec![
            ("/busy", Reply::status(504)),
            ("/", Reply::status(500)),
        ])
        .await;
        let waits = [Duration::from_millis(1); 2];
        let busy = url(server.base(), "/busy", &[]).unwrap();
        let error = get_json_with_backoff::<Vec<u32>>(&client(), busy, &waits)
            .await
            .unwrap_err();
        assert!(format!("{error:#}").contains("504"), "{error:#}");
        assert_eq!(server.requests().len(), 3);
        let broken = url(server.base(), "/broken", &[]).unwrap();
        get_json_with_backoff::<Vec<u32>>(&client(), broken, &waits)
            .await
            .unwrap_err();
        assert_eq!(server.requests().len(), 4);
    }

    #[tokio::test]
    async fn a_status_outside_2xx_is_an_error() {
        // Nominatim answers a blocked client with 629 and an HTML page.
        for status in [304, 629] {
            let server = Server::start(vec![("/", Reply::status(status).body("<html>"))]).await;
            let text = format!("{:#}", get(&server, "/x").await.unwrap_err());
            assert!(text.contains(&status.to_string()), "{text}");
            assert!(!text.contains("parse the answer"), "{text}");
        }
    }

    #[tokio::test]
    async fn a_bad_body_is_an_error() {
        let server = Server::start(vec![("/", Reply::ok("<html>not json</html>"))]).await;
        let text = format!("{:#}", get(&server, "/x").await.unwrap_err());
        assert!(text.contains("parse the answer"), "{text}");
    }

    #[tokio::test]
    async fn a_cut_body_is_an_error() {
        let server = Server::start(vec![("/", Reply::ok("[1, 2, 3]").cut_after(3))]).await;
        get(&server, "/x").await.unwrap_err();
    }

    #[tokio::test]
    async fn a_timeout_is_an_error() {
        let server =
            Server::start(vec![("/", Reply::ok("[1]").delay(Duration::from_secs(5)))]).await;
        let client = http_client(Duration::from_millis(100)).unwrap();
        let slow = url(server.base(), "/slow", &[]).unwrap();
        let error = get_json::<Vec<u32>>(&client, slow).await.unwrap_err();
        let text = format!("{error:#}");
        assert!(text.contains("request to 127.0.0.1"), "{text}");
        assert!(
            error
                .downcast_ref::<reqwest::Error>()
                .is_some_and(reqwest::Error::is_timeout),
            "{text}"
        );
    }
}
