//! Backups of Radarr's database and settings.

use std::path::{Path, PathBuf};

use radarr_core::models::{BackupId, BackupResource, BackupRestoreResource};
use radarr_core::{RadarrClient, Received};

#[cfg(feature = "mcp")]
use crate::Items;
#[cfg(feature = "cli")]
use crate::cli::NoArgs as CliNoArgs;
use crate::macros::{args, cli, mcp};
#[cfg(feature = "mcp")]
use crate::mcp::{Full, NoArgs as McpNoArgs};
use crate::operation::refused;
use crate::question::quoted;
use crate::{Operation, Policy, Receipt, Spec, views};

const GROUP: &str = "backups";

args! {
    /// Arguments naming one backup.
    pub struct BackupIdArgs {
        /// Backup id.
        pub id: BackupId,
    }
}

/// CLI arguments of `backups upload-restore`.
#[cfg(feature = "cli")]
#[derive(Clone, Debug, clap::Args)]
pub struct CliRestoreBackupArchiveArgs {
    /// Backup archive to upload: a `.zip`, `.db` or `.xml` file.
    #[arg(value_name = "PATH")]
    pub file: PathBuf,
}

/// Lists the backups.
#[derive(Debug)]
pub struct List;

impl Operation for List {
    type Params = ();
    type Output = Vec<Received<BackupResource>>;
    const SPEC: Spec = Spec::new(
        "list_backups",
        "List backups",
        "List the backups Radarr keeps",
        Policy::READ,
        views::BACKUPS,
    )
    .cli(GROUP, "list")
    .mcp(
        "radarr_list_backups",
        "List the scheduled, manual and update backups Radarr keeps, with the ids radarr_restore_backup takes.",
    );

    async fn call(
        client: &RadarrClient,
        (): (),
    ) -> radarr_core::Result<Vec<Received<BackupResource>>> {
        client.backups().list().await
    }
}

cli!(List, CliNoArgs, |_args| Ok(()));
mcp!(
    List, McpNoArgs => Items<Full<BackupResource>>,
    |_args| Ok(((), ())),
    |output, _shape: ()| Items::from(output).map(Full),
);

/// Deletes a backup.
#[derive(Debug)]
pub struct Delete;

impl Operation for Delete {
    type Params = BackupId;
    type Output = Receipt;
    const SPEC: Spec = Spec::new(
        "delete_backup",
        "Delete backup",
        "Delete one backup",
        Policy::DELETE,
        views::RECEIPT,
    )
    .cli(GROUP, "delete")
    .mcp("radarr_delete_backup", "Delete one backup by id.");

    fn target(id: &BackupId) -> Option<String> {
        Some(format!("Delete backup {id}"))
    }

    async fn call(client: &RadarrClient, id: BackupId) -> radarr_core::Result<Receipt> {
        client.backups().delete(id).await?;
        Ok(Receipt::ids("delete", "backupIds", [id]))
    }
}

cli!(Delete, BackupIdArgs, |args| Ok(args.id));
mcp!(
    Delete, BackupIdArgs => Receipt,
    |args| Ok((args.id, ())),
    |output, _shape: ()| output,
);

/// What the CLI says after a restore, which takes effect only on a restart.
const RESTART_HINT: &str =
    "Radarr loads the restored backup on its next restart; run `radarr system restart`.";

/// Restores a backup Radarr keeps.
#[derive(Debug)]
pub struct Restore;

impl Operation for Restore {
    type Params = BackupId;
    type Output = Received<BackupRestoreResource>;
    const SPEC: Spec = Spec::new(
        "restore_backup",
        "Restore backup",
        "Restore one backup; Radarr loads it only after a restart",
        Policy::DESTRUCTIVE_UPDATE,
        views::BACKUP_RESTORE,
    )
    .cli(GROUP, "restore")
    .note(RESTART_HINT)
    .mcp(
        "radarr_restore_backup",
        "Restore one backup by id, replacing the database and settings; Radarr loads it only after radarr_restart_server.",
    );

    fn target(id: &BackupId) -> Option<String> {
        Some(format!(
            "Restore backup {id}, replacing the database and settings"
        ))
    }

    async fn call(
        client: &RadarrClient,
        id: BackupId,
    ) -> radarr_core::Result<Received<BackupRestoreResource>> {
        client.backups().restore(id).await
    }
}

cli!(Restore, BackupIdArgs, |args| Ok(args.id));
mcp!(
    Restore, BackupIdArgs => Full<BackupRestoreResource>,
    |args| Ok((args.id, ())),
    |output, _shape: ()| Full(output),
);

/// Restores a backup archive uploaded from the local machine.
#[derive(Debug)]
pub struct RestoreArchive;

impl Operation for RestoreArchive {
    type Params = PathBuf;
    type Output = Received<BackupRestoreResource>;
    const SPEC: Spec = Spec::new(
        "restore_backup_archive",
        "Restore backup archive",
        "Upload a local backup archive and restore it; Radarr loads it only after a restart",
        Policy::DESTRUCTIVE_UPDATE,
        views::BACKUP_RESTORE,
    )
    .cli(GROUP, "upload-restore")
    .note(RESTART_HINT);

    fn target(path: &PathBuf) -> Option<String> {
        Some(format!(
            "Restore the backup archive {}, replacing the database and settings",
            quoted(&path.to_string_lossy())
        ))
    }

    fn check(path: &PathBuf) -> radarr_core::Result<()> {
        archive_name(path)?;
        let archive = std::fs::metadata(path).map_err(|error| unreadable(path, &error))?;
        if archive.is_dir() {
            let error = std::io::Error::from(std::io::ErrorKind::IsADirectory);
            return Err(unreadable(path, &error));
        }
        // Only a regular file is opened: opening a pipe here would disturb its
        // writer.
        if archive.is_file() {
            std::fs::File::open(path).map_err(|error| unreadable(path, &error))?;
        }
        Ok(())
    }

    async fn call(
        client: &RadarrClient,
        path: PathBuf,
    ) -> radarr_core::Result<Received<BackupRestoreResource>> {
        Self::check(&path)?;
        let file_name = archive_name(&path)?;
        let archive = tokio::fs::File::open(&path)
            .await
            .map_err(|error| unreadable(&path, &error))?;
        client.backups().restore_upload(file_name, archive).await
    }
}

/// The file name of the archive at `path`, which Radarr reads its type from.
fn archive_name(path: &Path) -> radarr_core::Result<String> {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| {
            refused(
                "file",
                format!("backup archive {} has no file name", path.display()),
            )
        })
}

fn unreadable(path: &Path, error: &std::io::Error) -> radarr_core::Error {
    refused(
        "file",
        format!("cannot read backup archive {}: {error}", path.display()),
    )
}

cli!(RestoreArchive, CliRestoreBackupArchiveArgs, |args| Ok(
    args.file
));
