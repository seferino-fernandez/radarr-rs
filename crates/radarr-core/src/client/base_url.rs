//! [`BaseUrl`], the validated root every request URL is built from.

use std::fmt;
use std::str::FromStr;

use url::{Host, Url};

use crate::error::ConfigError;

/// A Radarr base URL that is valid by construction.
///
/// [`BaseUrl::parse`] accepts an absolute `http` or `https` URL without a
/// username or password, drops any query and fragment, and ends the path with
/// exactly one `/`, so request segments append below a path prefix:
/// `http://host/radarr` sends `/radarr/api/v3/...`.
///
/// # Examples
///
/// ```
/// use radarr_core::{BaseUrl, ConfigError};
///
/// let url = BaseUrl::parse("https://radarr.example.test/radarr")?;
/// assert_eq!(url.as_str(), "https://radarr.example.test/radarr/");
/// assert!(BaseUrl::parse("ftp://radarr.example.test").is_err());
/// assert!(BaseUrl::parse("http://user:pass@radarr.example.test").is_err());
/// # Ok::<(), ConfigError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseUrl(Url);

impl BaseUrl {
    /// Parses and validates a base URL.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::InvalidBaseUrl`] when `input` is not an
    /// absolute URL, is not `http` or `https`, or carries a username or
    /// password. The error never quotes `input`, which can hold credentials.
    pub fn parse(input: &str) -> Result<Self, ConfigError> {
        Self::parse_or_reason(input).map_err(|reason| ConfigError::InvalidBaseUrl { reason })
    }

    /// Like [`BaseUrl::parse`], with the rejection reason alone, so a caller
    /// can attach it to the layer that supplied `input`.
    pub(crate) fn parse_or_reason(input: &str) -> Result<Self, &'static str> {
        const NOT_HTTP: &str = "it is not an http or https URL";
        let mut url = Url::parse(input).map_err(|_unparsable| "it is not an absolute URL")?;
        if url.cannot_be_a_base() || !matches!(url.scheme(), "http" | "https") {
            return Err(NOT_HTTP);
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err("it carries a username or password");
        }
        url.set_query(None);
        url.set_fragment(None);
        let trailing_empty = url.path_segments().map_or(0, |segments| {
            segments.rev().take_while(|s| s.is_empty()).count()
        });
        let mut segments = url.path_segments_mut().map_err(|()| NOT_HTTP)?;
        for _ in 0..trailing_empty {
            segments.pop();
        }
        segments.push("");
        drop(segments);
        Ok(Self(url))
    }

    /// Returns the normalised URL text, which always ends with `/`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Returns the normalised URL.
    #[must_use]
    pub const fn as_url(&self) -> &Url {
        &self.0
    }

    /// True when the host is `localhost` or a loopback IP address.
    pub(crate) fn is_loopback(&self) -> bool {
        match self.0.host() {
            Some(Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            None => false,
        }
    }
}

impl FromStr for BaseUrl {
    type Err = ConfigError;

    fn from_str(input: &str) -> Result<Self, ConfigError> {
        Self::parse(input)
    }
}

impl Default for BaseUrl {
    /// `http://localhost:7878/`, where Radarr listens out of the box.
    #[expect(
        clippy::expect_used,
        reason = "the built-in default is a valid http URL"
    )]
    fn default() -> Self {
        Self::parse("http://localhost:7878").expect("the default base URL is valid")
    }
}

impl fmt::Display for BaseUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::BaseUrl;
    use crate::error::ConfigError;

    fn rejection(input: &str) -> &'static str {
        match BaseUrl::parse(input) {
            Err(ConfigError::InvalidBaseUrl { reason }) => reason,
            other => panic!("{input}: expected InvalidBaseUrl, got {other:?}"),
        }
    }

    #[test]
    fn default_is_radarrs_own_port_on_localhost() {
        assert_eq!(BaseUrl::default().as_str(), "http://localhost:7878/");
    }

    #[test]
    fn parse_rejects_other_schemes_userinfo_and_non_urls() {
        assert_eq!(rejection("ftp://h"), "it is not an http or https URL");
        assert_eq!(
            rejection("file:///etc/passwd"),
            "it is not an http or https URL"
        );
        assert_eq!(
            rejection("http://u:p@h"),
            "it carries a username or password"
        );
        assert_eq!(rejection("http://u@h"), "it carries a username or password");
        assert_eq!(rejection("not a url"), "it is not an absolute URL");
    }

    #[test]
    fn parse_keeps_the_path_prefix_with_one_trailing_slash() {
        for input in [
            "http://h/radarr",
            "http://h/radarr/",
            "http://h/radarr//?q=1#f",
        ] {
            let url = BaseUrl::parse(input).expect("an http URL parses");
            assert_eq!(url.as_str(), "http://h/radarr/", "{input}");
        }
        let root = BaseUrl::parse("https://h:7878").expect("an https URL parses");
        assert_eq!(root.as_str(), "https://h:7878/");
    }

    #[test]
    fn loopback_hosts_are_recognised() {
        for input in [
            "http://localhost:7878",
            "http://LOCALHOST",
            "http://127.0.0.1",
            "http://127.4.5.6",
            "http://[::1]:7878",
        ] {
            let url = BaseUrl::parse(input).expect("an http URL parses");
            assert!(url.is_loopback(), "{input}");
        }
        for input in ["http://radarr.lan", "http://10.0.0.2", "http://[::2]"] {
            let url = BaseUrl::parse(input).expect("an http URL parses");
            assert!(!url.is_loopback(), "{input}");
        }
    }
}
