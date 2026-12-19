use std::{env, path::Path};

use poem::{
    Endpoint, EndpointExt, IntoResponse, Response, Route, Server,
    endpoint::{StaticFileEndpoint, StaticFilesEndpoint, make},
    get, handler,
    http::StatusCode,
    listener::TcpListener,
    post,
    web::{Data, Json, Path as RoutePath},
};
use serde::Serialize;
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};

mod intakes;

#[cfg(test)]
mod tests;

const DEFAULT_URL: &str = "sqlite://data.db";
const ADDRESS: &str = "127.0.0.1:3005";

fn database_url(backend: &Path) -> Result<String, &'static str> {
    match env::var("DATABASE_URL") {
        Ok(url) => return Ok(url),
        Err(env::VarError::NotUnicode(_)) => return Err("DATABASE_URL must be valid UTF-8"),
        Err(env::VarError::NotPresent) => {}
    }

    // dotenv::var searches parent directories. Parse just this file without changing the process.
    #[allow(deprecated)]
    let entries = match dotenv::from_path_iter(backend.join(".env")) {
        Ok(entries) => entries,
        Err(err) if err.not_found() => return Ok(DEFAULT_URL.into()),
        Err(_) => return Err("Cannot read backend/.env. Check file permissions."),
    };
    let mut url = None;
    for entry in entries {
        let (key, value) = entry.map_err(|_| "Cannot parse backend/.env. Check dotenv syntax.")?;
        if key == "DATABASE_URL" {
            url.get_or_insert(value);
        }
    }
    Ok(url.unwrap_or_else(|| DEFAULT_URL.into()))
}

async fn init_pool(url: &str) -> Result<SqlitePool, &'static str> {
    const INVALID_URL: &str =
        "Invalid DATABASE_URL. Expected a SQLite URL such as sqlite://data.db.";
    let options: SqliteConnectOptions = url.parse().map_err(|_| INVALID_URL)?;
    // SQLx also accepts arbitrary strings as bare filenames.
    if !url.starts_with("sqlite:") || options.get_filename().as_os_str().is_empty() {
        return Err(INVALID_URL);
    }
    let pool = SqlitePool::connect_with(options.create_if_missing(true))
        .await
        .map_err(|_| "Cannot open SQLite. Check the DATABASE_URL path and write permissions.")?;
    sqlx::migrate!()
        .run(&pool)
        .await
        .map_err(|_| "SQLite migration failed. Check migration history and write permissions.")?;
    Ok(pool)
}

#[derive(Serialize)]
struct HelloResponse {
    hello: String,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: &'static str,
}

#[handler]
async fn hello(Data(pool): Data<&SqlitePool>, RoutePath(name): RoutePath<String>) -> Response {
    match sqlx::query_scalar("SELECT 'Hello ' || ?")
        .bind(name)
        .fetch_one(pool)
        .await
    {
        Ok(hello) => Json(HelloResponse { hello }).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "Internal server error",
            }),
        )
            .into_response(),
    }
}

fn app(pool: SqlitePool, dist: &Path) -> impl Endpoint + 'static {
    let api = Route::new()
        .at("/hello/:name", get(hello))
        .at("/intakes", post(intakes::create))
        .at("/intakes/:id", get(intakes::load).put(intakes::save))
        .around(|endpoint, req| async move {
            Ok(endpoint
                .get_response(req)
                .await
                .with_header("Cache-Control", "no-store"))
        });
    let dist = dist.to_owned();
    let client = make(move |req| {
        let dist = dist.clone();
        async move {
            let path = req.uri().path();
            if path == "/assets"
                || path.starts_with("/assets/")
                || Path::new(path).extension().is_some()
            {
                StaticFilesEndpoint::new(dist).call(req).await
            } else {
                StaticFileEndpoint::new(dist.join("index.html"))
                    .call(req)
                    .await
            }
        }
    });
    Route::new()
        .nest("/api", api)
        .at("*", get(client))
        .data(pool)
}

#[tokio::main]
async fn main() -> Result<(), &'static str> {
    env_logger::init();
    let backend = Path::new(env!("CARGO_MANIFEST_DIR"));
    let pool = init_pool(&database_url(backend)?).await?;
    if env::args().nth(1).as_deref() == Some("drafts") {
        for link in intakes::draft_links(&pool)
            .await
            .map_err(|_| "Cannot list drafts.")?
        {
            println!("{link}");
        }
        return Ok(());
    }
    let dist = backend.parent().unwrap().join("frontend/dist");
    Server::new(TcpListener::bind(ADDRESS))
        .run(app(pool, &dist))
        .await
        .map_err(|_| "Cannot serve on 127.0.0.1:3005. Check whether the port is available.")
}
