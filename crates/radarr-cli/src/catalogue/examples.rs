//! Examples shown after the long help of the most used commands.

use radarr_catalog::CliFace;

/// `(group, section, leaf, examples)` rows.
const EXAMPLES: &[(&str, Option<&str>, &str, &str)] = &[
    (
        "movies",
        None,
        "list",
        "Examples:\n  \
         radarr movies list\n  \
         radarr movies list --page 2 --page-size 100\n  \
         radarr -o csv movies list > movies.csv",
    ),
    (
        "movies",
        None,
        "create",
        "Examples:\n  \
         radarr movies lookup 'The Matrix'\n  \
         radarr movies create --tmdb-id 603 --quality-profile-id 1 \
         --root-folder-path /movies --monitored --search-for-movie",
    ),
    (
        "movies",
        None,
        "delete",
        "Examples:\n  \
         radarr movies delete 5\n  \
         radarr -y movies delete 5 --delete-files --add-import-exclusion",
    ),
    (
        "queue",
        None,
        "list",
        "Examples:\n  \
         radarr queue list\n  \
         radarr queue list --movie-ids 5,9 --protocol torrent",
    ),
    (
        "commands",
        None,
        "search-movies",
        "Examples:\n  \
         radarr commands search-movies --movie-ids 5\n  \
         radarr commands get 42",
    ),
    (
        "settings",
        Some("naming"),
        "set",
        "Examples:\n  \
         radarr -o json settings naming get > naming.json\n  \
         radarr settings naming set --file naming.json\n  \
         radarr settings naming set --file - < naming.json",
    ),
    (
        "indexers",
        None,
        "create",
        "Examples:\n  \
         radarr -o json indexers schema --implementation Newznab > indexer.json\n  \
         # set the name, the address and the API key in indexer.json\n  \
         radarr indexers create --file indexer.json\n  \
         radarr indexers create --file indexer.json --force-save",
    ),
];

/// The examples of the command at `face`, if it has any.
pub(super) fn examples(face: &CliFace) -> Option<&'static str> {
    EXAMPLES
        .iter()
        .find(|(group, section, name, _)| {
            *group == face.group && *section == face.section && *name == face.name
        })
        .map(|(_, _, _, text)| *text)
}
