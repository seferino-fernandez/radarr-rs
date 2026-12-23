//! Synthetic decoding payloads shaped like Radarr v3 API responses.
//!
//! These are generated library movies and blocklist records, not captured responses.
//! Payload construction and JSON serialization happen once, outside timed iterations.

// The fully populated movie template exceeds the default JSON macro recursion limit.
#![recursion_limit = "256"]

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use radarr_core::models;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BlocklistIds {
    records: Option<Vec<BlocklistId>>,
    total_records: Option<i32>,
}

#[derive(Deserialize)]
struct BlocklistId {
    id: Option<i32>,
}

fn quality() -> Value {
    json!({
        "quality": {"id": 7, "name": "Bluray-1080p", "source": "bluray",
                    "resolution": 1080, "modifier": "none"},
        "revision": {"version": 1, "real": 0, "isRepack": false}
    })
}

fn custom_formats() -> Value {
    json!([
        {"id": 1, "name": "Surround", "includeCustomFormatWhenRenaming": false,
         "specifications": [{"id": 1, "name": "Surround audio",
            "implementation": "ReleaseTitleSpecification", "implementationName": "Release Title",
            "infoLink": "https://example.invalid/formats", "negate": false, "required": true,
            "fields": [{"order": 0, "name": "value", "label": "Regular Expression",
                        "value": "DTS|DDP", "type": "textbox", "advanced": false}], "presets": []}]},
        {"id": 2, "name": "HEVC", "includeCustomFormatWhenRenaming": true,
         "specifications": [{"id": 2, "name": "HEVC video",
            "implementation": "ReleaseTitleSpecification", "implementationName": "Release Title",
            "infoLink": "https://example.invalid/formats", "negate": false, "required": true,
            "fields": [{"order": 0, "name": "value", "label": "Regular Expression",
                        "value": "HEVC|x265", "type": "textbox", "advanced": false}], "presets": []}]}
    ])
}

fn movie_template() -> Value {
    json!({
        "id": 1, "title": "Synthetic Movie", "originalTitle": "Synthetic Movie",
        "originalLanguage": {"id": 1, "name": "English"},
        "alternateTitles": [
            {"id": 1, "sourceType": "tmdb", "movieMetadataId": 1,
             "title": "Alternate Movie", "cleanTitle": "alternatemovie"},
            {"id": 2, "sourceType": "tmdb", "movieMetadataId": 1,
             "title": "Another Title", "cleanTitle": "anothertitle"}
        ],
        "secondaryYear": 2021, "secondaryYearSourceId": 1, "sortTitle": "synthetic movie",
        "sizeOnDisk": 8_000_000_000_u64, "status": "released",
        "overview": "A synthetic adventure follows a small crew across an unfamiliar landscape. They discover a mystery, work together to solve it, and return home with a new perspective.",
        "inCinemas": "2020-01-01T00:00:00Z", "physicalRelease": "2020-04-01T00:00:00Z",
        "digitalRelease": "2020-03-01T00:00:00Z", "releaseDate": "2020-01-01T00:00:00Z",
        "physicalReleaseNote": "Confirmed",
        "images": [
            {"coverType": "poster", "url": "/MediaCover/1/poster.jpg", "remoteUrl": "https://example.invalid/poster.jpg"},
            {"coverType": "fanart", "url": "/MediaCover/1/fanart.jpg", "remoteUrl": "https://example.invalid/fanart.jpg"},
            {"coverType": "banner", "url": "/MediaCover/1/banner.jpg", "remoteUrl": "https://example.invalid/banner.jpg"}
        ],
        "website": "https://example.invalid/movie", "remotePoster": "https://example.invalid/poster.jpg",
        "year": 2020, "youTubeTrailerId": "synthetic", "studio": "Example Studio",
        "path": "/movies/Synthetic Movie", "qualityProfileId": 1, "hasFile": true,
        "movieFileId": 1, "monitored": true, "minimumAvailability": "released",
        "isAvailable": true, "folderName": "Synthetic Movie (2020)", "runtime": 120,
        "cleanTitle": "syntheticmovie", "imdbId": "tt0000001", "tmdbId": 1,
        "titleSlug": "synthetic-movie", "rootFolderPath": "/movies", "folder": "Synthetic Movie (2020)",
        "certification": "PG-13", "genres": ["Adventure", "Drama", "Science Fiction"],
        "keywords": ["journey", "discovery"], "tags": [1, 2], "added": "2025-01-01T00:00:00Z",
        "addOptions": {"ignoreEpisodesWithFiles": false, "ignoreEpisodesWithoutFiles": false,
                       "monitor": "movieOnly", "searchForMovie": true, "addMethod": "manual"},
        "ratings": {
            "imdb": {"votes": 120_000, "value": 7.5, "type": "user"},
            "tmdb": {"votes": 5000, "value": 7.2, "type": "user"},
            "metacritic": {"votes": 45, "value": 72.0, "type": "critic"},
            "rottenTomatoes": {"votes": 250, "value": 85.0, "type": "critic"},
            "trakt": {"votes": 1000, "value": 7.3, "type": "user"}
        },
        "movieFile": {
            "id": 1, "movieId": 1, "relativePath": "Synthetic.Movie.2020.1080p.mkv",
            "path": "/movies/Synthetic Movie/Synthetic.Movie.2020.1080p.mkv",
            "size": 8_000_000_000_u64, "dateAdded": "2025-01-02T00:00:00Z",
            "sceneName": "Synthetic.Movie.2020.1080p.BluRay.DTS.x265-Example",
            "releaseGroup": "Example", "edition": "Theatrical",
            "languages": [{"id": 1, "name": "English"}], "quality": quality(),
            "customFormats": custom_formats(), "customFormatScore": 200, "indexerFlags": 0,
            "mediaInfo": {"id": 1, "audioBitrate": 1_509_000, "audioChannels": 5.1,
                "audioCodec": "DTS", "audioLanguages": "English", "audioStreamCount": 1,
                "videoBitDepth": 10, "videoBitrate": 8_000_000, "videoCodec": "HEVC",
                "videoFps": 23.976, "videoDynamicRange": "SDR", "videoDynamicRangeType": "SDR",
                "resolution": "1920x1080", "runTime": "02:00:00", "scanType": "Progressive",
                "subtitles": "English / French"},
            "originalFilePath": "/downloads/Synthetic.Movie.2020.1080p.mkv",
            "qualityCutoffNotMet": false
        },
        "collection": {"title": "Synthetic Collection", "tmdbId": 100},
        "popularity": 25.5, "lastSearchTime": "2025-01-01T01:00:00Z",
        "statistics": {"movieFileCount": 1, "sizeOnDisk": 8_000_000_000_u64,
            "releaseGroups": ["Example"], "movieFileQualities": [
                {"id": 7, "name": "Bluray-1080p", "source": "bluray", "resolution": 1080, "modifier": "none"}
            ]}
    })
}

#[expect(
    clippy::expect_used,
    reason = "The synthetic template is always a JSON object"
)]
fn movie(template: &Value, id: i32) -> Value {
    let mut value = template.clone();
    let object = value.as_object_mut().expect("movie template object");
    object.insert("id".into(), json!(id));
    object.insert("tmdbId".into(), json!(id));
    object.insert("title".into(), json!(format!("Synthetic Movie {id}")));
    object.insert(
        "path".into(),
        json!(format!("/movies/Synthetic Movie {id}")),
    );
    value
}

#[expect(
    clippy::expect_used,
    reason = "Fixed synthetic benchmark fixtures must serialize and decode"
)]
fn decode(c: &mut Criterion) {
    let template = movie_template();
    let movies: Vec<_> = (1..=2000).map(|id| movie(&template, id)).collect();
    let movies = serde_json::to_vec(&movies).expect("serialize movies");
    let records: Vec<_> = (1..=250)
        .map(|id| {
            json!({
                "id": id, "movieId": id, "sourceTitle": format!("Synthetic.Movie.{id}.1080p"),
                "languages": [{"id": 1, "name": "English"}], "quality": quality(),
                "customFormats": custom_formats(), "date": "2025-01-03T00:00:00Z",
                "protocol": "torrent", "indexer": "Example Indexer",
                "message": "Download failed", "movie": movie(&template, id)
            })
        })
        .collect();
    let page = serde_json::to_vec(&json!({
        "page": 1, "pageSize": 250, "sortKey": "date", "sortDirection": "descending",
        "totalRecords": 250, "records": records
    }))
    .expect("serialize blocklist page");

    // Validate both full shapes and the projection before collecting timing samples.
    let decoded: Vec<models::MovieResource> =
        serde_json::from_slice(&movies).expect("decode movies");
    assert_eq!(decoded.len(), 2000);
    let full: models::Page<models::BlocklistResource> =
        serde_json::from_slice(&page).expect("decode full blocklist");
    let ids: BlocklistIds = serde_json::from_slice(&page).expect("decode blocklist ids");
    assert_eq!(ids.total_records, full.total_records);
    assert_eq!(
        ids.records
            .expect("projection records")
            .into_iter()
            .map(|r| r.id)
            .collect::<Vec<_>>(),
        full.records
            .into_iter()
            .map(|r| r.id.map(i32::from))
            .collect::<Vec<_>>()
    );
    drop(decoded);

    c.bench_function("movies_2000/decode", |b| {
        b.iter(|| {
            serde_json::from_slice::<Vec<models::MovieResource>>(black_box(&movies))
                .expect("decode movies")
        });
    });
    c.bench_function("blocklist_page_250/decode_full", |b| {
        b.iter(|| {
            serde_json::from_slice::<models::Page<models::BlocklistResource>>(black_box(&page))
                .expect("decode full blocklist")
        });
    });
    c.bench_function("blocklist_page_250/decode_ids", |b| {
        b.iter(|| {
            serde_json::from_slice::<BlocklistIds>(black_box(&page)).expect("decode blocklist ids")
        });
    });
}

criterion_group!(benches, decode);
criterion_main!(benches);
