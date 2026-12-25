//! The CLI arguments of the provider operations, one command group per kind.

use std::io::Read;

use serde_json::Value;

use radarr_core::models::{
    ApplyTags, DownloadClientId, ImportListId, IndexerId, MovieStatusType, QualityProfileId, TagId,
};
use radarr_core::providers::ProviderId;

use super::{
    BulkCatalogueKind, BulkDelete, BulkEdit, CatalogueKind, Create, Delete, Get, List,
    ProviderEdit, Schema, Test, TestAll, Update,
};
use crate::Failure;
use crate::cli::{CliOperation, NoArgs, read_json};

/// Parses a positive provider id.
fn parse_id<I: TryFrom<i32, Error = radarr_core::Error>>(value: &str) -> Result<I, String> {
    let number: i32 = value
        .trim()
        .parse()
        .map_err(|_parse| format!("{value:?} is not a positive 32-bit integer"))?;
    I::try_from(number).map_err(|error| error.to_string())
}

/// Arguments naming one provider.
#[derive(Clone, Debug, clap::Args)]
pub struct CliProviderIdArgs<
    I: TryFrom<i32, Error = radarr_core::Error> + Clone + Send + Sync + 'static,
> {
    /// Provider id.
    #[arg(value_parser = parse_id::<I>)]
    pub id: I,
}

/// Arguments naming many providers.
#[derive(Clone, Debug, clap::Args)]
pub struct CliProviderIdsArgs<
    I: TryFrom<i32, Error = radarr_core::Error> + Clone + Send + Sync + 'static,
> {
    /// Provider ids.
    #[arg(long, required = true, value_delimiter = ',', value_parser = parse_id::<I>)]
    pub ids: Vec<I>,
}

/// Arguments of a schema listing.
#[derive(Clone, Debug, clap::Args)]
pub struct CliProviderSchemaArgs {
    /// Show only this implementation's template, as the object `create` takes; matched case-insensitively.
    #[arg(long)]
    pub implementation: Option<String>,
}

/// Arguments of a new provider.
#[derive(Clone, Debug, clap::Args)]
pub struct CliProviderBodyArgs {
    /// JSON file with the whole provider, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
    /// Save even when Radarr's connection test fails.
    #[arg(long)]
    pub force_save: bool,
}

/// Arguments replacing a provider.
#[derive(Clone, Debug, clap::Args)]
pub struct CliProviderUpdateArgs<
    I: TryFrom<i32, Error = radarr_core::Error> + Clone + Send + Sync + 'static,
> {
    /// Provider id.
    #[arg(value_parser = parse_id::<I>)]
    pub id: I,
    /// JSON file with the whole provider, or `-` for stdin.
    #[arg(long, value_name = "PATH")]
    pub file: String,
    /// Save even when Radarr's connection test fails.
    #[arg(long)]
    pub force_save: bool,
}

/// Arguments editing many indexers.
#[derive(Clone, Debug, clap::Args)]
pub struct CliIndexerEditArgs {
    /// Indexer ids.
    #[arg(long, required = true, value_delimiter = ',')]
    pub ids: Vec<IndexerId>,
    /// Use the indexers for RSS sync.
    #[arg(long)]
    pub enable_rss: Option<bool>,
    /// Use the indexers for automatic searches.
    #[arg(long)]
    pub enable_automatic_search: Option<bool>,
    /// Use the indexers for interactive searches.
    #[arg(long)]
    pub enable_interactive_search: Option<bool>,
    /// Priority; lower is preferred.
    #[arg(long)]
    pub priority: Option<i32>,
    /// Tag ids, combined as `--apply-tags` says; give both or neither.
    #[arg(long, value_delimiter = ',')]
    pub tags: Option<Vec<TagId>>,
    /// How `--tags` combine with each indexer's tags.
    #[arg(long)]
    pub apply_tags: Option<ApplyTags>,
}

impl From<CliIndexerEditArgs> for ProviderEdit {
    fn from(args: CliIndexerEditArgs) -> Self {
        Self {
            ids: args.ids.into_iter().map(i32::from).collect(),
            enable_rss: args.enable_rss,
            enable_automatic_search: args.enable_automatic_search,
            enable_interactive_search: args.enable_interactive_search,
            priority: args.priority,
            tags: args.tags,
            apply_tags: args.apply_tags,
            ..Self::default()
        }
    }
}

/// Arguments editing many download clients.
#[derive(Clone, Debug, clap::Args)]
pub struct CliDownloadClientEditArgs {
    /// Download client ids.
    #[arg(long, required = true, value_delimiter = ',')]
    pub ids: Vec<DownloadClientId>,
    /// Enable or disable the download clients.
    #[arg(long)]
    pub enable: Option<bool>,
    /// Priority; lower is preferred.
    #[arg(long)]
    pub priority: Option<i32>,
    /// Remove completed downloads from the clients after import.
    #[arg(long)]
    pub remove_completed_downloads: Option<bool>,
    /// Remove failed downloads from the clients.
    #[arg(long)]
    pub remove_failed_downloads: Option<bool>,
    /// Tag ids, combined as `--apply-tags` says; give both or neither.
    #[arg(long, value_delimiter = ',')]
    pub tags: Option<Vec<TagId>>,
    /// How `--tags` combine with each download client's tags.
    #[arg(long)]
    pub apply_tags: Option<ApplyTags>,
}

impl From<CliDownloadClientEditArgs> for ProviderEdit {
    fn from(args: CliDownloadClientEditArgs) -> Self {
        Self {
            ids: args.ids.into_iter().map(i32::from).collect(),
            enable: args.enable,
            priority: args.priority,
            remove_completed_downloads: args.remove_completed_downloads,
            remove_failed_downloads: args.remove_failed_downloads,
            tags: args.tags,
            apply_tags: args.apply_tags,
            ..Self::default()
        }
    }
}

/// Arguments editing many import lists.
#[derive(Clone, Debug, clap::Args)]
pub struct CliImportListEditArgs {
    /// Import list ids.
    #[arg(long, required = true, value_delimiter = ',')]
    pub ids: Vec<ImportListId>,
    /// Enable or disable the import lists.
    #[arg(long)]
    pub enable: Option<bool>,
    /// Add the lists' movies automatically.
    #[arg(long)]
    pub enable_auto: Option<bool>,
    /// Root folder the lists add movies to.
    #[arg(long)]
    pub root_folder_path: Option<String>,
    /// Quality profile the lists add movies with.
    #[arg(long)]
    pub quality_profile_id: Option<QualityProfileId>,
    /// Minimum availability the lists add movies with.
    #[arg(long)]
    pub minimum_availability: Option<MovieStatusType>,
    /// Tag ids, combined as `--apply-tags` says; give both or neither.
    #[arg(long, value_delimiter = ',')]
    pub tags: Option<Vec<TagId>>,
    /// How `--tags` combine with each import list's tags.
    #[arg(long)]
    pub apply_tags: Option<ApplyTags>,
}

impl From<CliImportListEditArgs> for ProviderEdit {
    fn from(args: CliImportListEditArgs) -> Self {
        Self {
            ids: args.ids.into_iter().map(i32::from).collect(),
            enable: args.enable,
            enable_auto: args.enable_auto,
            root_folder_path: args.root_folder_path,
            quality_profile_id: args.quality_profile_id,
            minimum_availability: args.minimum_availability,
            tags: args.tags,
            apply_tags: args.apply_tags,
            ..Self::default()
        }
    }
}

impl<K: CatalogueKind> CliOperation for List<K> {
    type Args = NoArgs;

    fn params(_args: NoArgs, _stdin: &mut dyn Read) -> Result<(), Failure> {
        Ok(())
    }
}

impl<K: CatalogueKind> CliOperation for Get<K> {
    type Args = CliProviderIdArgs<ProviderId<K>>;

    fn params(args: Self::Args, _stdin: &mut dyn Read) -> Result<ProviderId<K>, Failure> {
        Ok(args.id)
    }
}

impl<K: CatalogueKind> CliOperation for Schema<K> {
    type Args = CliProviderSchemaArgs;

    fn params(
        args: CliProviderSchemaArgs,
        _stdin: &mut dyn Read,
    ) -> Result<Option<String>, Failure> {
        Ok(args.implementation)
    }
}

impl<K: CatalogueKind> CliOperation for Create<K> {
    type Args = CliProviderBodyArgs;

    fn params(args: CliProviderBodyArgs, stdin: &mut dyn Read) -> Result<Self::Params, Failure> {
        Ok((read_json(&args.file, stdin)?, args.force_save.into()))
    }
}

impl<K: CatalogueKind> CliOperation for Update<K> {
    type Args = CliProviderUpdateArgs<ProviderId<K>>;

    fn params(args: Self::Args, stdin: &mut dyn Read) -> Result<Self::Params, Failure> {
        Ok((
            args.id,
            read_json(&args.file, stdin)?,
            args.force_save.into(),
        ))
    }
}

impl<K: CatalogueKind> CliOperation for Delete<K> {
    type Args = CliProviderIdArgs<ProviderId<K>>;

    fn params(args: Self::Args, _stdin: &mut dyn Read) -> Result<ProviderId<K>, Failure> {
        Ok(args.id)
    }
}

impl<K: CatalogueKind> CliOperation for Test<K> {
    type Args = CliProviderIdArgs<ProviderId<K>>;

    fn params(args: Self::Args, _stdin: &mut dyn Read) -> Result<ProviderId<K>, Failure> {
        Ok(args.id)
    }

    fn failed_check(output: &Value) -> Option<String> {
        (output.get("isValid") == Some(&Value::Bool(false)))
            .then(|| format!("the {} failed its test", K::NOUN))
    }
}

impl<K: CatalogueKind> CliOperation for TestAll<K> {
    type Args = NoArgs;

    fn params(_args: NoArgs, _stdin: &mut dyn Read) -> Result<(), Failure> {
        Ok(())
    }

    fn failed_check(output: &Value) -> Option<String> {
        let results = output.as_array()?;
        let failed = results
            .iter()
            .filter(|result| result.get("isValid") == Some(&Value::Bool(false)))
            .count();
        (failed > 0).then(|| format!("{failed} of {} {} tests failed", results.len(), K::NOUN))
    }
}

impl<K: BulkCatalogueKind> CliOperation for BulkEdit<K> {
    type Args = K::CliEditArgs;

    fn params(args: K::CliEditArgs, _stdin: &mut dyn Read) -> Result<ProviderEdit, Failure> {
        Ok(args.into())
    }
}

impl<K: BulkCatalogueKind> CliOperation for BulkDelete<K> {
    type Args = CliProviderIdsArgs<ProviderId<K>>;

    fn params(args: Self::Args, _stdin: &mut dyn Read) -> Result<Vec<ProviderId<K>>, Failure> {
        Ok(args.ids)
    }
}
