//! Declares the argument structs and adapter faces of the operations.

/// Declares an argument struct both adapters decode: clap arguments with
/// the `cli` feature, a closed JSON object with the `mcp` feature. Field
/// doc comments are both the CLI help and the schema description.
macro_rules! args {
    ($(#[$meta:meta])* pub struct $name:ident { $($body:tt)* }) => {
        $(#[$meta])*
        #[cfg(any(feature = "cli", feature = "mcp"))]
        #[derive(Clone, Debug)]
        #[cfg_attr(feature = "cli", derive(clap::Args))]
        #[cfg_attr(
            feature = "mcp",
            derive(serde::Deserialize, schemars::JsonSchema),
            serde(deny_unknown_fields)
        )]
        pub struct $name { $($body)* }
    };
}

/// Implements an operation's CLI face: `cli!(Op, Args, |args| params)`,
/// where `params` is a `Result` of the operation's parameters.
/// `cli!(Op, Args, |args, stdin| params)` also reads a body from `stdin`,
/// and items after a `;` join the implementation, such as a `failed_check`.
macro_rules! cli {
    ($operation:ty, $args:ty, |$input:ident| $params:expr $(; $($extra:item)+)?) => {
        $crate::macros::cli!($operation, $args, |$input, _stdin| $params $(; $($extra)+)?);
    };
    (
        $operation:ty, $args:ty, |$input:ident, $stdin:ident| $params:expr
        $(; $($extra:item)+)?
    ) => {
        #[cfg(feature = "cli")]
        impl $crate::cli::CliOperation for $operation {
            type Args = $args;

            fn params(
                $input: $args,
                $stdin: &mut dyn std::io::Read,
            ) -> Result<<Self as $crate::Operation>::Params, $crate::Failure> {
                $params
            }

            $($($extra)+)?
        }
    };
}

/// Implements an operation's MCP face:
/// `mcp!(Op, Args => Result, |args| (params, shape), |output, shape: Shape| result)`,
/// where the parameter expression is a `Result`.
macro_rules! mcp {
    (
        $operation:ty, $args:ty => $result:ty,
        |$input:ident| $params:expr,
        |$output:ident, $shape:ident: $shape_ty:ty| $shaped:expr $(,)?
    ) => {
        #[cfg(feature = "mcp")]
        impl $crate::mcp::McpOperation for $operation {
            type Args = $args;
            type Shape = $shape_ty;
            type Result = $result;

            fn params(
                $input: $args,
            ) -> Result<(<Self as $crate::Operation>::Params, $shape_ty), $crate::Failure> {
                $params
            }

            fn result($output: <Self as $crate::Operation>::Output, $shape: $shape_ty) -> $result {
                $shaped
            }
        }
    };
}

/// Declares an enum with one value per variant, each of its own type: the
/// input or output of an operation merged along one noun axis, such as the
/// provider kind. It serializes as the bare value, and its schema is the
/// first variant's, so every variant's type must advertise that schema.
macro_rules! one_of {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $(#[$first_meta:meta])* $first:ident($first_ty:ident),
            $($(#[$variant_meta:meta])* $variant:ident($ty:ident),)+
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Debug, serde::Serialize)]
        #[serde(untagged)]
        pub enum $name<$first_ty, $($ty),+> {
            $(#[$first_meta])* $first($first_ty),
            $($(#[$variant_meta])* $variant($ty),)+
        }

        #[cfg(feature = "mcp")]
        impl<$first_ty: schemars::JsonSchema, $($ty),+> schemars::JsonSchema
            for $name<$first_ty, $($ty),+>
        {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                $first_ty::schema_name()
            }

            fn schema_id() -> std::borrow::Cow<'static, str> {
                $first_ty::schema_id()
            }

            fn inline_schema() -> bool {
                $first_ty::inline_schema()
            }

            fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
                $first_ty::json_schema(generator)
            }
        }
    };
}

pub(crate) use {args, cli, mcp, one_of};
