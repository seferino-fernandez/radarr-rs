use radarr_core::models::{
    ApplyTags, DownloadClientBulkResource, ImportListBulkResource, IndexerBulkResource,
    MovieStatusType, QualityProfileId, TagId,
};
use radarr_core::providers::{
    BulkProviderKind, DownloadClient, ImportList, Indexer, ProviderId, ProviderKind,
};

use super::{CatalogueKind, Verb};
#[cfg(feature = "cli")]
use super::{CliDownloadClientEditArgs, CliImportListEditArgs, CliIndexerEditArgs};
use crate::operation::refused;

/// The verbs only bulk-capable kinds have.
#[derive(Clone, Copy, Debug)]
pub struct BulkVerbs {
    /// The verb that edits many providers.
    pub bulk_edit: Verb,
    /// The verb that deletes many providers.
    pub bulk_delete: Verb,
}

/// A provider kind with bulk edit and bulk delete.
pub trait BulkCatalogueKind: CatalogueKind + BulkProviderKind {
    /// Names and help of the kind's bulk operations.
    const BULK_VERBS: BulkVerbs;

    /// Builds the kind's bulk-edit body from the settings to change.
    ///
    /// # Errors
    ///
    /// Returns [`radarr_core::Error::InvalidInput`] when a setting does not
    /// apply to the kind, when only one of `tags` and `apply_tags` is given,
    /// when `ids` is empty or holds an id that is not positive, or when no
    /// setting would change.
    fn bulk_edit(edit: ProviderEdit) -> radarr_core::Result<Self::BulkEdit>;

    /// The CLI arguments of the kind's bulk edit.
    #[cfg(feature = "cli")]
    type CliEditArgs: clap::Args + clap::FromArgMatches + Into<ProviderEdit> + Send + 'static;
}

macro_rules! bulk_verbs {
    ($many:literal, $snake_many:literal) => {
        BulkVerbs {
            bulk_edit: Verb {
                name: concat!("bulk_edit_", $snake_many),
                long_about: None,
                title: concat!("Bulk edit ", $many),
                about: concat!("Change settings or tags of many ", $many, " at once"),
            },
            bulk_delete: Verb {
                name: concat!("bulk_delete_", $snake_many),
                long_about: None,
                title: concat!("Bulk delete ", $many),
                about: concat!("Delete many ", $many, " at once"),
            },
        }
    };
}

/// The settings a provider bulk edit changes; omitted settings stay as they
/// are. Which settings apply depends on the kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderEdit {
    /// Ids of the providers to edit.
    pub ids: Vec<i32>,
    /// Enable or disable download clients and import lists.
    pub enable: Option<bool>,
    /// Use indexers for RSS sync.
    pub enable_rss: Option<bool>,
    /// Use indexers for automatic searches.
    pub enable_automatic_search: Option<bool>,
    /// Use indexers for interactive searches.
    pub enable_interactive_search: Option<bool>,
    /// Priority of indexers and download clients; lower is preferred.
    pub priority: Option<i32>,
    /// Remove completed downloads from download clients after import.
    pub remove_completed_downloads: Option<bool>,
    /// Remove failed downloads from download clients.
    pub remove_failed_downloads: Option<bool>,
    /// Add import lists' movies automatically.
    pub enable_auto: Option<bool>,
    /// Root folder import lists add movies to.
    pub root_folder_path: Option<String>,
    /// Quality profile import lists add movies with.
    pub quality_profile_id: Option<QualityProfileId>,
    /// Minimum availability import lists add movies with.
    pub minimum_availability: Option<MovieStatusType>,
    /// Tag ids, combined as `apply_tags` says.
    pub tags: Option<Vec<TagId>>,
    /// How `tags` combine with each provider's tags.
    pub apply_tags: Option<ApplyTags>,
}

/// The typed id of a provider given by number in the argument `field`.
///
/// # Errors
///
/// Returns [`radarr_core::Error::InvalidInput`] naming `field`, without the
/// number, when it is not positive.
pub(super) fn provider_id<K: ProviderKind>(
    field: &'static str,
    id: i32,
) -> radarr_core::Result<ProviderId<K>> {
    ProviderId::<K>::try_from(id).map_err(|_error| refused(field, "not a positive identifier"))
}

impl ProviderEdit {
    /// Returns the typed ids, refusing a setting `K` does not have, `tags`
    /// without `apply_tags` or the reverse, and an empty or non-positive id.
    fn checked<K: BulkCatalogueKind>(
        &self,
        foreign: &[(&'static str, bool)],
    ) -> radarr_core::Result<Vec<ProviderId<K>>> {
        let noun = K::VERBS
            .list
            .name
            .trim_start_matches("list_")
            .replace('_', " ");
        if let Some((field, _)) = foreign.iter().find(|(_, given)| *given) {
            return Err(radarr_core::Error::InvalidInput {
                field,
                message: format!("{field} does not apply to {noun}"),
            });
        }
        if self.tags.is_some() != self.apply_tags.is_some() {
            return Err(radarr_core::Error::InvalidInput {
                field: "tags",
                message: "tags and apply_tags go together".to_owned(),
            });
        }
        if self.ids.is_empty() {
            return Err(radarr_core::Error::InvalidInput {
                field: "ids",
                message: format!("name at least one of the {noun} to edit"),
            });
        }
        self.ids
            .iter()
            .map(|&id| provider_id::<K>("ids", id))
            .collect()
    }
}

/// Whether each setting is given, by name.
macro_rules! given {
    ($edit:ident: $($field:ident),+) => {
        [$((stringify!($field), $edit.$field.is_some())),+]
    };
}

impl BulkCatalogueKind for Indexer {
    const BULK_VERBS: BulkVerbs = bulk_verbs!("indexers", "indexers");
    #[cfg(feature = "cli")]
    type CliEditArgs = CliIndexerEditArgs;

    fn bulk_edit(edit: ProviderEdit) -> radarr_core::Result<IndexerBulkResource> {
        let foreign = given!(edit: enable, remove_completed_downloads, remove_failed_downloads, enable_auto, root_folder_path, quality_profile_id, minimum_availability);
        let ids = edit.checked::<Self>(&foreign)?;
        unchanged(&[
            edit.enable_rss.is_some(),
            edit.enable_automatic_search.is_some(),
            edit.enable_interactive_search.is_some(),
            edit.priority.is_some(),
            edit.tags.is_some(),
        ])?;
        Ok(IndexerBulkResource {
            ids: Some(ids),
            tags: edit.tags,
            apply_tags: edit.apply_tags,
            enable_rss: edit.enable_rss,
            enable_automatic_search: edit.enable_automatic_search,
            enable_interactive_search: edit.enable_interactive_search,
            priority: edit.priority,
            ..IndexerBulkResource::default()
        })
    }
}

impl BulkCatalogueKind for DownloadClient {
    const BULK_VERBS: BulkVerbs = bulk_verbs!("download clients", "download_clients");
    #[cfg(feature = "cli")]
    type CliEditArgs = CliDownloadClientEditArgs;

    fn bulk_edit(edit: ProviderEdit) -> radarr_core::Result<DownloadClientBulkResource> {
        let foreign = given!(edit: enable_rss, enable_automatic_search, enable_interactive_search, enable_auto, root_folder_path, quality_profile_id, minimum_availability);
        let ids = edit.checked::<Self>(&foreign)?;
        unchanged(&[
            edit.enable.is_some(),
            edit.priority.is_some(),
            edit.remove_completed_downloads.is_some(),
            edit.remove_failed_downloads.is_some(),
            edit.tags.is_some(),
        ])?;
        Ok(DownloadClientBulkResource {
            ids: Some(ids),
            tags: edit.tags,
            apply_tags: edit.apply_tags,
            enable: edit.enable,
            priority: edit.priority,
            remove_completed_downloads: edit.remove_completed_downloads,
            remove_failed_downloads: edit.remove_failed_downloads,
            ..DownloadClientBulkResource::default()
        })
    }
}

impl BulkCatalogueKind for ImportList {
    const BULK_VERBS: BulkVerbs = bulk_verbs!("import lists", "import_lists");
    #[cfg(feature = "cli")]
    type CliEditArgs = CliImportListEditArgs;

    fn bulk_edit(edit: ProviderEdit) -> radarr_core::Result<ImportListBulkResource> {
        let foreign = given!(edit: enable_rss, enable_automatic_search, enable_interactive_search, priority, remove_completed_downloads, remove_failed_downloads);
        let ids = edit.checked::<Self>(&foreign)?;
        unchanged(&[
            edit.enable.is_some(),
            edit.enable_auto.is_some(),
            edit.root_folder_path.is_some(),
            edit.quality_profile_id.is_some(),
            edit.minimum_availability.is_some(),
            edit.tags.is_some(),
        ])?;
        Ok(ImportListBulkResource {
            ids: Some(ids),
            tags: edit.tags,
            apply_tags: edit.apply_tags,
            enabled: edit.enable,
            enable_auto: edit.enable_auto,
            root_folder_path: edit.root_folder_path,
            quality_profile_id: edit.quality_profile_id,
            minimum_availability: edit.minimum_availability,
            ..ImportListBulkResource::default()
        })
    }
}

fn unchanged(given: &[bool]) -> radarr_core::Result<()> {
    if given.contains(&true) {
        Ok(())
    } else {
        Err(radarr_core::Error::InvalidInput {
            field: "ids",
            message: "name at least one setting to change".to_owned(),
        })
    }
}
