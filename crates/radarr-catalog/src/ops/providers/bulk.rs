//! The bulk edit and bulk delete some provider kinds have, and the settings a
//! bulk edit changes.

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
use crate::operation::{needs_change, needs_ids, needs_tag_pair, refused};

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
    /// The settings of [`ProviderEdit`] the kind has besides its tags, by field
    /// name.
    const SETTINGS: &'static [&'static str];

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
    /// Returns the ids of the providers of kind `K` to edit, or the error
    /// [`BulkCatalogueKind::bulk_edit`] returns for this edit.
    pub(super) fn typed_ids<K: BulkCatalogueKind>(
        &self,
    ) -> radarr_core::Result<Vec<ProviderId<K>>> {
        let settings = self.given_settings();
        if let Some(foreign) = settings.iter().find(|name| !K::SETTINGS.contains(name)) {
            return Err(refused(foreign, format!("does not apply to {}s", K::NOUN)));
        }
        needs_tag_pair(self.tags.is_some(), self.apply_tags.is_some())?;
        needs_ids("ids", &self.ids, &format!("{} to edit", K::NOUN))?;
        let ids = self
            .ids
            .iter()
            .map(|&id| provider_id::<K>("ids", id))
            .collect::<radarr_core::Result<_>>()?;
        needs_change(self.tags.is_some() || !settings.is_empty())?;
        Ok(ids)
    }

    /// The names of the settings given, besides the tags.
    fn given_settings(&self) -> Vec<&'static str> {
        macro_rules! given {
            ($($field:ident),+ $(,)?) => {
                [$((stringify!($field), self.$field.is_some())),+]
            };
        }
        given![
            enable,
            enable_rss,
            enable_automatic_search,
            enable_interactive_search,
            priority,
            remove_completed_downloads,
            remove_failed_downloads,
            enable_auto,
            root_folder_path,
            quality_profile_id,
            minimum_availability,
        ]
        .into_iter()
        .filter_map(|(name, given)| given.then_some(name))
        .collect()
    }
}

impl BulkCatalogueKind for Indexer {
    const BULK_VERBS: BulkVerbs = bulk_verbs!("indexers", "indexers");
    const SETTINGS: &'static [&'static str] = &[
        "enable_rss",
        "enable_automatic_search",
        "enable_interactive_search",
        "priority",
    ];
    #[cfg(feature = "cli")]
    type CliEditArgs = CliIndexerEditArgs;

    fn bulk_edit(edit: ProviderEdit) -> radarr_core::Result<IndexerBulkResource> {
        let ids = edit.typed_ids::<Self>()?;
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
    const SETTINGS: &'static [&'static str] = &[
        "enable",
        "priority",
        "remove_completed_downloads",
        "remove_failed_downloads",
    ];
    #[cfg(feature = "cli")]
    type CliEditArgs = CliDownloadClientEditArgs;

    fn bulk_edit(edit: ProviderEdit) -> radarr_core::Result<DownloadClientBulkResource> {
        let ids = edit.typed_ids::<Self>()?;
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
    const SETTINGS: &'static [&'static str] = &[
        "enable",
        "enable_auto",
        "root_folder_path",
        "quality_profile_id",
        "minimum_availability",
    ];
    #[cfg(feature = "cli")]
    type CliEditArgs = CliImportListEditArgs;

    fn bulk_edit(edit: ProviderEdit) -> radarr_core::Result<ImportListBulkResource> {
        let ids = edit.typed_ids::<Self>()?;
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
