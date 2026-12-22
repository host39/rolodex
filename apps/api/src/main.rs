use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use rolodex_database as database;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::{env, time::Duration};
use subtle::ConstantTimeEq;
use tokio::{net::TcpListener, signal};
use uuid::Uuid;

#[derive(Clone)]
struct Vault {
    pool: PgPool,
    bearer: String,
    capacity: std::sync::Arc<tokio::sync::Semaphore>,
}

async fn authorize(State(vault): State<Vault>, request: Request, next: Next) -> Response {
    let mut values = request.headers().get_all(header::AUTHORIZATION).iter();
    let valid = values
        .next()
        .is_some_and(|value| bool::from(value.as_bytes().ct_eq(vault.bearer.as_bytes())));
    if !valid || values.next().is_some() {
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer")],
        )
            .into_response();
    }
    let Ok(_permit) = vault.capacity.try_acquire() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let Ok(mut response) = tokio::time::timeout(Duration::from_secs(30), next.run(request)).await
    else {
        return StatusCode::REQUEST_TIMEOUT.into_response();
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    response
}

fn unavailable(_: sqlx::Error) -> StatusCode {
    tracing::error!("api.database.request-failed");
    StatusCode::SERVICE_UNAVAILABLE
}

#[derive(Deserialize)]
struct Cursor {
    after: Option<Uuid>,
}

#[derive(Serialize)]
struct Page {
    ids: Vec<Uuid>,
}

async fn list(
    State(vault): State<Vault>,
    Query(cursor): Query<Cursor>,
) -> Result<Json<Page>, StatusCode> {
    let ids = database::list(&vault.pool, cursor.after)
        .await
        .map_err(unavailable)?;
    Ok(Json(Page { ids }))
}

async fn read(State(vault): State<Vault>, Path(id): Path<Uuid>) -> Result<Response, StatusCode> {
    let (revision, bytes) = database::read(&vault.pool, id)
        .await
        .map_err(unavailable)?
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(([(header::ETAG, format!("\"{revision}\""))], bytes).into_response())
}

fn revision(headers: &HeaderMap) -> Result<i64, StatusCode> {
    let mut values = headers.get_all(header::IF_MATCH).iter();
    let value = values.next().ok_or(StatusCode::PRECONDITION_REQUIRED)?;
    let invalid = StatusCode::BAD_REQUEST;
    let tag = value.to_str().map_err(|_| invalid)?;
    let number = tag
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .and_then(|s| s.parse::<i64>().ok())
        .ok_or(invalid)?;
    if values.next().is_some() || !(0..i64::MAX).contains(&number) || tag != format!("\"{number}\"")
    {
        return Err(invalid);
    }
    Ok(number)
}

async fn write(
    State(vault): State<Vault>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Result<Response, StatusCode> {
    let expected = revision(&headers)?;
    if bytes.len() < 28 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let saved = database::write(&vault.pool, id, expected, &bytes)
        .await
        .map_err(unavailable)?
        .ok_or(StatusCode::PRECONDITION_FAILED)?;
    Ok((
        StatusCode::NO_CONTENT,
        [(header::ETAG, format!("\"{saved}\""))],
    )
        .into_response())
}

async fn remove(
    State(vault): State<Vault>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<StatusCode, StatusCode> {
    let expected = revision(&headers)?;
    if database::delete(&vault.pool, id, expected)
        .await
        .map_err(unavailable)?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(StatusCode::PRECONDITION_FAILED)
    }
}

async fn ready(State(vault): State<Vault>) -> Result<StatusCode, StatusCode> {
    database::ready(&vault.pool).await.map_err(unavailable)?;
    Ok(StatusCode::OK)
}

async fn shutdown() {
    let mut terminate = signal::unix::signal(signal::unix::SignalKind::terminate())
        .expect("Install signal handler");
    tokio::select! {
        _ = terminate.recv() => (),
        _ = signal::ctrl_c() => (),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .init();
    let command = env::args().nth(1);
    let address = env::var("BIND").unwrap_or_else(|_| "127.0.0.1:3000".into());
    if command.as_deref() == Some("probe") {
        return probe(&address);
    }
    let migrate = match command.as_deref() {
        Some("migrate") => true,
        None => false,
        _ => return Err("Expected migrate, probe or no arguments".into()),
    };
    let apply = migrate
        || env::var("AUTO_MIGRATE")
            .unwrap_or_else(|_| "true".into())
            .parse::<bool>()?;
    let token = env::var("ROLODEX_TOKEN").unwrap_or_default();
    if !migrate && (token.len() < 32 || !token.bytes().all(|byte| byte.is_ascii_graphic())) {
        return Err("Set ROLODEX_TOKEN to a random secret of at least 32 ASCII characters".into());
    }
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&env::var("DATABASE_URL")?)
        .await
        .map_err(|_| "Check DATABASE_URL and database availability")?;
    database::prepare(&pool, apply)
        .await
        .map_err(|_| "Check schema and migration history. Run migrate for pending migrations.")?;
    if migrate {
        return Ok(());
    }
    let vault = Vault {
        pool,
        capacity: std::sync::Arc::new(tokio::sync::Semaphore::new(8)),
        bearer: format!("Bearer {token}"),
    };
    let app = Router::new()
        .route("/v1/records", get(list))
        .route("/v1/records/{id}", get(read).put(write).delete(remove))
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
        .route_layer(middleware::from_fn_with_state(vault.clone(), authorize))
        .route("/ready", get(ready))
        .route("/health", get(|| async { StatusCode::OK }))
        .with_state(vault);
    axum::serve(TcpListener::bind(address).await?, app)
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

fn probe(address: &str) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{Read, Write};
    let mut socket = std::net::TcpStream::connect(address)?;
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    socket.write_all(b"GET /ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut status = [0; 12];
    socket.read_exact(&mut status)?;
    if &status != b"HTTP/1.1 200" {
        return Err("Service unavailable".into());
    }
    Ok(())
}
