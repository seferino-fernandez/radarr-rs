//! The proxy protocol used for outbound connections.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// The proxy protocol Radarr uses for outbound HTTP connections.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum ProxyType {
        /// An HTTP proxy.
        Http = "http",
        /// A SOCKS4 proxy.
        Socks4 = "socks4",
        /// A SOCKS5 proxy.
        Socks5 = "socks5",
    }
}
