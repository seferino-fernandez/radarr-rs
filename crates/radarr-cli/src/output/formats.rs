//! Which output formats a command's view can be written in, checked before
//! the command loads its config or sends a request.

use super::OutputFormat;
use crate::input::InvalidInput;

/// The formats a view supports. Every view has a JSON form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Formats {
    table: bool,
    csv: bool,
}

impl Formats {
    /// A table, CSV rows and JSON.
    pub(crate) const ALL: Self = Self {
        table: true,
        csv: true,
    };
    /// A table and JSON, but no CSV.
    pub(crate) const NO_CSV: Self = Self {
        table: true,
        csv: false,
    };
    /// JSON only: the output has no tabular form.
    pub(crate) const JSON_ONLY: Self = Self {
        table: false,
        csv: false,
    };

    /// Whether the view can be written as `format`.
    pub(crate) fn supports(self, format: OutputFormat) -> bool {
        match format {
            OutputFormat::Table => self.table,
            OutputFormat::Json => true,
            OutputFormat::Csv => self.csv,
        }
    }

    /// The format to write `command`'s view in. A format the user asked for
    /// with `--output` is used or rejected; the default table falls to JSON
    /// for a view that has only JSON.
    pub(crate) fn resolve(
        self,
        requested: OutputFormat,
        explicit: bool,
        command: &str,
    ) -> Result<OutputFormat, InvalidInput> {
        if self.supports(requested) {
            return Ok(requested);
        }
        if !explicit {
            return Ok(OutputFormat::Json);
        }
        let supported: Vec<&str> = [OutputFormat::Table, OutputFormat::Json, OutputFormat::Csv]
            .into_iter()
            .filter(|format| self.supports(*format))
            .map(OutputFormat::name)
            .collect();
        Err(InvalidInput::message(format!(
            "`{command}` cannot write --output {}; it supports {}",
            requested.name(),
            supported.join(", ")
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_view_supports_json() {
        for formats in [Formats::ALL, Formats::NO_CSV, Formats::JSON_ONLY] {
            assert!(formats.supports(OutputFormat::Json), "{formats:?}");
        }
    }

    #[test]
    fn a_supported_format_is_kept() {
        assert_eq!(
            Formats::ALL
                .resolve(OutputFormat::Csv, true, "tags list")
                .ok(),
            Some(OutputFormat::Csv)
        );
        assert_eq!(
            Formats::ALL
                .resolve(OutputFormat::Table, false, "tags list")
                .ok(),
            Some(OutputFormat::Table)
        );
    }

    #[test]
    fn the_default_table_of_a_json_only_view_is_json() {
        assert_eq!(
            Formats::JSON_ONLY
                .resolve(OutputFormat::Table, false, "system ping")
                .ok(),
            Some(OutputFormat::Json)
        );
    }

    #[test]
    fn a_view_without_csv_keeps_its_table() {
        assert!(Formats::NO_CSV.supports(OutputFormat::Table));
        assert!(!Formats::NO_CSV.supports(OutputFormat::Csv));
        assert_eq!(
            Formats::NO_CSV
                .resolve(OutputFormat::Csv, true, "logs file")
                .unwrap_err()
                .to_string(),
            "`logs file` cannot write --output csv; it supports table, json"
        );
    }

    #[test]
    fn an_explicit_unsupported_format_is_a_usage_error() {
        let error = Formats::JSON_ONLY
            .resolve(OutputFormat::Csv, true, "auto-tagging schema")
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "`auto-tagging schema` cannot write --output csv; it supports json"
        );
    }
}
