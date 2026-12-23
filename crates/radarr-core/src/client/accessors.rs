//! The [`RadarrClient`] accessors that borrow the client as a domain handle.

use super::{
    AutoTagging, Backups, Blocklist, Calendar, Collections, Commands, CustomFormats, DelayProfiles,
    Exclusions, Filesystem, History, ImportListMovies, IndexerFlags, Languages, Logs, ManualImport,
    MovieFiles, Movies, Parse, QualityDefinitions, QualityProfiles, Queue, RadarrClient,
    ReleaseProfiles, Releases, RemotePathMappings, Resource, Resources, RootFolders, ServerConfig,
    System, Tags, Wanted,
};
use crate::providers::{ProviderKind, Providers};

impl RadarrClient {
    /// Returns movie listing, lookup, write and bulk-edit operations.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use radarr_core::client::{AddImportExclusion, DeleteFiles};
    /// use radarr_core::models::MovieId;
    /// use radarr_core::{RadarrClient, Result};
    ///
    /// async fn remove(client: &RadarrClient) -> Result<()> {
    ///     let id = MovieId::try_from(7)?;
    ///     let movie = client.movies().get(id).await?;
    ///     println!("removing {:?}", movie.title);
    ///     client
    ///         .movies()
    ///         .delete(id, DeleteFiles::Keep, AddImportExclusion::No)
    ///         .await
    /// }
    /// ```
    #[must_use]
    pub const fn movies(&self) -> Movies<'_> {
        Movies::new(self)
    }

    /// Returns movie file reads, edits and deletes.
    #[must_use]
    pub const fn movie_files(&self) -> MovieFiles<'_> {
        MovieFiles::new(self)
    }

    /// Returns movie collection operations.
    #[must_use]
    pub const fn collections(&self) -> Collections<'_> {
        Collections::new(self)
    }

    /// Returns download queue operations.
    #[must_use]
    pub const fn queue(&self) -> Queue<'_> {
        Queue::new(self)
    }

    /// Returns grab, import and delete history operations.
    #[must_use]
    pub const fn history(&self) -> History<'_> {
        History::new(self)
    }

    /// Returns blocklist operations.
    #[must_use]
    pub const fn blocklist(&self) -> Blocklist<'_> {
        Blocklist::new(self)
    }

    /// Returns the missing and cutoff-unmet movie reads.
    #[must_use]
    pub const fn wanted(&self) -> Wanted<'_> {
        Wanted::new(self)
    }

    /// Returns the release calendar read.
    #[must_use]
    pub const fn calendar(&self) -> Calendar<'_> {
        Calendar::new(self)
    }

    /// Returns live release search and grab operations.
    #[must_use]
    pub const fn releases(&self) -> Releases<'_> {
        Releases::new(self)
    }

    /// Returns release-title parsing.
    #[must_use]
    pub const fn parse(&self) -> Parse<'_> {
        Parse::new(self)
    }

    /// Returns manual-import operations.
    #[must_use]
    pub const fn manual_import(&self) -> ManualImport<'_> {
        ManualImport::new(self)
    }

    /// Returns tag operations.
    #[must_use]
    pub const fn tags(&self) -> Tags<'_> {
        self.resources()
    }

    /// Returns auto-tagging rule operations.
    #[must_use]
    pub const fn auto_tagging(&self) -> AutoTagging<'_> {
        self.resources()
    }

    /// Returns quality profile operations.
    #[must_use]
    pub const fn quality_profiles(&self) -> QualityProfiles<'_> {
        self.resources()
    }

    /// Returns quality definition reads and edits.
    #[must_use]
    pub const fn quality_definitions(&self) -> QualityDefinitions<'_> {
        QualityDefinitions::new(self)
    }

    /// Returns custom format operations.
    #[must_use]
    pub const fn custom_formats(&self) -> CustomFormats<'_> {
        self.resources()
    }

    /// Returns delay profile operations.
    #[must_use]
    pub const fn delay_profiles(&self) -> DelayProfiles<'_> {
        self.resources()
    }

    /// Returns release profile operations.
    #[must_use]
    pub const fn release_profiles(&self) -> ReleaseProfiles<'_> {
        self.resources()
    }

    /// Returns the language catalogue.
    #[must_use]
    pub const fn languages(&self) -> Languages<'_> {
        Languages::new(self)
    }

    /// Returns the indexer-flag catalogue.
    #[must_use]
    pub const fn indexer_flags(&self) -> IndexerFlags<'_> {
        IndexerFlags::new(self)
    }

    /// Returns root folder operations.
    #[must_use]
    pub const fn root_folders(&self) -> RootFolders<'_> {
        self.resources()
    }

    /// Returns remote path mapping operations.
    #[must_use]
    pub const fn remote_path_mappings(&self) -> RemotePathMappings<'_> {
        self.resources()
    }

    /// Returns import-list exclusion operations.
    #[must_use]
    pub const fn exclusions(&self) -> Exclusions<'_> {
        self.resources()
    }

    /// Returns import-list discovery.
    #[must_use]
    pub const fn import_list_movies(&self) -> ImportListMovies<'_> {
        ImportListMovies::new(self)
    }

    /// Returns the server-side configuration singletons.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use radarr_core::client::config::Host;
    /// use radarr_core::{RadarrClient, Result};
    ///
    /// async fn port(client: &RadarrClient) -> Result<Option<i32>> {
    ///     Ok(client.config().get::<Host>().await?.port)
    /// }
    /// ```
    #[must_use]
    pub const fn config(&self) -> ServerConfig<'_> {
        ServerConfig::new(self)
    }

    /// Returns host filesystem reads.
    #[must_use]
    pub const fn filesystem(&self) -> Filesystem<'_> {
        Filesystem::new(self)
    }

    /// Returns system status, health, task, update and lifecycle operations.
    #[must_use]
    pub const fn system(&self) -> System<'_> {
        System::new(self)
    }

    /// Returns background command operations.
    #[must_use]
    pub const fn commands(&self) -> Commands<'_> {
        Commands::new(self)
    }

    /// Returns backup operations.
    #[must_use]
    pub const fn backups(&self) -> Backups<'_> {
        Backups::new(self)
    }

    /// Returns log reads.
    #[must_use]
    pub const fn logs(&self) -> Logs<'_> {
        Logs::new(self)
    }

    /// Returns the operations on one provider kind `K`.
    ///
    /// `K` is one of [`Indexer`](crate::providers::Indexer),
    /// [`DownloadClient`](crate::providers::DownloadClient),
    /// [`ImportList`](crate::providers::ImportList),
    /// [`Notification`](crate::providers::Notification) and
    /// [`Metadata`](crate::providers::Metadata).
    #[must_use]
    pub const fn providers<K: ProviderKind>(&self) -> Providers<'_, K> {
        Providers::new(self)
    }

    /// Returns the shared CRUD operations for resource `R`.
    ///
    /// The named accessors such as [`RadarrClient::tags`] return the same
    /// handle for their resource.
    ///
    /// # Examples
    ///
    /// ```
    /// use radarr_core::models::TagResource;
    /// use radarr_core::{RadarrClient, SecretString};
    ///
    /// let client = RadarrClient::builder()
    ///     .api_key(SecretString::from("test-key"))
    ///     .build()?;
    /// let tags = client.resources::<TagResource>();
    /// assert!(format!("{tags:?}").contains("TagResource"));
    /// # Ok::<(), radarr_core::Error>(())
    /// ```
    #[must_use]
    pub const fn resources<R: Resource>(&self) -> Resources<'_, R> {
        Resources::new(self)
    }
}
