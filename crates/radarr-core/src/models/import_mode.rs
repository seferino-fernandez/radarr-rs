//! How a manual import moves files into the library.

use super::wire_enum::wire_enum;

wire_enum! {
    closed
    /// How Radarr's `ManualImport` command transfers each file.
    ///
    /// There is no default: a caller of
    /// [`Commands::manual_import`](crate::client::Commands::manual_import)
    /// always chooses.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ImportMode {
        /// Let Radarr decide: copy (or hardlink) files the download client still
        /// needs, such as a torrent that is still seeding, and move the rest.
        Auto = "auto",
        /// Move the files, removing them from the source folder.
        Move = "move",
        /// Copy (or hardlink) the files, leaving the source in place.
        Copy = "copy",
    }
}

#[cfg(test)]
mod tests {
    use super::ImportMode;

    #[test]
    fn keeps_known_values_and_refuses_unknown_ones() {
        for (wire, mode) in [
            ("auto", ImportMode::Auto),
            ("move", ImportMode::Move),
            ("copy", ImportMode::Copy),
        ] {
            let json = serde_json::Value::String(wire.to_string());
            let parsed: ImportMode = serde_json::from_value(json.clone()).unwrap();
            assert_eq!(parsed, mode);
            assert_eq!(serde_json::to_value(parsed).unwrap(), json);
            assert_eq!(parsed.to_string(), wire);
        }
        let err = serde_json::from_value::<ImportMode>("mvoe".into()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "unknown variant `mvoe`, expected one of `auto`, `move`, `copy`"
        );
        "mvoe".parse::<ImportMode>().unwrap_err();
    }
}
