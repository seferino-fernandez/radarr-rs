//! One file to import with Radarr's `ManualImport` command.

use crate::models;
use serde::Serialize;

/// One file in a `ManualImport` command body, with the movie and release details to record.
///
/// Pass these to
/// [`Commands::manual_import`](crate::client::Commands::manual_import).
/// This is a request-only shape (Radarr's `ManualImportFile`), so it is
/// serialized but never read back from a response. Build one from a
/// manual-import candidate or a reprocessed item with [`From`].
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualImportFile {
    /// The file's full path on disk.
    pub path: Option<String>,
    /// The name of the folder the file was found in, which Radarr parses for
    /// release details the file name lacks.
    pub folder_name: Option<String>,
    /// The id of the movie to import the file to.
    pub movie_id: Option<models::MovieId>,
    /// The quality to record for the file.
    pub quality: Option<models::QualityModel>,
    /// The languages to record for the file.
    pub languages: Option<Vec<models::Language>>,
    /// The release group to record for the file.
    pub release_group: Option<String>,
    /// The indexer flags of the release the file came from.
    pub indexer_flags: Option<i32>,
    /// The download client's id for the download the file came from, so
    /// Radarr can finish tracking that download.
    pub download_id: Option<String>,
}

/// Maps an item as `GET /manualimport` or `POST /manualimport` returns it.
///
/// Both shapes deserialize into [`ManualImportReprocessResource`](models::ManualImportReprocessResource);
/// a candidate's `folderName` lands in its `extra` map and is carried over
/// from there. The movie id comes from `movieId`, or else from `movie.id`
/// (candidates carry only the movie, and Radarr echoes an unset `movieId`
/// as `0`).
impl From<models::ManualImportReprocessResource> for ManualImportFile {
    fn from(item: models::ManualImportReprocessResource) -> Self {
        let folder_name = item
            .extra
            .get("folderName")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        Self {
            path: item.path,
            folder_name,
            movie_id: item
                .movie_id
                .or_else(|| item.movie.and_then(|movie| movie.id)),
            quality: item.quality,
            languages: item.languages,
            release_group: item.release_group,
            indexer_flags: item.indexer_flags,
            download_id: item.download_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ManualImportFile;
    use crate::models::ManualImportReprocessResource;

    fn item(json: serde_json::Value) -> ManualImportFile {
        serde_json::from_value::<ManualImportReprocessResource>(json)
            .unwrap()
            .into()
    }

    #[test]
    fn candidate_maps_movie_id_from_movie_and_keeps_folder_name() {
        let file = item(serde_json::json!({
            "id": 1,
            "path": "/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv",
            "relativePath": "Heat.1995.1080p.mkv",
            "folderName": "Heat.1995.1080p",
            "name": "Heat.1995.1080p",
            "size": 1024,
            "movie": { "id": 12, "title": "Heat", "tmdbId": 949 },
            "releaseGroup": "GRP",
            "languages": [{ "id": 1, "name": "English" }],
            "indexerFlags": 0,
            "downloadId": "ABC123",
            "rejections": []
        }));
        assert_eq!(file.movie_id.map(i32::from), Some(12));
        assert_eq!(file.folder_name.as_deref(), Some("Heat.1995.1080p"));
        assert_eq!(
            serde_json::to_value(&file).unwrap(),
            serde_json::json!({
                "path": "/downloads/Heat.1995.1080p/Heat.1995.1080p.mkv",
                "folderName": "Heat.1995.1080p",
                "movieId": 12,
                "languages": [{ "id": 1, "name": "English" }],
                "releaseGroup": "GRP",
                "indexerFlags": 0,
                "downloadId": "ABC123"
            })
        );
    }

    #[test]
    fn movie_id_wins_over_movie_and_unset_zero_falls_back() {
        let explicit = item(serde_json::json!({
            "path": "/downloads/a.mkv", "movieId": 7, "movie": { "id": 12 }
        }));
        assert_eq!(explicit.movie_id.map(i32::from), Some(7));
        let unset = item(serde_json::json!({
            "path": "/downloads/a.mkv", "movieId": 0, "movie": { "id": 12 }
        }));
        assert_eq!(unset.movie_id.map(i32::from), Some(12));
        let missing = item(serde_json::json!({ "path": "/downloads/a.mkv" }));
        assert_eq!(missing.movie_id, None);
    }
}
