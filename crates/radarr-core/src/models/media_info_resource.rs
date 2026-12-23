//! Technical media info (audio/video stream details) for a movie file.

use crate::models;
use serde::{Deserialize, Serialize};

/// Audio and video stream details extracted from a movie file.
#[serde_with::skip_serializing_none]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfoResource {
    /// Radarr's database id for this media info record.
    pub id: Option<i32>,
    /// The audio bitrate, in bits per second.
    pub audio_bitrate: Option<i64>,
    /// The number of audio channels.
    pub audio_channels: Option<f64>,
    /// The audio codec.
    pub audio_codec: Option<String>,
    /// The audio track languages.
    pub audio_languages: Option<String>,
    /// The number of audio streams in the file.
    pub audio_stream_count: Option<i32>,
    /// The video bit depth (e.g. 8 or 10).
    pub video_bit_depth: Option<i32>,
    /// The video bitrate, in bits per second.
    pub video_bitrate: Option<i64>,
    /// The video codec.
    pub video_codec: Option<String>,
    /// The video frame rate, in frames per second.
    pub video_fps: Option<f64>,
    /// The video's dynamic range (e.g. HDR10, Dolby Vision).
    pub video_dynamic_range: Option<String>,
    /// The specific dynamic range type/profile.
    pub video_dynamic_range_type: Option<String>,
    /// The video resolution (e.g. `1920x1080`).
    pub resolution: Option<String>,
    /// The media's run time.
    pub run_time: Option<String>,
    /// The video scan type (e.g. progressive, interlaced).
    pub scan_type: Option<String>,
    /// The embedded subtitle tracks.
    pub subtitles: Option<String>,
    /// Server fields this model doesn't type, kept so a GET-then-PUT round trip
    /// doesn't drop them. Serialized back as top-level keys of this object.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "models::UnknownFields::is_empty"
    )]
    pub extra: models::UnknownFields,
}
