//! Compile-time guarantees that a client can be shared across tasks and
//! threads.

use std::future::Future;

use reqwest::Method;

use super::RadarrClient;
use crate::models;

const _: () = {
    const fn assert<T: Send + Sync + Clone + 'static>() {}
    assert::<RadarrClient>();
};

/// Never called: it only has to compile, proving raw-request and handle
/// futures can be spawned on a multi-threaded runtime.
fn _request_futures_are_send(client: &RadarrClient, id: models::MovieId) {
    fn assert<F: Future + Send>(_: F) {}
    assert(
        client
            .request(Method::GET, ["api"])
            .send::<serde_json::Value>(),
    );
    assert(client.movies().get(id));
    assert(client.system().status());
    assert(client.commands().run("RssSync", None));
    assert(
        client
            .config()
            .set::<super::config::Host>(models::HostConfigResource::default()),
    );
    assert(client.providers::<crate::providers::Indexer>().update(
        models::IndexerResource::default(),
        crate::providers::ForceSave::No,
    ));
}
