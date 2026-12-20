use std::env::{self, VarError};
use std::net::SocketAddr;

use anyhow::{Context, bail};
use secrecy::SecretString;

use crate::migration::RoleName;

pub(crate) struct ServeConfig {
    pub(crate) listen_addr: SocketAddr,
}

impl ServeConfig {
    pub(crate) fn from_env() -> anyhow::Result<Self> {
        let listen_addr = required_var("HEIST_LISTEN_ADDR")?
            .parse()
            .context("HEIST_LISTEN_ADDR is not a socket address")?;
        Ok(Self { listen_addr })
    }
}

pub(crate) struct MigrateConfig {
    pub(crate) owner_url: SecretString,
    pub(crate) service_role: RoleName,
}

impl MigrateConfig {
    pub(crate) fn from_env() -> anyhow::Result<Self> {
        let owner_url = SecretString::from(required_var("DATABASE_URL")?);
        let service_role = RoleName::parse(&required_var("HEIST_SERVICE_ROLE")?)?;
        Ok(Self {
            owner_url,
            service_role,
        })
    }
}

// Pas de `VarError` en cause : son message reprend la valeur, qui peut être un secret.
fn required_var(name: &str) -> anyhow::Result<String> {
    match env::var(name) {
        Ok(value) => Ok(value),
        Err(VarError::NotPresent) => bail!("{name} is not set"),
        Err(VarError::NotUnicode(_)) => bail!("{name} is not valid UTF-8"),
    }
}
