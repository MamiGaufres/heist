mod grants;
#[cfg(test)]
pub(crate) mod testing;

use std::time::Duration;

use secrecy::{ExposeSecret, SecretString};
use sqlx::postgres::PgConnectOptions;
use sqlx::{Connection, PgConnection};

use crate::error::Error;

pub(crate) use grants::RoleName;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
// « heist » en ASCII.
const GRANTS_LOCK_KEY: i64 = 0x68_65_69_73_74;

pub(crate) async fn run(owner_url: &SecretString, service_role: &RoleName) -> Result<(), Error> {
    let owner: PgConnectOptions = owner_url.expose_secret().parse()?;
    migrate(owner, service_role).await
}

async fn migrate(owner: PgConnectOptions, service_role: &RoleName) -> Result<(), Error> {
    let options = owner.options([("search_path", "pg_catalog")]);
    let mut connection =
        tokio::time::timeout(CONNECT_TIMEOUT, PgConnection::connect_with(&options))
            .await
            .map_err(|_| Error::ConnectTimeout)??;

    // Avant les migrations : si le rôle qui migre ne possède pas la base, l'étape échoue
    // sans avoir rien changé.
    let mut transaction = connection.begin().await?;
    lock_grants(&mut transaction).await?;
    grants::restrict_public_access(&mut transaction, service_role).await?;
    transaction.commit().await?;

    sqlx::migrate!().run(&mut connection).await?;
    tracing::info!("migrations applied");

    let mut transaction = connection.begin().await?;
    lock_grants(&mut transaction).await?;
    grants::apply(&mut transaction, service_role, grants::SERVICE_PRIVILEGES).await?;
    transaction.commit().await?;
    tracing::info!(role = service_role.as_str(), "service privileges applied");

    connection.close().await?;
    Ok(())
}

// Le verrou de sqlx ne couvre que les migrations : sans celui-ci, deux étapes simultanées
// entremêleraient leurs REVOKE et GRANT.
async fn lock_grants(transaction: &mut PgConnection) -> Result<(), Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(GRANTS_LOCK_KEY)
        .execute(transaction)
        .await?;
    Ok(())
}
