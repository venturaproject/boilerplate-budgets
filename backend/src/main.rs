use std::sync::Arc;

use boilerplate_budgets::{
    application::{
        api_clients::ApiClientService, auth::AuthService, finance::FinanceService,
        notifications::NotificationService,
    },
    config::Config,
    infrastructure::{
        http,
        persistence::{
            postgres_api_clients::PostgresApiClientRepository,
            postgres_auth::PostgresAuthRepository, postgres_finance::PostgresFinanceRepository,
            postgres_notifications::PostgresNotificationRepository,
        },
        security::{Argon2PasswordService, RandomSessionTokenGenerator},
    },
};
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_span_events(
            tracing_subscriber::fmt::format::FmtSpan::NEW
                | tracing_subscriber::fmt::format::FmtSpan::CLOSE,
        )
        .with_env_filter(
            std::env::var("RUST_LOG")
                .unwrap_or_else(|_| "boilerplate_budgets=info,tower_http=info".into()),
        )
        .init();

    let config = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;

    let auth = Arc::new(AuthService::new(
        Arc::new(PostgresAuthRepository::new(pool.clone())),
        Arc::new(Argon2PasswordService),
        Arc::new(RandomSessionTokenGenerator),
    ));
    auth.ensure_initial_admin(&config.admin_email, &config.admin_password)
        .await?;

    let finance = Arc::new(FinanceService::new(Arc::new(
        PostgresFinanceRepository::new(pool.clone()),
    )));
    let notifications = Arc::new(NotificationService::new(Arc::new(
        PostgresNotificationRepository::new(pool.clone()),
    )));
    let api_clients = Arc::new(ApiClientService::new(
        Arc::new(PostgresApiClientRepository::new(pool)),
        Arc::new(RandomSessionTokenGenerator),
    ));
    let app = http::router(
        auth,
        finance,
        notifications,
        api_clients,
        config.cookie_secure,
    )
    .layer(
        tower_http::trace::TraceLayer::new_for_http()
            .make_span_with(|request: &axum::http::Request<axum::body::Body>| {
                let request_id = request
                    .headers()
                    .get("x-request-id")
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or("missing")
                    .to_owned();
                tracing::info_span!(
                    "http_request",
                    method = %request.method(),
                    path = %request.uri().path(),
                    request_id = %request_id,
                )
            })
            .on_request(tower_http::trace::DefaultOnRequest::new().level(tracing::Level::INFO))
            .on_response(tower_http::trace::DefaultOnResponse::new().level(tracing::Level::INFO)),
    );
    let listener = tokio::net::TcpListener::bind(config.api_bind).await?;
    tracing::info!(address = %config.api_bind, "budgets API listening");
    axum::serve(listener, app).await?;
    Ok(())
}
