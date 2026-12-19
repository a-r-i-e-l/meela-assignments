use super::*;
use poem::{Request, http::Method};
use std::{fs, process::Command};
use tempfile::tempdir;

async fn request(app: &impl Endpoint, method: Method, path: &str, status: StatusCode) -> Response {
    let req = Request::builder()
        .method(method)
        .uri(path.parse().unwrap())
        .finish();
    let response = app.get_response(req).await;
    assert_eq!(response.status(), status, "{path}");
    response
}

async fn assert_json(response: Response, expected: &str) {
    assert_eq!(
        response.content_type(),
        Some("application/json; charset=utf-8")
    );
    assert_eq!(response.into_body().into_string().await.unwrap(), expected);
}

#[tokio::test]
async fn greeting_binds_apostrophe() {
    let dir = tempdir().unwrap();
    let api = app(init_pool("sqlite::memory:").await.unwrap(), dir.path());
    let response = request(&api, Method::GET, "/api/hello/O%27Neil", StatusCode::OK).await;
    assert_json(response, r#"{"hello":"Hello O'Neil"}"#).await;
}

#[tokio::test]
async fn database_error_returns_generic_json() {
    let dir = tempdir().unwrap();
    let pool = init_pool("sqlite::memory:").await.unwrap();
    pool.close().await;
    let api = app(pool, dir.path());
    let response = request(
        &api,
        Method::GET,
        "/api/hello/Test",
        StatusCode::INTERNAL_SERVER_ERROR,
    )
    .await;
    assert_json(response, r#"{"error":"Internal server error"}"#).await;
}

async fn assert_migrations(pool: &SqlitePool) {
    let expected: Vec<_> = sqlx::migrate!()
        .iter()
        .filter(|migration| migration.migration_type.is_up_migration())
        .map(|migration| migration.version)
        .collect();
    let applied: Vec<i64> =
        sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success ORDER BY version")
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(applied, expected);
}

#[tokio::test]
async fn creates_migrates_and_reopens_database() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("test.db");
    let url = format!("sqlite://{}", file.display());
    let pool = init_pool(&url).await.unwrap();
    assert!(file.is_file());
    assert_migrations(&pool).await;
    sqlx::query("CREATE TABLE sample (value TEXT)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO sample VALUES (?)")
        .bind("fixture")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;

    let reopened = init_pool(&url).await.unwrap();
    assert_migrations(&reopened).await;
    let value: String = sqlx::query_scalar("SELECT value FROM sample")
        .fetch_one(&reopened)
        .await
        .unwrap();
    assert_eq!(value, "fixture");
    reopened.close().await;
}

#[tokio::test]
async fn serves_client_and_assets_without_masking_errors() {
    let dir = tempdir().unwrap();
    let dist = dir.path();
    fs::create_dir(dist.join("assets")).unwrap();
    let index = "<main>Test</main>";
    fs::write(dist.join("index.html"), index).unwrap();
    fs::write(dist.join("assets/app.js"), "void 0").unwrap();
    let router = app(init_pool("sqlite::memory:").await.unwrap(), dist);
    for (path, body) in [
        ("/", index),
        ("/client/step", index),
        ("/assets/app.js", "void 0"),
    ] {
        let response = request(&router, Method::GET, path, StatusCode::OK).await;
        assert_eq!(response.into_body().into_string().await.unwrap(), body);
    }
    for path in [
        "/api",
        "/api/",
        "/api/unknown",
        "/api/hello",
        "/assets/missing.js",
        "/assets/missing",
        "/missing.png",
    ] {
        for accept in ["*/*", "text/html"] {
            let req = Request::builder()
                .uri(path.parse().unwrap())
                .header("Accept", accept)
                .finish();
            let response = router.get_response(req).await;
            assert_eq!(
                response.status(),
                StatusCode::NOT_FOUND,
                "{path} ({accept})"
            );
            let body = response.into_body().into_string().await.unwrap();
            assert!(!body.contains(index), "{path} ({accept})");
        }
    }
    for path in ["/api/hello/Test", "/client/step", "/assets/app.js"] {
        request(&router, Method::POST, path, StatusCode::METHOD_NOT_ALLOWED).await;
    }
}

#[test]
fn isolates_configuration_and_prefers_exported_url() {
    // Re-run only this test in a private working directory and environment.
    if let Ok(expected) = env::var("MEELA_TEST_EXPECTED_URL") {
        let result = database_url(Path::new("."));
        if expected == "invalid" {
            assert_eq!(
                result.unwrap_err(),
                "Cannot parse backend/.env. Check dotenv syntax."
            );
        } else {
            assert_eq!(result.unwrap(), expected);
        }
        return;
    }
    let root = tempdir().unwrap();
    let backend = root.path().join("backend");
    fs::create_dir(&backend).unwrap();
    fs::write(root.path().join(".env"), "DATABASE_URL=sqlite://parent.db").unwrap();
    let check = |exported: Option<&str>, expected: &str| {
        let mut child = Command::new(env::current_exe().unwrap());
        child
            .args([
                "--exact",
                "tests::isolates_configuration_and_prefers_exported_url",
            ])
            .current_dir(&backend)
            .env_remove("DATABASE_URL")
            .env("MEELA_TEST_EXPECTED_URL", expected);
        if let Some(url) = exported {
            child.env("DATABASE_URL", url);
        }
        assert!(
            child.output().unwrap().status.success(),
            "configuration case {expected}"
        );
    };
    check(None, "sqlite://data.db");
    let file = backend.join(".env");
    fs::write(&file, "DATABASE_URL=\"sqlite://local.db\"").unwrap();
    check(None, "sqlite://local.db");
    fs::write(&file, "DATABASE_URL=sqlite://local.db\nmalformed secret").unwrap();
    check(None, "invalid");
    check(Some("sqlite://export.db"), "sqlite://export.db");
}

#[tokio::test]
async fn rejects_invalid_urls_without_echoing_values() {
    for url in [
        "",
        "bad-secret",
        "sqlite://",
        "sqlite://test.db?mode=secret",
    ] {
        let error = init_pool(url).await.unwrap_err();
        assert!(error.starts_with("Invalid DATABASE_URL"));
        assert!(!error.contains("secret"));
    }
}

async fn intake_request(
    api: &impl Endpoint,
    id: Option<&str>,
    body: &str,
    status: StatusCode,
) -> Response {
    let req = match id {
        Some(id) => Request::builder()
            .uri(format!("/api/intakes/{id}").parse().unwrap())
            .finish(),
        None => Request::builder()
            .method(Method::POST)
            .uri("/api/intakes".parse().unwrap())
            .header("Content-Type", "application/json")
            .body(body.to_owned()),
    };
    let response = api.get_response(req).await;
    assert_eq!(response.status(), status);
    assert_eq!(response.headers()["cache-control"], "no-store");
    response
}

#[tokio::test]
async fn intakes_reopen_separately_and_helper_only_lists_unfinished_links() {
    let dir = tempdir().unwrap();
    let url = format!("sqlite://{}", dir.path().join("drafts.db").display());
    let pool = init_pool(&url).await.unwrap();
    let api = app(pool.clone(), dir.path());
    let mut drafts = Vec::new();
    for choice in ["self", "couple"] {
        let body = format!(r#"{{"therapy_for":"{choice}"}}"#);
        let response = intake_request(&api, None, &body, StatusCode::CREATED).await;
        let draft = response
            .into_body()
            .into_json::<intakes::Draft>()
            .await
            .unwrap();
        assert!(uuid::Uuid::try_parse(&draft.id).is_ok_and(|id| id.get_version_num() == 4));
        assert!(draft.therapy_for == choice && draft.step == 2);
        drafts.push(draft);
    }
    assert!(drafts[0].id != drafts[1].id);
    pool.close().await;

    let pool = init_pool(&url).await.unwrap();
    let api = app(pool.clone(), dir.path());
    for draft in &drafts {
        let response = intake_request(&api, Some(&draft.id), "", StatusCode::OK).await;
        let saved = response
            .into_body()
            .into_json::<intakes::Draft>()
            .await
            .unwrap();
        assert!(saved.id == draft.id && saved.therapy_for == draft.therapy_for && saved.step == 2);
    }
    sqlx::query("UPDATE intakes SET completed = 1 WHERE id = ?")
        .bind(&drafts[0].id)
        .execute(&pool)
        .await
        .unwrap();
    let links = intakes::draft_links(&pool).await.unwrap();
    assert!(links == [format!("http://{ADDRESS}/intake/{}", drafts[1].id)]);
}

#[tokio::test]
async fn intakes_reject_invalid_input_and_never_create_on_lookup() {
    let dir = tempdir().unwrap();
    let url = format!("sqlite://{}", dir.path().join("drafts.db").display());
    let pool = init_pool(&url).await.unwrap();
    let api = app(pool.clone(), dir.path());
    for body in [
        "{",
        "{}",
        r#"{"therapy_for":"invalid"}"#,
        r#"{"therapy_for":"self","step":1}"#,
    ] {
        let response = intake_request(&api, None, body, StatusCode::BAD_REQUEST).await;
        assert_json(response, r#"{"error":"Invalid choice"}"#).await;
    }
    let unknown = uuid::Uuid::new_v4().to_string();
    intake_request(&api, Some(&unknown), "", StatusCode::NOT_FOUND).await;
    assert!(intakes::draft_links(&pool).await.unwrap().is_empty());
    pool.close().await;
    for id in [None, Some(unknown.as_str())] {
        let response = intake_request(
            &api,
            id,
            r#"{"therapy_for":"self"}"#,
            StatusCode::INTERNAL_SERVER_ERROR,
        )
        .await;
        assert_json(response, r#"{"error":"Internal server error"}"#).await;
    }
}
