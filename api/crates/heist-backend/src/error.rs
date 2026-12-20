#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error(
        "invalid PostgreSQL role name {0:?}: expected 1 to 63 lowercase ASCII letters, digits or underscores, not starting with a digit"
    )]
    InvalidRoleName(String),
    #[error("PostgreSQL role name {0:?} is reserved (public, none or pg_*)")]
    ReservedRoleName(String),
    #[error("timed out connecting to the database")]
    ConnectTimeout,
    #[error("database error")]
    Database(#[from] sqlx::Error),
    #[error("cannot apply migrations")]
    Migrate(#[from] sqlx::migrate::MigrateError),
}
