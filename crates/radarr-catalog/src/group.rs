//! The CLI's top-level command groups.

/// A top-level CLI command group.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    /// Command name: a plural kebab-case noun.
    pub name: &'static str,
    /// One-line help.
    pub about: &'static str,
}

/// The CLI's command groups, in help order.
pub const GROUPS: &[Group] = &[
    Group {
        name: "movies",
        about: "Manage movies in the library, look up new ones and read their titles, files and credits",
    },
    Group {
        name: "movie-files",
        about: "Manage the files on disk that belong to library movies",
    },
    Group {
        name: "collections",
        about: "Manage TMDB collections and how their movies are added",
    },
    Group {
        name: "queue",
        about: "Read the download queue, remove items from it and force grabs",
    },
    Group {
        name: "history",
        about: "Read grab, import and delete history and retry failed grabs",
    },
    Group {
        name: "blocklist",
        about: "Read and clear blocklisted releases",
    },
    Group {
        name: "wanted",
        about: "List monitored movies that are missing or below their quality cutoff",
    },
    Group {
        name: "calendar",
        about: "List movies by release date",
    },
    Group {
        name: "releases",
        about: "Search indexers for a movie's releases and grab one",
    },
    Group {
        name: "parse",
        about: "Parse release titles the way Radarr does",
    },
    Group {
        name: "manual-import",
        about: "List, re-evaluate and import files waiting for a manual import",
    },
    Group {
        name: "tags",
        about: "Manage tags and see what uses them",
    },
    Group {
        name: "auto-tagging",
        about: "Manage rules that tag movies automatically",
    },
    Group {
        name: "quality-profiles",
        about: "Manage the qualities and custom-format scores movies are grabbed and upgraded at",
    },
    Group {
        name: "custom-formats",
        about: "Manage the release conditions quality profiles score",
    },
    Group {
        name: "delay-profiles",
        about: "Manage how long Radarr waits for a better release, per protocol",
    },
    Group {
        name: "release-profiles",
        about: "Manage terms a release must or must not contain",
    },
    Group {
        name: "quality-definitions",
        about: "Read and change the size limits of each quality",
    },
    Group {
        name: "languages",
        about: "List the languages Radarr recognizes",
    },
    Group {
        name: "indexer-flags",
        about: "List the flags an indexer can set on a release",
    },
    Group {
        name: "indexers",
        about: "Manage, test and bulk edit the indexers Radarr searches",
    },
    Group {
        name: "download-clients",
        about: "Manage, test and bulk edit the download clients Radarr sends grabs to",
    },
    Group {
        name: "import-lists",
        about: "Manage, test and bulk edit the lists Radarr adds movies from",
    },
    Group {
        name: "notifications",
        about: "Manage and test the connections Radarr notifies",
    },
    Group {
        name: "metadata",
        about: "Manage and test the metadata files Radarr writes for media players",
    },
    Group {
        name: "settings",
        about: "Read and replace Radarr's server configuration, one section at a time",
    },
    Group {
        name: "exclusions",
        about: "Manage the movies import lists never add",
    },
    Group {
        name: "import-list-movies",
        about: "Preview the movies import lists discover and add them",
    },
    Group {
        name: "root-folders",
        about: "Manage the folders movies are added under",
    },
    Group {
        name: "remote-path-mappings",
        about: "Map download-client paths to the paths the Radarr host sees",
    },
    Group {
        name: "filesystem",
        about: "Browse paths on the Radarr host",
    },
    Group {
        name: "system",
        about: "Read Radarr's status, health, disk space, tasks and updates, and restart or stop it",
    },
    Group {
        name: "commands",
        about: "Queue searches, refreshes, rescans, renames and other background commands and follow them",
    },
    Group {
        name: "backups",
        about: "List, delete and restore backups",
    },
    Group {
        name: "logs",
        about: "Read application log entries and the application and update log files",
    },
];
