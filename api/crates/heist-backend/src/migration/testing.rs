use sqlx::postgres::PgPoolOptions;
use sqlx::{AssertSqlSafe, Executor, PgPool};

use super::{RoleName, migrate};

const SERVICE_ROLE: &str = "heist_service_test";

pub(crate) async fn service_pool(owner: &PgPool) -> PgPool {
    let role = RoleName::parse(SERVICE_ROLE).expect("SERVICE_ROLE is a valid role name");
    owner
        .execute(AssertSqlSafe(format!(
            "DO $$ BEGIN CREATE ROLE {SERVICE_ROLE} NOLOGIN; \
             EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL; END $$"
        )))
        .await
        .expect("the owner can create the test service role");
    // Depuis PostgreSQL 16, créer un rôle sans être superutilisateur ne donne pas le droit
    // d'agir en son nom. INHERIT FALSE : le propriétaire n'hérite pas de ses droits.
    owner
        .execute(AssertSqlSafe(format!(
            "GRANT {SERVICE_ROLE} TO CURRENT_USER WITH INHERIT FALSE, SET TRUE"
        )))
        .await
        .expect("the owner can grant itself the test service role");

    let options = owner.connect_options().as_ref().clone();
    migrate(options.clone(), &role)
        .await
        .expect("migrations apply to the test database");

    PgPoolOptions::new()
        .connect_with(options.options([("role", SERVICE_ROLE)]))
        .await
        .expect("the owner can act as the test service role")
}

mod tests {
    use sqlx::PgPool;

    use super::{SERVICE_ROLE, service_pool};

    #[sqlx::test(migrations = false)]
    async fn service_pool_acts_as_the_service_role(owner: PgPool) {
        let pool = service_pool(&owner).await;

        let user: String = sqlx::query_scalar("SELECT current_user::text")
            .fetch_one(&pool)
            .await
            .unwrap();

        assert_eq!(user, SERVICE_ROLE);
    }

    #[sqlx::test(migrations = false)]
    async fn service_role_cannot_create_tables(owner: PgPool) {
        let pool = service_pool(&owner).await;

        let result = sqlx::query("CREATE TABLE heist.intruder (id bigint)")
            .execute(&pool)
            .await;

        assert!(result.is_err());
    }
}
