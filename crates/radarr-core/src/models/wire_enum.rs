//! The `wire_enum!` macro behind every Radarr string enum in the models.

/// Defines a string enum spelled on the wire as Radarr spells it.
///
/// ```text
/// wire_enum! {
///     open
///     /// Docs and attributes pass through.
///     #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
///     pub enum Name {
///         /// Variant docs pass through.
///         Variant = "wire" | "alias",
///     }
/// }
/// ```
///
/// Each variant has one wire spelling, used when writing, and optional
/// `| "alias"` spellings also accepted when reading. Matching is
/// case-sensitive. The leading form decides what happens to any other
/// string:
///
/// - `open`: a response value. An unknown string is kept verbatim in an
///   appended `Other(String)` variant and round-trips, so a newer Radarr
///   never fails a whole response. `FromStr` is infallible.
/// - `request`: a value the caller sends (a query parameter or a request
///   body field). Decoding stays tolerant like `open`, because Radarr also
///   echoes these values in responses, but caller input is closed: `FromStr`
///   rejects an unknown string and the JSON schema of an input lists only
///   known values. The schema of an output allows any string.
/// - `closed`: a value the caller sends that no response holds. There is no
///   `Other` variant; decoding and `FromStr` reject an unknown string.
///
/// Every form generates `as_str`, `Display`, `FromStr`, `Serialize` and
/// `Deserialize`; `open` and `request` also generate a canonicalizing
/// `From<String>`. Behind the `clap` feature every form implements
/// `clap::ValueEnum` (known spellings, aliases included, never `Other`), and
/// behind the `schema` feature `schemars::JsonSchema`.
macro_rules! wire_enum {
    (
        open
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$variant_meta:meta])* $variant:ident = $wire:literal $(| $alias:literal)*, )+
        }
    ) => {
        $crate::models::wire_enum::wire_enum!(@tolerant [$(#[$meta])*] $vis $name {
            $( [$(#[$variant_meta])*] $variant = $wire $(| $alias)*, )+
        });

        impl ::std::str::FromStr for $name {
            type Err = ::std::convert::Infallible;

            fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
                Ok(Self::from_known_wire(value)
                    .unwrap_or_else(|| Self::Other(value.to_owned())))
            }
        }

        $crate::models::wire_enum::wire_enum!(@schema $name { $($wire),+ } |_| true);
    };
    (
        request
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$variant_meta:meta])* $variant:ident = $wire:literal $(| $alias:literal)*, )+
        }
    ) => {
        $crate::models::wire_enum::wire_enum!(@tolerant [$(#[$meta])*] $vis $name {
            $( [$(#[$variant_meta])*] $variant = $wire $(| $alias)*, )+
        });
        $crate::models::wire_enum::wire_enum!(@strict_input $name { $($wire),+ });
        $crate::models::wire_enum::wire_enum!(@schema $name { $($wire),+ } |generator| {
            generator.contract().is_serialize()
        });
    };
    (
        closed
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$variant_meta:meta])* $variant:ident = $wire:literal $(| $alias:literal)*, )+
        }
    ) => {
        $(#[$meta])*
        $vis enum $name {
            $( $(#[$variant_meta])* $variant, )+
        }

        $crate::models::wire_enum::wire_enum!(@common $name [] [] {
            $( $variant = $wire $(| $alias)*, )+
        });
        $crate::models::wire_enum::wire_enum!(@strict_input $name { $($wire),+ });
        $crate::models::wire_enum::wire_enum!(@schema $name { $($wire),+ } |_| false);

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(
                deserializer: D,
            ) -> ::std::result::Result<Self, D::Error> {
                struct WireVisitor;

                impl ::serde::de::Visitor<'_> for WireVisitor {
                    type Value = $name;

                    fn expecting(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                        f.write_str(concat!("a ", stringify!($name), " string"))
                    }

                    fn visit_str<E: ::serde::de::Error>(
                        self,
                        value: &str,
                    ) -> ::std::result::Result<$name, E> {
                        $name::from_known_wire(value)
                            .ok_or_else(|| E::unknown_variant(value, &[$($wire),+]))
                    }
                }

                deserializer.deserialize_str(WireVisitor)
            }
        }
    };
    (@tolerant [$($meta:tt)*] $vis:vis $name:ident {
        $( [$($variant_meta:tt)*] $variant:ident = $wire:literal $(| $alias:literal)*, )+
    }) => {
        $($meta)*
        $vis enum $name {
            $( $($variant_meta)* $variant, )+
            /// A value this crate does not recognize, kept verbatim so it round-trips.
            Other(String),
        }

        $crate::models::wire_enum::wire_enum!(@common $name [Self::Other(raw) => raw,] [Self::Other(_) => None,] {
            $( $variant = $wire $(| $alias)*, )+
        });

        impl ::std::convert::From<String> for $name {
            fn from(value: String) -> Self {
                match Self::from_known_wire(&value) {
                    Some(known) => known,
                    None => Self::Other(value),
                }
            }
        }

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(
                deserializer: D,
            ) -> ::std::result::Result<Self, D::Error> {
                struct WireVisitor;

                impl ::serde::de::Visitor<'_> for WireVisitor {
                    type Value = $name;

                    fn expecting(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                        f.write_str(concat!("a ", stringify!($name), " string"))
                    }

                    fn visit_str<E: ::serde::de::Error>(
                        self,
                        value: &str,
                    ) -> ::std::result::Result<$name, E> {
                        Ok($name::from_known_wire(value)
                            .unwrap_or_else(|| $name::Other(value.to_owned())))
                    }

                    fn visit_string<E: ::serde::de::Error>(
                        self,
                        value: String,
                    ) -> ::std::result::Result<$name, E> {
                        Ok($name::from(value))
                    }
                }

                deserializer.deserialize_str(WireVisitor)
            }
        }
    };
    (@strict_input $name:ident { $($wire:literal),+ }) => {
        impl ::std::str::FromStr for $name {
            type Err = $crate::Error;

            fn from_str(value: &str) -> ::std::result::Result<Self, Self::Err> {
                Self::from_known_wire(value).ok_or_else(|| $crate::Error::InvalidInput {
                    field: stringify!($name),
                    message: format!(
                        "{value:?} is not one of: {}",
                        [$($wire),+].join(", ")
                    ),
                })
            }
        }
    };
    (@schema $name:ident { $($wire:literal),+ } $is_open:expr) => {
        #[cfg(feature = "schema")]
        impl ::schemars::JsonSchema for $name {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> ::std::borrow::Cow<'static, str> {
                ::std::borrow::Cow::Borrowed(stringify!($name))
            }

            fn json_schema(generator: &mut ::schemars::SchemaGenerator) -> ::schemars::Schema {
                let is_open: fn(&::schemars::SchemaGenerator) -> bool = $is_open;
                let known = ::schemars::json_schema!({
                    "type": "string",
                    "enum": [$($wire),+],
                });
                if is_open(generator) {
                    ::schemars::json_schema!({ "anyOf": [known, { "type": "string" }] })
                } else {
                    known
                }
            }
        }
    };
    (@common $name:ident [$($other_arm:tt)*] [$($other_clap:tt)*] {
        $( $variant:ident = $wire:literal $(| $alias:literal)*, )+
    }) => {
        impl $name {
            /// Returns the wire string: a known variant's canonical spelling, or
            /// an unrecognized value verbatim.
            #[must_use]
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $wire,)+
                    $($other_arm)*
                }
            }

            /// Returns the variant a known wire string or alias names.
            fn from_known_wire(value: &str) -> Option<Self> {
                match value {
                    $($wire $(| $alias)* => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(
                &self,
                serializer: S,
            ) -> ::std::result::Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        #[cfg(feature = "clap")]
        impl ::clap::ValueEnum for $name {
            fn value_variants<'a>() -> &'a [Self] {
                &[$(Self::$variant,)+]
            }

            fn to_possible_value(&self) -> Option<::clap::builder::PossibleValue> {
                match self {
                    $(Self::$variant => {
                        let aliases: &[&'static str] = &[$($alias),*];
                        Some(::clap::builder::PossibleValue::new($wire).aliases(aliases.iter().copied()))
                    })+
                    $($other_clap)*
                }
            }
        }
    };
}

pub(crate) use wire_enum;

#[cfg(test)]
#[expect(
    unreachable_pub,
    reason = "the macro makes `as_str` public, as the exported model enums need"
)]
mod tests {
    use crate::Error;

    super::wire_enum! {
        open
        #[derive(Clone, Debug, PartialEq)]
        enum Shade {
            Light = "light" | "pale",
            Dark = "dark",
        }
    }

    super::wire_enum! {
        request
        #[derive(Clone, Debug, PartialEq)]
        enum Order {
            Ascending = "ascending" | "asc",
            Descending = "descending",
        }
    }

    super::wire_enum! {
        closed
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Level {
            Low = "low",
            High = "high",
        }
    }

    #[test]
    fn an_open_enum_keeps_an_unknown_value_verbatim() {
        let shade: Shade = serde_json::from_str("\"neon\"").unwrap();
        assert_eq!(shade, Shade::Other("neon".to_owned()));
        assert_eq!(serde_json::to_string(&shade).unwrap(), "\"neon\"");
        assert_eq!("neon".parse::<Shade>(), Ok(Shade::Other("neon".to_owned())));
    }

    #[test]
    fn an_alias_reads_as_its_variant_and_writes_the_wire_spelling() {
        let shade: Shade = serde_json::from_str("\"pale\"").unwrap();
        assert_eq!(shade, Shade::Light);
        assert_eq!(serde_json::to_string(&shade).unwrap(), "\"light\"");
        assert_eq!("asc".parse::<Order>().unwrap(), Order::Ascending);
    }

    #[test]
    fn a_request_enum_decodes_tolerantly_but_rejects_unknown_input() {
        let order: Order = serde_json::from_str("\"sideways\"").unwrap();
        assert_eq!(order, Order::Other("sideways".to_owned()));
        let Err(Error::InvalidInput { field, message }) = "sideways".parse::<Order>() else {
            panic!("an unknown request value parsed");
        };
        assert_eq!(field, "Order");
        assert_eq!(
            message,
            r#""sideways" is not one of: ascending, descending"#
        );
    }

    #[test]
    fn a_closed_enum_rejects_an_unknown_value_everywhere() {
        serde_json::from_str::<Level>("\"medium\"").unwrap_err();
        "medium".parse::<Level>().unwrap_err();
        assert_eq!(
            serde_json::from_str::<Level>("\"high\"").unwrap(),
            Level::High
        );
    }

    #[cfg(feature = "clap")]
    #[test]
    fn clap_lists_known_spellings_with_their_aliases() {
        use clap::ValueEnum;

        let names: Vec<_> = Order::value_variants()
            .iter()
            .filter_map(ValueEnum::to_possible_value)
            .map(|value| {
                value
                    .get_name_and_aliases()
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(names, [vec!["ascending", "asc"], vec!["descending"]]);
        assert!(Order::Other("x".to_owned()).to_possible_value().is_none());
        assert_eq!(Order::from_str("asc", false), Ok(Order::Ascending));
    }

    #[cfg(feature = "schema")]
    #[test]
    fn schemas_list_the_known_spellings() {
        let request = schemars::schema_for!(Order);
        assert_eq!(
            request.get("enum"),
            Some(&serde_json::json!(["ascending", "descending"]))
        );
        let open = serde_json::to_value(schemars::schema_for!(Shade)).unwrap();
        assert_eq!(
            open["anyOf"][0]["enum"],
            serde_json::json!(["light", "dark"])
        );
        assert_eq!(open["anyOf"][1], serde_json::json!({ "type": "string" }));
    }

    #[cfg(feature = "schema")]
    #[test]
    fn an_output_schema_allows_every_value_an_enum_can_write() {
        use schemars::generate::SchemaSettings;

        let output = || {
            SchemaSettings::draft2020_12()
                .for_serialize()
                .into_generator()
        };
        let order = serde_json::to_value(output().into_root_schema_for::<Order>()).unwrap();
        assert_eq!(
            order["anyOf"],
            serde_json::json!([
                { "type": "string", "enum": ["ascending", "descending"] },
                { "type": "string" },
            ])
        );
        let level = serde_json::to_value(output().into_root_schema_for::<Level>()).unwrap();
        assert_eq!(level["enum"], serde_json::json!(["low", "high"]));
    }
}
