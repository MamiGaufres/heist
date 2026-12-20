use sqlx::{AssertSqlSafe, PgConnection};

use crate::error::Error;

const SCHEMA: &str = "heist";
const MAX_IDENTIFIER_LEN: usize = 63;

pub(crate) const SERVICE_PRIVILEGES: &[TablePrivileges] = &[];

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "aucune table n'est encore déclarée dans SERVICE_PRIVILEGES"
    )
)]
#[derive(Debug, Clone, Copy)]
pub(crate) enum Privilege {
    Select,
    Insert,
    Update,
    Delete,
}

impl Privilege {
    const fn keyword(self) -> &'static str {
        match self {
            Self::Select => "SELECT",
            Self::Insert => "INSERT",
            Self::Update => "UPDATE",
            Self::Delete => "DELETE",
        }
    }
}

pub(crate) struct TablePrivileges {
    pub(crate) table: &'static str,
    pub(crate) privileges: &'static [Privilege],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RoleName(String);

impl RoleName {
    pub(crate) fn parse(name: &str) -> Result<Self, Error> {
        let mut chars = name.chars();
        let valid = name.len() <= MAX_IDENTIFIER_LEN
            && chars
                .next()
                .is_some_and(|first| first.is_ascii_lowercase() || first == '_')
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !valid {
            return Err(Error::InvalidRoleName(name.to_owned()));
        }
        // Même entre guillemets, PostgreSQL lit "public" comme le pseudo-rôle PUBLIC :
        // les droits du service iraient à tous les rôles.
        if matches!(name, "public" | "none") || name.starts_with("pg_") {
            return Err(Error::ReservedRoleName(name.to_owned()));
        }
        Ok(Self(name.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

pub(crate) async fn restrict_public_access(
    connection: &mut PgConnection,
    role: &RoleName,
) -> Result<(), Error> {
    sqlx::raw_sql(AssertSqlSafe(public_access_statement(role)))
        .execute(&mut *connection)
        .await?;
    Ok(())
}

// Sans être propriétaire de la base, REVOKE et GRANT n'émettent qu'un avertissement. Un DROP refusé
// porte le propriétaire ou les objets dans son DETAIL, que l'erreur affichée par sqlx omet.
fn public_access_statement(role: &RoleName) -> String {
    let role = role.as_str();
    format!(
        r#"DO $$
DECLARE
    public_namespace oid;
    public_owner oid;
    public_objects text;
BEGIN
IF NOT pg_has_role((SELECT datdba FROM pg_database WHERE datname = current_database()), 'USAGE') THEN
    RAISE EXCEPTION 'the migrating role must own database %', current_database();
END IF;
SELECT oid, nspowner INTO public_namespace, public_owner FROM pg_namespace WHERE nspname = 'public';
IF FOUND THEN
    IF NOT pg_has_role(public_owner, 'USAGE') THEN
        RAISE EXCEPTION 'schema public belongs to %: run ALTER SCHEMA public OWNER TO pg_database_owner',
            public_owner::regrole;
    END IF;
    SELECT string_agg(pg_describe_object(classid, objid, objsubid), ', ' ORDER BY objid)
    INTO public_objects
    FROM pg_depend
    WHERE refclassid = 'pg_namespace'::regclass
        AND refobjid = public_namespace
        AND deptype = 'n';
    IF public_objects IS NOT NULL THEN
        RAISE EXCEPTION 'schema public must be empty to be dropped, it holds: %', public_objects;
    END IF;
    DROP SCHEMA public;
END IF;
EXECUTE format('REVOKE ALL ON DATABASE %I FROM PUBLIC', current_database());
EXECUTE format('GRANT CONNECT ON DATABASE %I TO "{role}"', current_database());
END $$"#
    )
}

pub(crate) async fn apply(
    connection: &mut PgConnection,
    role: &RoleName,
    declared: &[TablePrivileges],
) -> Result<(), Error> {
    for statement in statements(role, declared) {
        sqlx::raw_sql(AssertSqlSafe(statement))
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

fn statements(role: &RoleName, declared: &[TablePrivileges]) -> Vec<String> {
    let role = role.as_str();
    let mut statements = vec![
        format!(r#"GRANT USAGE ON SCHEMA {SCHEMA} TO "{role}""#),
        format!(r#"REVOKE ALL ON ALL TABLES IN SCHEMA {SCHEMA} FROM "{role}""#),
    ];
    statements.extend(
        declared
            .iter()
            .filter(|table| !table.privileges.is_empty())
            .map(|table| {
                let privileges = table
                    .privileges
                    .iter()
                    .map(|privilege| privilege.keyword())
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    r#"GRANT {privileges} ON {SCHEMA}."{}" TO "{role}""#,
                    table.table
                )
            }),
    );
    statements
}

#[cfg(test)]
mod tests {
    use super::{Privilege, RoleName, TablePrivileges, statements};
    use crate::error::Error;

    #[test]
    fn role_name_accepts_a_plain_identifier() {
        assert_eq!(
            RoleName::parse("heist_service").unwrap().as_str(),
            "heist_service"
        );
    }

    #[test]
    fn role_name_rejects_what_would_need_quoting() {
        for name in [
            "",
            "1service",
            "Heist",
            "heist-service",
            r#"x" TO public; --"#,
        ] {
            assert!(RoleName::parse(name).is_err(), "{name:?} was accepted");
        }
    }

    #[test]
    fn role_name_rejects_reserved_names() {
        for name in ["public", "none", "pg_database_owner", "pg_"] {
            assert!(
                matches!(RoleName::parse(name), Err(Error::ReservedRoleName(_))),
                "{name:?} was accepted"
            );
        }
        assert!(RoleName::parse("public_api").is_ok());
    }

    #[test]
    fn role_name_rejects_names_postgres_would_truncate() {
        assert!(RoleName::parse(&"a".repeat(63)).is_ok());
        assert!(RoleName::parse(&"a".repeat(64)).is_err());
    }

    #[test]
    fn statements_revoke_everything_before_granting_declared_privileges() {
        let role = RoleName::parse("heist_service").unwrap();
        let declared = [
            TablePrivileges {
                table: "players",
                privileges: &[Privilege::Select, Privilege::Insert],
            },
            TablePrivileges {
                table: "scores",
                privileges: &[],
            },
        ];

        assert_eq!(
            statements(&role, &declared),
            [
                r#"GRANT USAGE ON SCHEMA heist TO "heist_service""#,
                r#"REVOKE ALL ON ALL TABLES IN SCHEMA heist FROM "heist_service""#,
                r#"GRANT SELECT, INSERT ON heist."players" TO "heist_service""#,
            ]
        );
    }

    #[test]
    fn privilege_keywords() {
        let all = [
            Privilege::Select,
            Privilege::Insert,
            Privilege::Update,
            Privilege::Delete,
        ];
        let keywords: Vec<_> = all.iter().map(|privilege| privilege.keyword()).collect();
        assert_eq!(keywords, ["SELECT", "INSERT", "UPDATE", "DELETE"]);
    }
}
