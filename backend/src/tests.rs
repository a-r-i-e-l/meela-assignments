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

async fn new_draft(api: &impl Endpoint) -> intakes::Draft {
    intake_request(api, None, r#"{"therapy_for":"self"}"#, StatusCode::CREATED)
        .await
        .into_body()
        .into_json()
        .await
        .unwrap()
}

async fn reopen(api: &impl Endpoint, id: &str) -> intakes::Draft {
    intake_request(api, Some(id), "", StatusCode::OK)
        .await
        .into_body()
        .into_json()
        .await
        .unwrap()
}

async fn put(api: &impl Endpoint, id: &str, body: &str, expected: StatusCode) {
    let req = Request::builder()
        .method(Method::PUT)
        .uri(format!("/api/intakes/{id}").parse().unwrap())
        .header("Content-Type", "application/json")
        .body(body.to_owned());
    let response = api.get_response(req).await;
    assert_eq!(response.status(), expected);
    assert_eq!(response.headers()["cache-control"], "no-store");
}

#[tokio::test]
async fn draft_progress_survives_restart_choice_change_and_clear() {
    let dir = tempdir().unwrap();
    let url = format!("sqlite://{}", dir.path().join("drafts.db").display());
    let pool = init_pool(&url).await.unwrap();
    let api = app(pool.clone(), dir.path());
    let id = new_draft(&api).await.id;
    let other = new_draft(&api).await.id;
    let body =
        r#"{"therapy_for":"self","help_with":"  I'm 🌱\n<b>still…</b>  ","step":1,"revision":0}"#;
    put(&api, &id, body, StatusCode::NO_CONTENT).await;
    pool.close().await;

    let api = app(init_pool(&url).await.unwrap(), dir.path());
    let text = "  I'm 🌱\n<b>still…</b>  ";
    let draft = reopen(&api, &id).await;
    assert!(draft.help_with == text && draft.step == 1 && draft.revision == 1);
    let changed =
        r#"{"therapy_for":"couple","help_with":"  I'm 🌱\n<b>still…</b>  ","step":2,"revision":1}"#;
    put(&api, &id, changed, StatusCode::NO_CONTENT).await;
    let draft = reopen(&api, &id).await;
    assert!(draft.therapy_for == "couple" && draft.help_with == text && draft.step == 2);
    let clear = r#"{"therapy_for":"couple","help_with":"","step":2,"revision":2}"#;
    put(&api, &id, clear, StatusCode::NO_CONTENT).await;
    let draft = reopen(&api, &id).await;
    assert!(draft.help_with.is_empty() && draft.revision == 3 && draft.therapy_for == "couple");
    let untouched = reopen(&api, &other).await;
    assert!(
        untouched.revision == 0
            && untouched.therapy_for == "self"
            && untouched.help_with.is_empty()
    );
}

#[tokio::test]
async fn draft_progress_validates_before_saving_or_advancing() {
    let dir = tempdir().unwrap();
    let pool = init_pool(&format!(
        "sqlite://{}",
        dir.path().join("drafts.db").display()
    ))
    .await
    .unwrap();
    let api = app(pool, dir.path());
    let id = new_draft(&api).await.id;
    let body = |text: &str, step, revision| {
        format!(
            r#"{{"therapy_for":"self","help_with":"{text}","step":{step},"revision":{revision}}}"#
        )
    };
    let spaces = " \u{2003} ";
    put(&api, &id, &body(spaces, 2, 0), StatusCode::NO_CONTENT).await;
    for invalid in [
        "{}".into(),
        body("ok", 2, 1).replace("self", "invalid"),
        body("ok", 0, 1),
        body("ok", 4, 1),
        body("ok", 2, -1),
        body("", 3, 1),
        body(spaces, 3, 1),
        body(&"🌱".repeat(501), 2, 1),
    ] {
        put(&api, &id, &invalid, StatusCode::BAD_REQUEST).await;
    }
    let draft = reopen(&api, &id).await;
    assert!(draft.help_with == spaces && draft.revision == 1 && draft.step == 2);
    let limit = "🌱".repeat(500);
    put(&api, &id, &body(&limit, 3, 1), StatusCode::NO_CONTENT).await;
    let draft = reopen(&api, &id).await;
    assert!(draft.help_with == limit && draft.step == 3 && draft.revision == 2);
}

#[tokio::test]
async fn draft_progress_rejects_stale_unknown_and_completed_writes() {
    let dir = tempdir().unwrap();
    let pool = init_pool(&format!(
        "sqlite://{}",
        dir.path().join("drafts.db").display()
    ))
    .await
    .unwrap();
    let api = app(pool.clone(), dir.path());
    let id = new_draft(&api).await.id;
    let winner = r#"{"therapy_for":"couple","help_with":"first","step":3,"revision":0}"#;
    let late = r#"{"therapy_for":"self","help_with":"","step":1,"revision":0}"#;
    put(&api, "unknown", winner, StatusCode::NOT_FOUND).await;
    put(&api, &id, winner, StatusCode::NO_CONTENT).await;
    put(&api, &id, late, StatusCode::CONFLICT).await;
    let draft = reopen(&api, &id).await;
    assert!(
        draft.therapy_for == "couple"
            && draft.help_with == "first"
            && draft.step == 3
            && draft.revision == 1
    );
    sqlx::query("UPDATE intakes SET completed = 1 WHERE id = ?")
        .bind(&id)
        .execute(&pool)
        .await
        .unwrap();
    put(&api, &id, &late.replace(":0", ":1"), StatusCode::NOT_FOUND).await;
    let revision: i64 = sqlx::query_scalar("SELECT revision FROM intakes WHERE id = ?")
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(revision, 1);
}

#[tokio::test]
async fn skills_survive_restart_and_can_be_cleared() {
    let dir = tempdir().unwrap();
    let url = format!("sqlite://{}", dir.path().join("drafts.db").display());
    let pool = init_pool(&url).await.unwrap();
    let api = app(pool.clone(), dir.path());
    let id = new_draft(&api).await.id;
    let selected = r#"{"therapy_for":"self","help_with":"ok","skills":["acceptance","communication"],"step":3,"revision":0}"#;
    put(&api, &id, selected, StatusCode::NO_CONTENT).await;
    pool.close().await;

    let api = app(init_pool(&url).await.unwrap(), dir.path());
    let draft = reopen(&api, &id).await;
    use intakes::Skill::{Acceptance, Communication};
    assert!(draft.step == 3 && draft.skills.0 == [Acceptance, Communication]);
    let earlier = r#"{"therapy_for":"couple","help_with":"","step":2,"revision":1}"#;
    put(&api, &id, earlier, StatusCode::NO_CONTENT).await;
    let draft = reopen(&api, &id).await;
    assert!(draft.help_with.is_empty() && draft.skills.0 == [Acceptance, Communication]);
    let clear = r#"{"therapy_for":"couple","help_with":"ok","skills":[],"step":3,"revision":2}"#;
    put(&api, &id, clear, StatusCode::NO_CONTENT).await;
    let draft = reopen(&api, &id).await;
    assert!(draft.step == 3 && draft.skills.is_empty() && draft.revision == 3);
}

#[tokio::test]
async fn submission_validates_then_closes_the_intake_once() {
    let dir = tempdir().unwrap();
    let pool = init_pool("sqlite::memory:").await.unwrap();
    let api = app(pool.clone(), dir.path());
    let id = new_draft(&api).await.id;
    let saved = r#"{"therapy_for":"self","help_with":"ok","skills":["communication"],"step":3,"revision":0}"#;
    put(&api, &id, saved, StatusCode::NO_CONTENT).await;
    let limit = "🌱".repeat(500);
    let five =
        r#""acceptance","anxiety_management","setting_boundaries","self_esteem","finding_balance""#;
    let submit = |text: &str, skills: &str| {
        format!(
            r#"{{"therapy_for":"couple","help_with":"{text}","skills":[{skills}],"step":3,"revision":1,"completed":true}}"#
        )
    };
    let valid = submit(&limit, five);
    for invalid in [
        valid.replace("couple", "invalid"),
        valid.replace(r#""step":3"#, r#""step":2"#),
        submit(" \u{2003}", five),
        submit(&"🌱".repeat(501), five),
        submit("ok", ""),
        submit("ok", &format!(r#"{five},"communication""#)),
        submit("ok", r#""acceptance","acceptance""#),
        submit("ok", r#""unknown""#),
    ] {
        put(&api, &id, &invalid, StatusCode::BAD_REQUEST).await;
    }
    put(
        &api,
        &id,
        &valid.replace(":1,", ":0,"),
        StatusCode::CONFLICT,
    )
    .await;
    let draft = reopen(&api, &id).await;
    assert!(
        draft.revision == 1
            && draft.therapy_for == "self"
            && draft.help_with == "ok"
            && draft.step == 3
            && draft.skills.0 == [intakes::Skill::Communication]
    );

    put(&api, &id, &valid, StatusCode::NO_CONTENT).await;
    let response = intake_request(&api, Some(&id), "", StatusCode::NO_CONTENT).await;
    assert!(response.into_body().into_bytes().await.unwrap().is_empty());
    assert!(intakes::draft_links(&pool).await.unwrap().is_empty());
    put(&api, &id, &valid, StatusCode::NOT_FOUND).await;
    put(&api, &id, &saved.replace(":0", ":2"), StatusCode::NOT_FOUND).await;
    let stored = sqlx::query_as::<_, intakes::Draft>("SELECT * FROM intakes WHERE id = ?")
        .bind(&id)
        .fetch_one(&pool)
        .await
        .unwrap();
    use intakes::Skill::*;
    assert!(stored.therapy_for == "couple" && stored.help_with == limit && stored.revision == 2);
    assert!(
        stored.skills.0
            == [
                Acceptance,
                AnxietyManagement,
                SettingBoundaries,
                SelfEsteem,
                FindingBalance
            ]
    );
}
