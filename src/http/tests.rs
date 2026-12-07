//! The user agent, the query and the form encoding, the backoff on a busy service, and the
//! errors of a bad status, a bad body and a timeout.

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
async fn a_full_queue_with_502_gets_one_more_request_per_wait() {
    let server = Server::start(vec![("/", Reply::status(502))]).await;
    let waits = [Duration::from_millis(1); 2];
    let full = url(server.base(), "/full", &[]).unwrap();
    let error = get_json_with_backoff::<Vec<u32>>(&client(), full, &waits)
        .await
        .unwrap_err();
    assert!(format!("{error:#}").contains("502"), "{error:#}");
    assert_eq!(server.requests().len(), 3);
}

#[test]
fn the_form_encodes_as_the_query_of_a_url() {
    let parameters = [("data", "[out:json];nwr(around:5,1.5,-2);ü ~*")];
    let encoded = url("http://x", "", &parameters).unwrap();
    assert_eq!(form(&parameters), encoded.query().unwrap());
    assert_eq!(form(&[("a", "b"), ("c", "d e")]), "a=b&c=d+e");
}

#[tokio::test]
async fn a_form_posts_its_body_and_waits_while_busy() {
    let server = Server::start(vec![
        ("/busy", Reply::status(429)),
        ("/ok", Reply::ok("[7]")),
    ])
    .await;
    let waits = [Duration::from_millis(1)];
    let ok = reqwest::Url::parse(&format!("{}/ok", server.base())).unwrap();
    let answer: Vec<u32> = post_form_with_backoff(&client(), ok, &[("data", "a b")], &waits)
        .await
        .unwrap();
    assert_eq!(answer, [7]);
    assert!(server.heads()[0].starts_with("post /ok "));
    assert!(server.heads()[0].contains("content-type: application/x-www-form-urlencoded"));
    assert_eq!(server.bodies(), ["data=a+b"]);
    let busy = reqwest::Url::parse(&format!("{}/busy", server.base())).unwrap();
    let error = post_form_with_backoff::<Vec<u32>>(&client(), busy, &[], &waits)
        .await
        .unwrap_err();
    assert!(format!("{error:#}").contains("429"), "{error:#}");
    assert_eq!(server.requests().len(), 3);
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
    let server = Server::start(vec![("/", Reply::ok("[1]").delay(Duration::from_secs(5)))]).await;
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

#[test]
fn the_form_encoding_keeps_the_safe_bytes_and_its_length_needs_no_text() {
    let text = "nwr[\"name\"~\"Ä\"](around:500,50.9,10.3); a*b-c_d.e";
    let encoded = form_encoded(text);
    assert_eq!(
        encoded,
        "nwr%5B%22name%22%7E%22%C3%84%22%5D%28around%3A500%2C50.9%2C10.3%29%3B+a*b-c_d.e"
    );
    assert_eq!(form_encoded_len(text), encoded.len());
    assert_eq!(form_encoded(""), "");
}
