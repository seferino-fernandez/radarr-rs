//! Declares the borrowed handle types that group a domain's operations.

/// Declares a `Copy` handle that borrows a [`RadarrClient`](super::RadarrClient).
///
/// `handle! { /// docs  pub struct Name; }` expands to the struct, its
/// derives and a crate-private `new`. The accessor on `RadarrClient` and the
/// operations live with the domain that declares the handle.
macro_rules! handle {
    ($(#[$meta:meta])* pub struct $name:ident;) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug)]
        pub struct $name<'a> {
            client: &'a $crate::client::RadarrClient,
        }

        impl<'a> $name<'a> {
            pub(crate) const fn new(client: &'a $crate::client::RadarrClient) -> Self {
                Self { client }
            }
        }
    };
}

pub(super) use handle;

/// Converts typed two-state flags to and from the `bool` sent on the wire.
///
/// `bool_flag!(Flag { Off, On })` implements `From<Flag> for bool` (`On` is
/// `true`) and `From<bool> for Flag`.
macro_rules! bool_flag {
    ($($flag:ident { $off:ident, $on:ident }),+ $(,)?) => {$(
        impl From<$flag> for bool {
            fn from(flag: $flag) -> Self {
                matches!(flag, $flag::$on)
            }
        }

        impl From<bool> for $flag {
            fn from(on: bool) -> Self {
                if on { Self::$on } else { Self::$off }
            }
        }
    )+};
}

pub(crate) use bool_flag;
