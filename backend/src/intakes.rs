use poem::{
    IntoResponse, Response, handler,
    http::StatusCode,
    web::{Data, Json, Path},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

use super::{ADDRESS, ErrorResponse};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    therapy_for: String,
}

#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub(super) struct Draft {
    pub id: String,
    pub therapy_for: String,
    pub step: i64,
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
    if !matches!(choice.therapy_for.as_str(), "self" | "couple") {
        return error(StatusCode::BAD_REQUEST, "Invalid choice");
    }

    let draft = Draft {
        id: Uuid::new_v4().to_string(),
        therapy_for: choice.therapy_for,
        step: 2,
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
        "SELECT id, therapy_for, step FROM intakes WHERE id = ? AND completed = 0",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    {
        Ok(Some(draft)) => Json(draft).into_response(),
        Ok(None) => error(StatusCode::NOT_FOUND, "Draft not found"),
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
