use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::dto::{EstimateRow, ProjectRow, TaskRow};
use crate::error::{ApiError, ApiResult};

pub const PROJECT_COLUMNS: &str = "id, organisation_id, name, description, project_number, status, \
latitude, longitude, country_code, client_name, client_id, start_date, end_date, budget, created_at, \
updated_at, COALESCE(is_archived, FALSE) AS is_archived";

pub const USER_COLUMNS: &str = "id, organisation_id, email, hashed_password, first_name, \
last_name, role::text AS role, created_at, COALESCE(is_active, TRUE) AS is_active";

pub fn parse_uuid(value: &str, entity: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| ApiError::not_found(format!("{entity} not found")))
}

/// An active (not archived) project in the caller's organisation. Archived projects are gone to
/// every route except restoring them, so they cannot be read or changed by id.
pub async fn fetch_project(
    conn: &mut sqlx::PgConnection,
    project_id: Uuid,
    organisation_id: Option<Uuid>,
) -> ApiResult<ProjectRow> {
    let sql = format!(
        "SELECT {PROJECT_COLUMNS} FROM projects WHERE id = $1 AND organisation_id IS NOT DISTINCT FROM $2          AND is_archived = FALSE"
    );
    sqlx::query_as::<_, ProjectRow>(AssertSqlSafe(sql))
        .bind(project_id)
        .bind(organisation_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| ApiError::not_found("Project not found"))
}

/// A project in the caller's organisation, archived or not. Only the restore path needs this.
pub async fn fetch_project_any_state(
    conn: &mut sqlx::PgConnection,
    project_id: Uuid,
    organisation_id: Option<Uuid>,
) -> ApiResult<ProjectRow> {
    let sql = format!(
        "SELECT {PROJECT_COLUMNS} FROM projects WHERE id = $1 AND organisation_id IS NOT DISTINCT FROM $2"
    );
    sqlx::query_as::<_, ProjectRow>(AssertSqlSafe(sql))
        .bind(project_id)
        .bind(organisation_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| ApiError::not_found("Project not found"))
}

/// Mirrors `_assert_project_access` in the Python backend.
pub async fn assert_project(
    conn: &mut sqlx::PgConnection,
    project_id: &str,
    user: &AuthUser,
) -> ApiResult<Uuid> {
    let id = parse_uuid(project_id, "Project")?;
    fetch_project(&mut *conn, id, user.organisation_id).await?;
    Ok(id)
}

pub async fn estimate_rows(
    conn: &mut sqlx::PgConnection,
    project_id: Uuid,
) -> ApiResult<Vec<EstimateRow>> {
    Ok(sqlx::query_as::<_, EstimateRow>(
        "SELECT id, description, quantity, unit, rate, amount, category \
         FROM estimate_items WHERE project_id = $1 ORDER BY created_at",
    )
    .bind(project_id)
    .fetch_all(&mut *conn)
    .await?)
}

pub async fn task_rows(conn: &mut sqlx::PgConnection, project_id: Uuid) -> ApiResult<Vec<TaskRow>> {
    Ok(sqlx::query_as::<_, TaskRow>(
        "SELECT id, name, start_date, end_date, duration, progress, status, dependencies, assignee, assignee_id \
         FROM schedule_tasks WHERE project_id = $1 ORDER BY start_date",
    )
    .bind(project_id)
    .fetch_all(&mut *conn)
    .await?)
}
