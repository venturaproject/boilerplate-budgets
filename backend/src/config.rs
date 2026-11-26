use std::net::SocketAddr;

pub struct Config {
    pub database_url: String,
    pub api_bind: SocketAddr,
    pub admin_email: String,
    pub admin_password: String,
    pub cookie_secure: bool,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let cookie_secure = match std::env::var("BUDGETS_COOKIE_SECURE") {
            Ok(value) => value.parse::<bool>()?,
            Err(std::env::VarError::NotPresent) => true,
            Err(error) => return Err(error.into()),
        };
        Ok(Self {
            database_url: std::env::var("DATABASE_URL")?,
            api_bind: std::env::var("BUDGETS_API_BIND")
                .unwrap_or_else(|_| "0.0.0.0:8000".into())
                .parse()?,
            admin_email: std::env::var("BUDGETS_ADMIN_EMAIL")
                .unwrap_or_else(|_| "admin@localhost".into()),
            admin_password: std::env::var("BUDGETS_ADMIN_PASSWORD")?,
            cookie_secure,
        })
    }
}
