use sqlx::postgres::PgPoolOptions;
use sqlx::{AssertSqlSafe, Executor, PgPool};

use super::{RoleName, migrate};

const SERVICE_ROLE: &str = "heist_service_test";

pub(crate) async fn service_pool(owner: &PgPool) -> PgPool {
    let role = RoleName::parse(SERVICE_ROLE).expect("SERVICE_ROLE is a valid role name");
    create_test_role(owner, SERVICE_ROLE).await;

    let options = owner.connect_options().as_ref().clone();
    migrate(options.clone(), &role)
        .await
        .expect("migrations apply to the test database");

    PgPoolOptions::new()
        .connect_with(options.options([("role", SERVICE_ROLE)]))
        .await
        .expect("the owner can act as the test service role")
}

async fn create_test_role(owner: &PgPool, role: &str) {
    owner
        .execute(AssertSqlSafe(format!(
            "DO $$ BEGIN CREATE ROLE {role} NOLOGIN; \
             EXCEPTION WHEN duplicate_object OR unique_violation THEN NULL; END $$"
        )))
        .await
        .expect("the owner can create a test role");
    // Depuis PostgreSQL 16, créer un rôle sans être superutilisateur ne donne pas le droit
    // d'agir en son nom. INHERIT FALSE : le propriétaire n'hérite pas de ses droits.
    owner
        .execute(AssertSqlSafe(format!(
            "GRANT {role} TO CURRENT_USER WITH INHERIT FALSE, SET TRUE"
        )))
        .await
        .expect("the owner can grant itself a test role");
}

mod tests {
    use sqlx::{Executor, PgPool};

    use super::{RoleName, SERVICE_ROLE, create_test_role, migrate, service_pool};
    use crate::error::Error;

    const MIGRATOR_ROLE: &str = "heist_migrator_test";

    fn service_role() -> RoleName {
        RoleName::parse(SERVICE_ROLE).unwrap()
    }

    fn database_message(result: Result<(), Error>) -> String {
        match result {
            Err(Error::Database(sqlx::Error::Database(error))) => error.message().to_owned(),
            other => panic!("expected a database error, got {other:?}"),
        }
    }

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

    #[sqlx::test(migrations = false)]
    async fn only_the_service_role_may_connect(owner: PgPool) {
        service_pool(&owner).await;

        let (public_connect, public_temp, service_connect): (bool, bool, bool) = sqlx::query_as(
            "SELECT has_database_privilege('public', current_database(), 'CONNECT'), \
                    has_database_privilege('public', current_database(), 'TEMPORARY'), \
                    has_database_privilege($1, current_database(), 'CONNECT')",
        )
        .bind(SERVICE_ROLE)
        .fetch_one(&owner)
        .await
        .unwrap();

        assert!(!public_connect);
        assert!(!public_temp);
        assert!(service_connect);
    }

    #[sqlx::test(migrations = false)]
    async fn public_schema_is_dropped(owner: PgPool) {
        service_pool(&owner).await;

        let dropped: bool = sqlx::query_scalar("SELECT to_regnamespace('public') IS NULL")
            .fetch_one(&owner)
            .await
            .unwrap();

        assert!(dropped);
    }

    #[sqlx::test(migrations = false)]
    async fn migrations_apply_without_a_public_schema(owner: PgPool) {
        sqlx::query("DROP SCHEMA public")
            .execute(&owner)
            .await
            .unwrap();

        service_pool(&owner).await;
    }

    #[sqlx::test(migrations = false)]
    async fn migrations_fail_when_the_migrating_role_does_not_own_the_database(owner: PgPool) {
        service_pool(&owner).await;
        owner
            .execute(
                "DO $$ BEGIN EXECUTE format('GRANT TEMPORARY ON DATABASE %I TO PUBLIC', \
                 current_database()); END $$",
            )
            .await
            .unwrap();
        create_test_role(&owner, MIGRATOR_ROLE).await;
        let options = owner.connect_options().as_ref().clone();

        let result = migrate(options.options([("role", MIGRATOR_ROLE)]), &service_role()).await;

        let message = database_message(result);
        assert!(message.contains("must own database"), "{message}");
    }

    #[sqlx::test(migrations = false)]
    async fn migrations_name_what_keeps_the_public_schema(owner: PgPool) {
        create_test_role(&owner, SERVICE_ROLE).await;
        owner
            .execute("CREATE TABLE public.leftover (id bigint)")
            .await
            .unwrap();

        let result = migrate(owner.connect_options().as_ref().clone(), &service_role()).await;

        let message = database_message(result);
        assert!(message.contains("leftover"), "{message}");
    }
}
