use poem::{
    IntoResponse, Response, handler,
    http::StatusCode,
    web::{Data, Json, Path},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqlitePool, types::Json as SqlJson};
use uuid::Uuid;

use super::{ADDRESS, ErrorResponse};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    therapy_for: String,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Skill {
    Acceptance,
    AnxietyManagement,
    SettingBoundaries,
    SelfEsteem,
    Communication,
    FindingBalance,
}

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub(super) struct Draft {
    pub id: String,
    pub therapy_for: String,
    pub help_with: String,
    pub skills: SqlJson<Vec<Skill>>,
    #[serde(skip)]
    completed: bool,
    pub step: i64,
    pub revision: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Update {
    therapy_for: String,
    help_with: String,
    skills: Option<Vec<Skill>>,
    #[serde(default)]
    completed: bool,
    step: i64,
    revision: i64,
}

fn valid_choice(choice: &str) -> bool {
    matches!(choice, "self" | "couple")
}

fn error(status: StatusCode, message: &'static str) -> Response {
    (status, Json(ErrorResponse { error: message })).into_response()
}

#[handler]
pub(super) async fn create(
    Data(pool): Data<&SqlitePool>,
    body: poem::Result<Json<Choice>>,
) -> Response {
    let Ok(Json(choice)) = body else {
        return error(StatusCode::BAD_REQUEST, "Invalid choice");
    };
    if !valid_choice(&choice.therapy_for) {
        return error(StatusCode::BAD_REQUEST, "Invalid choice");
    }

    let draft = Draft {
        id: Uuid::new_v4().to_string(),
        therapy_for: choice.therapy_for,
        help_with: String::new(),
        skills: SqlJson(Vec::new()),
        completed: false,
        step: 2,
        revision: 0,
    };
    match sqlx::query("INSERT INTO intakes (id, therapy_for, step) VALUES (?, ?, ?)")
        .bind(&draft.id)
        .bind(&draft.therapy_for)
        .bind(draft.step)
        .execute(pool)
        .await
    {
        Ok(_) => (StatusCode::CREATED, Json(draft)).into_response(),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error"),
    }
}

#[handler]
pub(super) async fn load(Data(pool): Data<&SqlitePool>, Path(id): Path<String>) -> Response {
    match sqlx::query_as::<_, Draft>(
        "SELECT id, therapy_for, help_with, skills, completed, step, revision
         FROM intakes WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    {
        Ok(Some(draft)) if draft.completed => StatusCode::NO_CONTENT.into_response(),
        Ok(Some(draft)) => Json(draft).into_response(),
        Ok(None) => error(StatusCode::NOT_FOUND, "Draft not found"),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error"),
    }
}

#[handler]
pub(super) async fn save(
    Data(pool): Data<&SqlitePool>,
    Path(id): Path<String>,
    body: poem::Result<Json<Update>>,
) -> Response {
    let Ok(Json(update)) = body else {
        return error(StatusCode::BAD_REQUEST, "Invalid draft");
    };
    let skills = update.skills.as_deref().unwrap_or_default();
    if !valid_choice(&update.therapy_for)
        || !(1..=3).contains(&update.step)
        || (update.completed && (update.step != 3 || skills.is_empty()))
        || skills.len() > 5
        || skills
            .iter()
            .enumerate()
            .any(|(i, skill)| skills[..i].contains(skill))
        || update.revision < 0
        || update.help_with.chars().count() > 500
        || (update.step == 3 && update.help_with.trim().is_empty())
    {
        return error(StatusCode::BAD_REQUEST, "Invalid draft");
    }

    // Older draft clients omit skills. Only an explicit empty list clears them.
    let result = sqlx::query(
        "UPDATE intakes SET therapy_for = ?, help_with = ?, step = ?,
         skills = COALESCE(?, skills), completed = ?, revision = revision + 1
         WHERE id = ? AND completed = 0 AND revision = ?",
    )
    .bind(update.therapy_for)
    .bind(update.help_with)
    .bind(update.step)
    .bind(update.skills.map(SqlJson))
    .bind(update.completed)
    .bind(&id)
    .bind(update.revision)
    .execute(pool)
    .await;

    match result {
        Ok(done) if done.rows_affected() == 1 => StatusCode::NO_CONTENT.into_response(),
        Ok(_) => match sqlx::query_scalar::<_, i64>(
            "SELECT revision FROM intakes WHERE id = ? AND completed = 0",
        )
        .bind(id)
        .fetch_optional(pool)
        .await
        {
            Ok(Some(_)) => error(StatusCode::CONFLICT, "Draft has changed"),
            Ok(None) => error(StatusCode::NOT_FOUND, "Draft not found"),
            Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error"),
        },
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Internal server error"),
    }
}

pub(super) async fn draft_links(pool: &SqlitePool) -> Result<Vec<String>, sqlx::Error> {
    let ids = sqlx::query_scalar::<_, String>("SELECT id FROM intakes WHERE completed = 0")
        .fetch_all(pool)
        .await?;
    Ok(ids
        .into_iter()
        .map(|id| format!("http://{ADDRESS}/intake/{id}"))
        .collect())
}
