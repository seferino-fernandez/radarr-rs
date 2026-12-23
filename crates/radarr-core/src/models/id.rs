//! Validated identifiers for persisted Radarr resources.
//!
//! Radarr numbers persisted rows from 1. An optional model field reads the
//! `0` Radarr sends for "not set" as absent; anywhere else a value of 0 or
//! below is rejected.

use serde::{Deserialize, Deserializer};

/// Reads an optional identifier, treating `0` and `null` as absent.
///
/// Use it as `#[serde(default, deserialize_with = "...")]` on an
/// `Option<SomeId>` field.
///
/// # Errors
///
/// Returns a deserializer error when the value is not a 32-bit integer, or
/// when `T` rejects it (every identifier type rejects a negative value).
pub(crate) fn deserialize_optional_id<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    match Option::<i32>::deserialize(deserializer)? {
        None | Some(0) => Ok(None),
        Some(value) => {
            T::deserialize(serde::de::value::I32Deserializer::<D::Error>::new(value)).map(Some)
        }
    }
}

/// Defines a positive `i32` identifier newtype.
///
/// `define_id!(Name, "field_name", "Doc sentence.");` generates the type with
/// `TryFrom<i32>` (rejecting 0 and below as [`crate::Error::InvalidInput`]
/// naming `field_name`), `get`, `From<Name> for i32`, `Display`, `FromStr`,
/// a validating `Deserialize`, a transparent `Serialize`, and behind the
/// `schema` and `clap` features a `JsonSchema` with `minimum: 1` and a clap
/// value parser.
macro_rules! define_id {
    ($name:ident, $field:literal, $docs:literal) => {
        #[doc = $docs]
        ///
        /// Always positive: [`TryFrom<i32>`] rejects 0 and below.
        #[derive(
            Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, ::serde::Serialize,
        )]
        #[serde(transparent)]
        pub struct $name(i32);

        impl $name {
            /// Returns the positive integer identifier.
            #[must_use]
            pub const fn get(self) -> i32 {
                self.0
            }
        }

        impl ::std::convert::TryFrom<i32> for $name {
            type Error = $crate::Error;

            fn try_from(value: i32) -> ::std::result::Result<Self, Self::Error> {
                if value <= 0 {
                    return Err($crate::Error::InvalidInput {
                        field: $field,
                        message: format!("{value} is not a positive identifier"),
                    });
                }
                Ok(Self(value))
            }
        }

        impl ::std::convert::From<$name> for i32 {
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                ::std::fmt::Display::fmt(&self.0, formatter)
            }
        }

        impl ::std::str::FromStr for $name {
            type Err = $crate::Error;

            fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
                let parsed = value
                    .trim()
                    .parse::<i32>()
                    .map_err(|_| $crate::Error::InvalidInput {
                        field: $field,
                        message: format!("{value:?} is not a positive 32-bit integer"),
                    })?;
                Self::try_from(parsed)
            }
        }

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(
                deserializer: D,
            ) -> ::std::result::Result<Self, D::Error> {
                let value = <i32 as ::serde::Deserialize>::deserialize(deserializer)?;
                Self::try_from(value).map_err(::serde::de::Error::custom)
            }
        }

        #[cfg(feature = "schema")]
        impl ::schemars::JsonSchema for $name {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> ::std::borrow::Cow<'static, str> {
                ::std::borrow::Cow::Borrowed(stringify!($name))
            }

            fn json_schema(_generator: &mut ::schemars::SchemaGenerator) -> ::schemars::Schema {
                ::schemars::json_schema!({
                    "type": "integer",
                    "format": "int32",
                    "minimum": 1,
                })
            }
        }

        #[cfg(feature = "clap")]
        impl ::clap::builder::ValueParserFactory for $name {
            type Parser = fn(&str) -> ::std::result::Result<$name, $crate::Error>;

            fn value_parser() -> Self::Parser {
                <$name as ::std::str::FromStr>::from_str
            }
        }
    };
}

define_id!(MovieId, "movie_id", "Identifier of a movie in the library.");
define_id!(
    MovieFileId,
    "movie_file_id",
    "Identifier of a movie file on disk."
);
define_id!(
    CollectionId,
    "collection_id",
    "Identifier of a movie collection."
);
define_id!(TagId, "tag_id", "Identifier of a tag.");
define_id!(
    QualityProfileId,
    "quality_profile_id",
    "Identifier of a quality profile."
);
define_id!(
    TmdbId,
    "tmdb_id",
    "Identifier of an entry on The Movie Database (TMDB)."
);
define_id!(BackupId, "backup_id", "Identifier of a backup archive.");
define_id!(
    BlocklistId,
    "blocklist_id",
    "Identifier of a blocklisted release."
);
define_id!(
    CommandId,
    "command_id",
    "Identifier of a queued or finished command."
);
define_id!(HistoryId, "history_id", "Identifier of a history record.");
define_id!(
    QueueItemId,
    "queue_item_id",
    "Identifier of an item in the download queue."
);
define_id!(TaskId, "task_id", "Identifier of a scheduled task.");
define_id!(LogId, "log_id", "Identifier of a log entry.");
define_id!(
    CustomFilterId,
    "custom_filter_id",
    "Identifier of a saved custom filter."
);

define_id!(
    AutoTaggingId,
    "auto_tagging_id",
    "Identifier of an auto-tagging rule."
);
define_id!(
    CustomFormatId,
    "custom_format_id",
    "Identifier of a custom format."
);
define_id!(
    DelayProfileId,
    "delay_profile_id",
    "Identifier of a delay profile."
);
define_id!(
    DownloadClientId,
    "download_client_id",
    "Identifier of a download client."
);
define_id!(
    ImportListId,
    "import_list_id",
    "Identifier of an import list."
);
define_id!(
    ImportListExclusionId,
    "import_list_exclusion_id",
    "Identifier of an import list exclusion."
);
define_id!(IndexerId, "indexer_id", "Identifier of an indexer.");
define_id!(
    MetadataId,
    "metadata_id",
    "Identifier of a metadata consumer."
);
define_id!(
    NotificationId,
    "notification_id",
    "Identifier of a notification connection."
);
define_id!(
    QualityDefinitionId,
    "quality_definition_id",
    "Identifier of a quality definition."
);
define_id!(
    ReleaseProfileId,
    "release_profile_id",
    "Identifier of a release profile."
);
define_id!(
    RemotePathMappingId,
    "remote_path_mapping_id",
    "Identifier of a remote path mapping."
);
define_id!(
    RootFolderId,
    "root_folder_id",
    "Identifier of a root folder."
);
define_id!(
    ConfigId,
    "config_id",
    "Identifier of a settings singleton; Radarr stores each one as row 1."
);

define_id!(
    SpecificationId,
    "specification_id",
    "Identifier of a specification inside an auto-tagging rule or custom format."
);
define_id!(
    ProfileItemId,
    "profile_item_id",
    "Identifier of an entry inside a quality profile; Radarr numbers quality groups from 1000."
);

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::{MovieId, QualityProfileId, deserialize_optional_id};
    use crate::Error;

    #[derive(Debug, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Holder {
        #[serde(default, deserialize_with = "deserialize_optional_id")]
        quality_profile_id: Option<QualityProfileId>,
    }

    #[test]
    fn zero_and_negative_ids_are_rejected() {
        for value in [0, -1, i32::MIN] {
            let Err(Error::InvalidInput { field, .. }) = MovieId::try_from(value) else {
                panic!("{value} was accepted");
            };
            assert_eq!(field, "movie_id");
        }
        assert_eq!(MovieId::try_from(7).map(MovieId::get).ok(), Some(7));
    }

    #[test]
    fn an_optional_id_of_zero_decodes_as_absent() {
        let decode = |json: &str| {
            serde_json::from_str::<Holder>(json)
                .unwrap()
                .quality_profile_id
                .map(QualityProfileId::get)
        };
        assert_eq!(decode(r#"{"qualityProfileId":0}"#), None);
        assert_eq!(decode(r#"{"qualityProfileId":null}"#), None);
        assert_eq!(decode("{}"), None);
        assert_eq!(decode(r#"{"qualityProfileId":4}"#), Some(4));
    }

    #[test]
    fn a_negative_optional_id_is_a_decode_error() {
        serde_json::from_str::<Holder>(r#"{"qualityProfileId":-3}"#).unwrap_err();
    }

    #[test]
    fn a_required_id_rejects_zero_when_decoding() {
        serde_json::from_str::<MovieId>("0").unwrap_err();
        assert_eq!(serde_json::from_str::<MovieId>("12").unwrap().get(), 12);
        assert_eq!(
            serde_json::to_string(&MovieId::try_from(12).unwrap()).unwrap(),
            "12"
        );
    }

    #[test]
    fn ids_parse_and_display_as_plain_integers() {
        let id: MovieId = " 42 ".parse().unwrap();
        assert_eq!(id.to_string(), "42");
        "0".parse::<MovieId>().unwrap_err();
        "abc".parse::<MovieId>().unwrap_err();
    }

    #[cfg(feature = "schema")]
    #[test]
    fn the_schema_requires_a_positive_integer() {
        let schema = schemars::schema_for!(MovieId);
        assert_eq!(schema.get("type"), Some(&serde_json::json!("integer")));
        assert_eq!(schema.get("minimum"), Some(&serde_json::json!(1)));
    }

    #[cfg(feature = "clap")]
    #[test]
    fn clap_parses_a_positive_id_and_rejects_zero() {
        let command = clap::Command::new("t")
            .arg(clap::Arg::new("id").value_parser(clap::value_parser!(MovieId)));
        let matches = command.clone().try_get_matches_from(["t", "9"]).unwrap();
        assert_eq!(matches.get_one::<MovieId>("id").map(|id| id.get()), Some(9));
        command.try_get_matches_from(["t", "0"]).unwrap_err();
    }
}
