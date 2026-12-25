//! The CLI face of an operation: its clap arguments and how they become the
//! operation's parameters.

use std::io::Read;

use radarr_core::client::Paging;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{Failure, Operation};

/// An operation the `radarr` CLI exposes.
pub trait CliOperation: Operation {
    /// The leaf command's arguments.
    type Args: clap::Args + clap::FromArgMatches + Send + 'static;

    /// Converts parsed arguments into parameters, reading any body from its
    /// file, or from `stdin` when the file is `-`.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Core`] when a body file cannot be read or an
    /// argument is refused, and [`Failure::Serialize`] when a body does not
    /// decode.
    fn params(args: Self::Args, stdin: &mut dyn Read) -> Result<Self::Params, Failure>;

    /// Names what a destructive operation acts on, such as `5` or `5 and its
    /// files`, for its confirmation prompt after the title.
    fn target(_args: &Self::Args) -> Option<String> {
        None
    }

    /// Returns the check the output reports as failed, such as a
    /// provider test that did not pass; `None` when nothing failed.
    fn failed_check(_output: &Value) -> Option<String> {
        None
    }
}

/// Joins ids for [`CliOperation::target`]: `5`, `5, 9`.
#[must_use]
pub fn id_list<I: Into<i32> + Copy>(ids: &[I]) -> String {
    ids.iter()
        .map(|id| (*id).into().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Arguments of a leaf command that takes none.
#[derive(Clone, Debug, clap::Args)]
pub struct NoArgs {}

/// Paging of a list command: `--page` from 1, `--page-size` from 1 to 1000.
#[derive(Clone, Copy, Debug, clap::Args)]
pub struct PageArgs {
    /// Page to show, starting at 1.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    pub page: u32,
    /// Records per page, at most 1000.
    #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u32).range(1..=1000))]
    pub page_size: u32,
}

impl PageArgs {
    /// Returns the requested page as [`Paging`], without sorting.
    #[must_use]
    pub fn paging(&self) -> Paging {
        Paging {
            page: Some(self.page),
            page_size: Some(self.page_size),
            ..Paging::default()
        }
    }
}

/// Paging flags for commands that can read a whole collection from Radarr.
#[derive(Clone, Copy, Debug, clap::Args)]
pub struct WholeListPageArgs {
    /// Page to show, starting at 1. Defaults to 1 when only --page-size is given.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    pub page: Option<u32>,
    /// Records per page, at most 1000. Defaults to 50 when only --page is given.
    /// With neither flag, movies list, history list --movie-id and blocklist list
    /// --movie-id show every record. Without --movie-id, history list and
    /// blocklist list show page 1 of 50 records.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=1000))]
    pub page_size: Option<u32>,
}

impl WholeListPageArgs {
    /// Returns a page only when the caller requested one.
    #[must_use]
    pub fn paging(&self) -> Paging {
        if self.page.is_none() && self.page_size.is_none() {
            Paging::default()
        } else {
            self.paged()
        }
    }

    /// Returns a page, filling in page 1 or 50 records for a flag not given.
    #[must_use]
    pub fn paged(&self) -> Paging {
        PageArgs {
            page: self.page.unwrap_or(1),
            page_size: self.page_size.unwrap_or(50),
        }
        .paging()
    }
}

/// Reads one JSON document from the file `source`, or from stdin when
/// `source` is `-`, and decodes it.
///
/// # Errors
///
/// Returns [`Failure::Core`] naming the source when it cannot be read, and
/// [`Failure::Serialize`] when it does not decode; neither quotes the body.
pub fn read_json<T: DeserializeOwned>(source: &str, stdin: &mut dyn Read) -> Result<T, Failure> {
    let unreadable = |error: std::io::Error| radarr_core::Error::InvalidInput {
        field: "file",
        message: format!("cannot read JSON from {source}: {error}"),
    };
    let raw = if source == "-" {
        let mut buffer = String::new();
        stdin.read_to_string(&mut buffer).map_err(unreadable)?;
        buffer
    } else {
        std::fs::read_to_string(source).map_err(unreadable)?
    };
    serde_json::from_str(&raw).map_err(|error| Failure::Serialize {
        field: "file",
        source: error,
    })
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write as _};

    use clap::Parser;
    use radarr_core::models::TagResource;

    use super::{PageArgs, WholeListPageArgs, id_list, read_json};
    use crate::Failure;

    const SENTINEL: &str = "sentinel-secret";

    #[derive(Debug, Parser)]
    struct Pages {
        #[command(flatten)]
        page: PageArgs,
    }

    #[test]
    fn paging_defaults_to_the_first_page_of_fifty() {
        let paging = Pages::try_parse_from(["t"]).unwrap().page.paging();
        assert_eq!((paging.page, paging.page_size), (Some(1), Some(50)));
    }

    #[test]
    fn paging_accepts_up_to_a_thousand_records() {
        let parsed = Pages::try_parse_from(["t", "--page", "3", "--page-size", "1000"]).unwrap();
        let paging = parsed.page.paging();
        assert_eq!((paging.page, paging.page_size), (Some(3), Some(1000)));
    }

    #[test]
    fn paging_refuses_page_zero_and_more_than_a_thousand_records() {
        Pages::try_parse_from(["t", "--page", "0"]).unwrap_err();
        Pages::try_parse_from(["t", "--page-size", "0"]).unwrap_err();
        Pages::try_parse_from(["t", "--page-size", "1001"]).unwrap_err();
    }

    #[derive(Debug, Parser)]
    struct WholeList {
        #[command(flatten)]
        page: WholeListPageArgs,
    }

    #[test]
    fn whole_list_paging_fills_only_requested_pages() {
        for (flags, expected) in [
            (vec![], (None, None)),
            (vec!["--page", "2"], (Some(2), Some(50))),
            (vec!["--page-size", "2"], (Some(1), Some(2))),
            (vec!["--page", "3", "--page-size", "4"], (Some(3), Some(4))),
        ] {
            let args = WholeList::try_parse_from(std::iter::once("t").chain(flags)).unwrap();
            let paging = args.page.paging();
            assert_eq!((paging.page, paging.page_size), expected);
        }
        let paged = WholeList::try_parse_from(["t"]).unwrap().page.paged();
        assert_eq!((paged.page, paged.page_size), (Some(1), Some(50)));
    }

    #[test]
    fn whole_list_paging_rejects_invalid_flags() {
        for (flag, value) in [
            ("--page", "0"),
            ("--page-size", "0"),
            ("--page-size", "1001"),
        ] {
            let error = WholeList::try_parse_from(["t", flag, value]).unwrap_err();
            assert_eq!(error.kind(), clap::error::ErrorKind::ValueValidation);
        }
    }

    #[test]
    fn a_body_is_read_from_a_file() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(file, r#"{{"id": 3, "label": "4k"}}"#).unwrap();
        let tag: TagResource =
            read_json(file.path().to_str().unwrap(), &mut std::io::empty()).unwrap();
        assert_eq!(tag.label.as_deref(), Some("4k"));
    }

    #[test]
    fn a_body_is_read_from_stdin_for_a_dash() {
        let tag: TagResource = read_json("-", &mut Cursor::new(r#"{"label": "x"}"#)).unwrap();
        assert_eq!(tag.label.as_deref(), Some("x"));
    }

    #[test]
    fn a_missing_file_is_named_in_the_failure() {
        let Err(Failure::Core(error)) =
            read_json::<TagResource>("/nonexistent/body.json", &mut std::io::empty())
        else {
            panic!("a missing file must fail as input");
        };
        assert!(
            error.to_string().contains("/nonexistent/body.json"),
            "{error}"
        );
    }

    #[test]
    fn a_malformed_body_is_never_quoted() {
        let body = format!(r#"{{"label": 1, "apiKey": "{SENTINEL}""#);
        let Err(failure) = read_json::<TagResource>("-", &mut Cursor::new(body)) else {
            panic!("malformed JSON must fail");
        };
        assert!(matches!(failure, Failure::Serialize { .. }), "{failure:?}");
        assert!(!failure.to_string().contains(SENTINEL));
    }

    #[test]
    fn id_lists_join_with_commas() {
        assert_eq!(id_list(&[5]), "5");
        assert_eq!(id_list(&[5, 9]), "5, 9");
    }

    mod hooks {
        use std::io::Cursor;

        use clap::Parser;
        use radarr_core::providers::{DownloadClient, Indexer};
        use serde_json::{Value, json};

        use crate::cli::CliOperation;
        use crate::ops::{movies, providers, settings, system, tags};

        #[derive(Parser)]
        struct Parse<A: clap::Args> {
            #[command(flatten)]
            args: A,
        }

        fn args<A: clap::Args + clap::FromArgMatches>(argv: &[&str]) -> A {
            Parse::<A>::try_parse_from(std::iter::once("t").chain(argv.iter().copied()))
                .unwrap()
                .args
        }

        #[test]
        fn an_operation_without_hooks_names_no_target_and_no_failed_check() {
            assert_eq!(tags::Delete::target(&args(&["3"])), None);
            assert_eq!(tags::Delete::failed_check(&json!({"isValid": false})), None);
        }

        #[test]
        fn a_movie_delete_target_names_the_files_when_they_go_too() {
            assert_eq!(movies::Delete::target(&args(&["5"])).as_deref(), Some("5"));
            assert_eq!(
                movies::Delete::target(&args(&["5", "--delete-files"])).as_deref(),
                Some("5 and its files")
            );
            assert_eq!(
                movies::BulkDelete::target(&args(&["--ids", "5,9"])).as_deref(),
                Some("5, 9")
            );
            assert_eq!(
                movies::BulkDelete::target(&args(&["--ids", "5", "--delete-files"])).as_deref(),
                Some("5 and their files")
            );
        }

        #[test]
        fn a_provider_test_fails_only_when_invalid() {
            type Test = providers::Test<Indexer>;
            assert_eq!(
                Test::failed_check(&json!({"isValid": false})).as_deref(),
                Some("the indexer failed its test")
            );
            assert_eq!(Test::failed_check(&json!({"isValid": true})), None);
            assert_eq!(Test::failed_check(&json!({})), None);
        }

        #[test]
        fn testing_all_counts_the_invalid_providers() {
            type TestAll = providers::TestAll<DownloadClient>;
            let result = |valid: &[bool]| -> Value {
                valid.iter().map(|ok| json!({"isValid": ok})).collect()
            };
            assert_eq!(
                TestAll::failed_check(&result(&[true, false, false])).as_deref(),
                Some("2 of 3 download client tests failed")
            );
            assert_eq!(TestAll::failed_check(&result(&[true, true])), None);
            assert_eq!(TestAll::failed_check(&result(&[])), None);
            assert_eq!(TestAll::failed_check(&json!({})), None);
        }

        #[test]
        fn health_fails_on_errors_only() {
            let checks = |types: &[&str]| -> Value {
                types.iter().map(|kind| json!({"type": kind})).collect()
            };
            assert_eq!(
                system::Health::failed_check(&checks(&["warning", "notice"])),
                None
            );
            assert_eq!(
                system::Health::failed_check(&checks(&["error", "warning"])).as_deref(),
                Some("health check reports 1 error")
            );
            assert_eq!(
                system::Health::failed_check(&checks(&["error", "error"])).as_deref(),
                Some("health check reports 2 errors")
            );
            assert_eq!(system::Health::failed_check(&json!({})), None);
        }

        #[test]
        fn the_host_settings_body_is_read_from_stdin() {
            let host = settings::SetHost::params(
                args(&["--file", "-"]),
                &mut Cursor::new(r#"{"id": 1, "port": 7878}"#),
            )
            .unwrap();
            assert_eq!(serde_json::to_value(host).unwrap()["port"], json!(7878));
        }
    }
}
