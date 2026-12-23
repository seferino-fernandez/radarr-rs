//! [`RequestSpec`], the plain description of one request that a
//! [`Request`](super::Request) builds and the transport sends.

use reqwest::Method;
use serde_json::Value;
use url::Url;

/// The label a raw request carries in place of a route template.
pub(crate) const RAW_ROUTE: &str = "raw request";

/// One request to Radarr, described without any I/O: the method, the route
/// template, the values for its `{placeholder}` segments, the query pairs in
/// wire order and the JSON body.
///
/// The route template is written in full from the base URL, such as
/// `/api/v3/movie/{id}`. Each segment fills the next placeholder; segments
/// left over once every placeholder is filled are appended to the path. A
/// raw request has no template: its route is `"raw request"` and its path is
/// made of its segments alone.
#[derive(Clone, Debug, PartialEq)]
pub struct RequestSpec {
    method: Method,
    route: &'static str,
    raw: bool,
    segments: Vec<String>,
    query: Vec<(String, String)>,
    body: Option<Value>,
}

impl RequestSpec {
    /// A request to the route template `route`.
    pub(crate) const fn new(method: Method, route: &'static str) -> Self {
        Self {
            method,
            route,
            raw: false,
            segments: Vec::new(),
            query: Vec::new(),
            body: None,
        }
    }

    /// A raw request, whose path is made of its segments alone.
    pub(crate) const fn raw(method: Method) -> Self {
        Self {
            method,
            route: RAW_ROUTE,
            raw: true,
            segments: Vec::new(),
            query: Vec::new(),
            body: None,
        }
    }

    pub(crate) fn push_segment(&mut self, segment: String) {
        self.segments.push(segment);
    }

    pub(crate) fn push_query(&mut self, key: &str, value: String) {
        self.query.push((key.to_owned(), value));
    }

    pub(crate) fn set_body(&mut self, body: Option<Value>) {
        self.body = body;
    }

    /// Returns the HTTP method.
    #[must_use]
    pub const fn method(&self) -> &Method {
        &self.method
    }

    /// Returns the route template, such as `/api/v3/movie/{id}`, or
    /// `"raw request"`.
    #[must_use]
    pub const fn route(&self) -> &'static str {
        self.route
    }

    /// Returns the values filling the route's placeholders, then any appended
    /// segments, unencoded.
    #[must_use]
    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    /// Returns the query pairs in wire order, unencoded.
    #[must_use]
    pub fn query(&self) -> &[(String, String)] {
        &self.query
    }

    /// Returns the JSON body, if any; a multipart body is not described here.
    #[must_use]
    pub const fn body(&self) -> Option<&Value> {
        self.body.as_ref()
    }

    /// Returns the path below the base URL as sent, each segment
    /// percent-encoded, such as `/api/v3/movie/42`.
    #[must_use]
    pub fn path(&self) -> String {
        // The fixed base always parses, so the empty fallback is never used.
        Url::parse("http://radarr.invalid/").map_or_default(|mut url| {
            self.append_path(&mut url);
            url.path().to_owned()
        })
    }

    /// Appends the path pieces to `url`'s path, percent-encoding each one.
    pub(crate) fn append_path(&self, url: &mut Url) {
        if let Ok(mut path) = url.path_segments_mut() {
            path.pop_if_empty().extend(self.pieces());
        }
    }

    /// The unencoded path pieces: the template's literal pieces with each
    /// placeholder replaced by the next segment, then the leftover segments.
    fn pieces(&self) -> Vec<&str> {
        let template = if self.raw { "" } else { self.route };
        let mut segments = self.segments().iter().map(String::as_str);
        let mut pieces: Vec<&str> = template
            .split('/')
            .filter(|piece| !piece.is_empty())
            .map(|piece| {
                if piece.starts_with('{') && piece.ends_with('}') {
                    segments.next().unwrap_or(piece)
                } else {
                    piece
                }
            })
            .collect();
        pieces.extend(segments);
        pieces
    }
}

#[cfg(test)]
mod tests {
    use super::RequestSpec;
    use reqwest::Method;

    #[test]
    fn segments_fill_placeholders_in_order_and_the_rest_are_appended() {
        let mut spec = RequestSpec::new(Method::PUT, "/api/v3/delayprofile/reorder/{id}");
        spec.push_segment("7".to_owned());
        spec.push_segment("extra".to_owned());
        assert_eq!(spec.path(), "/api/v3/delayprofile/reorder/7/extra");
        assert_eq!(spec.route(), "/api/v3/delayprofile/reorder/{id}");
    }

    #[test]
    fn a_path_percent_encodes_each_segment() {
        let mut spec = RequestSpec::new(Method::GET, "/api/v3/log/file/{filename}");
        spec.push_segment("a/b?c#d".to_owned());
        assert_eq!(spec.path(), "/api/v3/log/file/a%2Fb%3Fc%23d");
    }

    #[test]
    fn a_raw_path_is_its_segments_alone() {
        let mut spec = RequestSpec::raw(Method::GET);
        for segment in ["api", "v3", "tag"] {
            spec.push_segment(segment.to_owned());
        }
        assert_eq!(spec.path(), "/api/v3/tag");
        assert_eq!(spec.route(), "raw request");
    }
}
