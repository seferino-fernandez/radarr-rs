use std::collections::BTreeMap;
use std::future::{Future, ready};

use radarr_catalog::{Operation, Policy, Spec, views};
use radarr_core::{Error, RadarrClient};

use crate::common;

/// A write that succeeds with a result JSON cannot hold: a map without text
/// keys.
struct Unserializable;

impl Operation for Unserializable {
    type Params = ();
    type Output = BTreeMap<Vec<u8>, u8>;
    const SPEC: Spec = Spec::new(
        "create_unserializable",
        "Create unserializable",
        "Succeed with a result JSON cannot hold",
        Policy::CLOSED_CREATE,
        views::RECEIPT,
    );

    fn call(
        _client: &RadarrClient,
        (): (),
    ) -> impl Future<Output = radarr_core::Result<Self::Output>> + Send {
        ready(Ok(BTreeMap::from([(vec![1], 1)])))
    }
}

#[tokio::test]
async fn a_result_json_cannot_hold_is_not_an_input_error() {
    let (_server, client) = common::start();

    let error = Unserializable::handle(&client, ()).await.unwrap_err();

    assert!(
        matches!(
            error,
            Error::Deserialization {
                endpoint: "create_unserializable",
                ..
            }
        ),
        "{error:?}"
    );
}
