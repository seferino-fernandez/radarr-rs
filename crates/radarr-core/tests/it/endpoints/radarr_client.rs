use std::assert_matches;

use radarr_core::{Config, Error, RadarrClient};

#[tokio::test]
async fn missing_api_key_is_rejected() {
    let err = RadarrClient::from_config(&Config::default()).unwrap_err();
    assert_matches!(err, Error::MissingApiKey);
}
