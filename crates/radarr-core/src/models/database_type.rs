//! The database engine backing the server.

use super::wire_enum::wire_enum;

wire_enum! {
    open
    /// Which database engine the server is configured to use.
    #[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
    pub enum DatabaseType {
        /// SQLite.
        SqLite = "sqLite",
        /// PostgreSQL.
        PostgreSql = "postgreSQL",
    }
}
