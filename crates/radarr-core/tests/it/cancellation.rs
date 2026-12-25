//! A client with a cancellation token: a request in progress runs to its end
//! and no further one is sent.

use std::assert_matches;

use radarr_core::{CancellationToken, Error, RadarrClient, SecretString};
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use crate::common;

/// A server that cancels a token while it answers the first `verb` request,
/// and a client stopped by that token.
///
/// Its two movie files, 101 and 205, belong to two movies, so deleting both
/// takes one lookup and two deletes.
#[expect(clippy::expect_used, reason = "the server's address and key are valid")]
async fn cancelling_on(verb: &str) -> (MockServer, RadarrClient) {
    let server = MockServer::start().await;
    let token = CancellationToken::new();
    let files = serde_json::json!([{"id": 101, "movieId": 1}, {"id": 205, "movieId": 2}]);
    for (served, body) in [("GET", files), ("DELETE", serde_json::json!({}))] {
        let answer = ResponseTemplate::new(200).set_body_json(body);
        let token = (served == verb).then(|| token.clone());
        Mock::given(method(served))
            .respond_with(move |_request: &Request| {
                if let Some(token) = &token {
                    token.cancel();
                }
                answer.clone()
            })
            .mount(&server)
            .await;
    }
    let client = RadarrClient::builder()
        .base_url(server.uri())
        .api_key(SecretString::from("cancellation-test-key"))
        .build()
        .expect("the test key builds a client")
        .with_cancellation(token);
    (server, client)
}

/// The method of each request `server` received, in order.
async fn sent(server: &MockServer) -> Vec<String> {
    let requests = server.received_requests().await.unwrap_or_default();
    requests
        .iter()
        .map(|request| request.method.to_string())
        .collect()
}

#[tokio::test]
async fn a_cancelled_client_sends_nothing_and_its_other_clones_still_do() {
    let (server, client) = common::server();
    server.fallback(radarr_core::testing::Canned::json(&serde_json::json!([])));
    let token = CancellationToken::new();
    let cancellable = client.clone().with_cancellation(token.clone());
    cancellable.tags().list().await.unwrap();

    token.cancel();

    assert_matches!(cancellable.tags().list().await, Err(Error::Cancelled));
    assert_eq!(server.requests().len(), 1);
    client.tags().list().await.unwrap();
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn a_cancel_during_the_lookup_sends_no_delete() {
    let (server, client) = cancelling_on("GET").await;

    let error = client
        .movie_files()
        .bulk_delete(vec![common::id(101), common::id(205)])
        .await
        .unwrap_err();

    assert_matches!(error, Error::Cancelled);
    assert_eq!(sent(&server).await, ["GET"]);
}

#[tokio::test]
async fn a_cancel_during_a_delete_finishes_it_and_sends_no_further_one() {
    let (server, client) = cancelling_on("DELETE").await;

    let error = client
        .movie_files()
        .bulk_delete(vec![common::id(101), common::id(205)])
        .await
        .unwrap_err();

    let Error::PartialBulkDelete {
        deleted_ids,
        source,
    } = error
    else {
        panic!("expected Error::PartialBulkDelete, got {error:?}");
    };
    assert_eq!(deleted_ids, [common::id(101)]);
    assert_matches!(*source, Error::Cancelled);
    assert_eq!(sent(&server).await, ["GET", "DELETE"]);
}
