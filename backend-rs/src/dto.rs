use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::util::{
    date_string, de_opt_decimal, de_opt_i64_flex, decimal_opt, decimal_to_f64, decimal_truthy,
    iso_opt, iso_or_now, validate_length,
};

// ---------------------------------------------------------------------------
// Query / form helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct PaginationQuery {
    #[serde(default)]
    pub skip: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct NotificationsQuery {
    #[serde(default)]
    pub skip: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub unread_only: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ReadingsQuery {
    #[serde(default)]
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct LoginForm {
    pub username: String,
    pub password: String,
}

impl PaginationQuery {
    pub fn resolve(&self, default: i64, max: Option<i64>) -> ApiResult<(i64, i64)> {
        let skip = self.skip.unwrap_or(0).max(0);
        let limit = self.limit.unwrap_or(default);
        if let Some(max) = max
            && limit > max
        {
            return Err(ApiError::validation(
                "limit",
                format!("ensure this value is less than or equal to {max}"),
            ));
        }
        if limit < 0 {
            return Err(ApiError::validation(
                "limit",
                "ensure this value is greater than or equal to 0",
            ));
        }
        Ok((skip, limit))
    }
}

// ---------------------------------------------------------------------------
// Auth / users
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct UserCreate {
    pub email: String,
    pub password: String,
    pub first_name: String,
    pub last_name: String,
    #[serde(default)]
    pub organisation_id: Option<Uuid>,
    #[serde(default)]
    pub organisation_name: Option<String>,
}

impl UserCreate {
    pub fn validate(&self) -> ApiResult<()> {
        validate_length("email", &self.email, 3, 255)?;
        if !valid_email(&self.email) {
            return Err(ApiError::validation(
                "email",
                "value is not a valid email address",
            ));
        }
        validate_length("password", &self.password, 8, usize::MAX)?;
        validate_length("first_name", &self.first_name, 1, 100)?;
        validate_length("last_name", &self.last_name, 1, 100)?;
        if let Some(ref org) = self.organisation_name {
            validate_length("organisation_name", org, 2, 255)?;
        }
        Ok(())
    }
}

fn valid_email(value: &str) -> bool {
    let mut parts = value.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if local.is_empty() || domain.is_empty() {
        return false;
    }
    if value.chars().any(|c| c.is_whitespace()) {
        return false;
    }
    let mut domain_parts = domain.split('.');
    let (Some(first), Some(second)) = (domain_parts.next(), domain_parts.next()) else {
        return false;
    };
    !first.is_empty() && !second.is_empty()
}

#[derive(Debug, Deserialize)]
pub struct UserUpdate {
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub last_name: Option<String>,
    #[serde(default)]
    pub current_password: Option<String>,
    #[serde(default)]
    pub new_password: Option<String>,
}

impl UserUpdate {
    pub fn validate(&self) -> ApiResult<()> {
        if let Some(ref v) = self.first_name {
            validate_length("first_name", v, 1, 100)?;
        }
        if let Some(ref v) = self.last_name {
            validate_length("last_name", v, 1, 100)?;
        }
        if let Some(ref v) = self.new_password {
            validate_length("new_password", v, 8, usize::MAX)?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct ProjectCreate {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub project_number: Option<String>,
    #[serde(default)]
    pub client_name: Option<String>,
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub start_date: Option<NaiveDate>,
    #[serde(default)]
    pub end_date: Option<NaiveDate>,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub budget: Option<Decimal>,
    #[serde(default)]
    pub latitude: Option<f64>,
    #[serde(default)]
    pub longitude: Option<f64>,
}

impl ProjectCreate {
    pub fn validate(&self) -> ApiResult<()> {
        validate_length("name", &self.name, 2, 255)?;
        if let Some(ref v) = self.country_code {
            validate_length("country_code", v, 0, 2)?;
        }
        Ok(())
    }

    /// Audit snapshot of a new project: every field, `null` when not supplied.
    pub fn audit_json(&self) -> Value {
        json!({
            "name": self.name,
            "description": self.description,
            "project_number": self.project_number,
            "client_name": self.client_name,
            "country_code": self.country_code,
            "start_date": self.start_date,
            "end_date": self.end_date,
            "budget": self.budget.map(crate::util::decimal_to_f64),
            "latitude": self.latitude,
            "longitude": self.longitude,
        })
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct ProjectUpdate {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub project_number: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub client_name: Option<String>,
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub start_date: Option<NaiveDate>,
    #[serde(default)]
    pub end_date: Option<NaiveDate>,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub budget: Option<Decimal>,
    #[serde(default)]
    pub latitude: Option<f64>,
    #[serde(default)]
    pub longitude: Option<f64>,
    #[serde(default)]
    pub is_archived: Option<bool>,
}

impl ProjectUpdate {
    pub fn validate(&self) -> ApiResult<()> {
        if let Some(ref v) = self.name {
            validate_length("name", v, 2, 255)?;
        }
        if let Some(ref v) = self.country_code {
            validate_length("country_code", v, 0, 2)?;
        }
        Ok(())
    }

    pub fn audit_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        if let Some(ref v) = self.name {
            map.insert("name".into(), json!(v));
        }
        if let Some(ref v) = self.description {
            map.insert("description".into(), json!(v));
        }
        if let Some(ref v) = self.project_number {
            map.insert("project_number".into(), json!(v));
        }
        if let Some(ref v) = self.status {
            map.insert("status".into(), json!(v));
        }
        if let Some(ref v) = self.client_name {
            map.insert("client_name".into(), json!(v));
        }
        if let Some(ref v) = self.country_code {
            map.insert("country_code".into(), json!(v));
        }
        if let Some(v) = self.start_date {
            map.insert("start_date".into(), json!(date_string(v)));
        }
        if let Some(v) = self.end_date {
            map.insert("end_date".into(), json!(date_string(v)));
        }
        if let Some(v) = self.budget {
            map.insert("budget".into(), json!(decimal_to_f64(v)));
        }
        if let Some(v) = self.latitude {
            map.insert("latitude".into(), json!(v));
        }
        if let Some(v) = self.longitude {
            map.insert("longitude".into(), json!(v));
        }
        if let Some(v) = self.is_archived {
            map.insert("is_archived".into(), json!(v));
        }
        Value::Object(map)
    }
}

// ---------------------------------------------------------------------------
// Materials
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct MaterialCreate {
    pub name: String,
    pub category: String,
    pub unit: String,
    #[serde(deserialize_with = "crate::util::de_decimal")]
    pub unit_cost: Decimal,
    #[serde(default)]
    pub supplier: Option<String>,
    #[serde(default)]
    pub grade: Option<String>,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub carbon_footprint: Option<Decimal>,
    #[serde(default)]
    pub availability: Option<String>,
}

impl MaterialCreate {
    pub fn validate(&self) -> ApiResult<()> {
        validate_length("name", &self.name, 1, 255)?;
        validate_length("category", &self.category, 1, 100)?;
        validate_length("unit", &self.unit, 1, 20)?;
        if self.unit_cost.is_sign_negative() {
            return Err(ApiError::validation(
                "unit_cost",
                "ensure this value is greater than or equal to 0",
            ));
        }
        if let Some(ref v) = self.supplier {
            validate_length("supplier", v, 0, 255)?;
        }
        if let Some(ref v) = self.grade {
            validate_length("grade", v, 0, 100)?;
        }
        if let Some(v) = self.carbon_footprint
            && v.is_sign_negative()
        {
            return Err(ApiError::validation(
                "carbon_footprint",
                "ensure this value is greater than or equal to 0",
            ));
        }
        if let Some(ref v) = self.availability {
            validate_length("availability", v, 0, 50)?;
        }
        Ok(())
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct MaterialUpdate {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub unit_cost: Option<Decimal>,
    #[serde(default)]
    pub supplier: Option<String>,
    #[serde(default)]
    pub grade: Option<String>,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub carbon_footprint: Option<Decimal>,
    #[serde(default)]
    pub availability: Option<String>,
}

impl MaterialUpdate {
    pub fn validate(&self) -> ApiResult<()> {
        if let Some(ref v) = self.name {
            validate_length("name", v, 1, 255)?;
        }
        if let Some(ref v) = self.category {
            validate_length("category", v, 1, 100)?;
        }
        if let Some(ref v) = self.unit {
            validate_length("unit", v, 1, 20)?;
        }
        if let Some(v) = self.unit_cost
            && v.is_sign_negative()
        {
            return Err(ApiError::validation(
                "unit_cost",
                "ensure this value is greater than or equal to 0",
            ));
        }
        if let Some(ref v) = self.availability {
            validate_length("availability", v, 0, 50)?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Schedule tasks
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct TaskCreate {
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    #[serde(default)]
    pub duration: Option<i32>,
    #[serde(default)]
    pub progress: Option<i32>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub dependencies: Option<Vec<String>>,
    #[serde(default)]
    pub assignee: Option<String>,
}

impl TaskCreate {
    pub fn validate(&self) -> ApiResult<()> {
        validate_length("name", &self.name, 1, 255)?;
        if let Some(v) = self.duration
            && v < 0
        {
            return Err(ApiError::validation(
                "duration",
                "ensure this value is greater than or equal to 0",
            ));
        }
        if let Some(v) = self.progress
            && !(0..=100).contains(&v)
        {
            return Err(ApiError::validation(
                "progress",
                "ensure this value is between 0 and 100",
            ));
        }
        if let Some(ref v) = self.status {
            validate_length("status", v, 0, 50)?;
        }
        if let Some(ref v) = self.assignee {
            validate_length("assignee", v, 0, 255)?;
        }
        Ok(())
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct TaskUpdate {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub start_date: Option<NaiveDate>,
    #[serde(default)]
    pub end_date: Option<NaiveDate>,
    #[serde(default)]
    pub duration: Option<i32>,
    #[serde(default)]
    pub progress: Option<i32>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub dependencies: Option<Vec<String>>,
    #[serde(default)]
    pub assignee: Option<String>,
}

impl TaskUpdate {
    pub fn validate(&self) -> ApiResult<()> {
        if let Some(ref v) = self.name {
            validate_length("name", v, 1, 255)?;
        }
        if let Some(v) = self.duration
            && v < 0
        {
            return Err(ApiError::validation(
                "duration",
                "ensure this value is greater than or equal to 0",
            ));
        }
        if let Some(v) = self.progress
            && !(0..=100).contains(&v)
        {
            return Err(ApiError::validation(
                "progress",
                "ensure this value is between 0 and 100",
            ));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Estimate items
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct EstimateItemCreate {
    pub description: String,
    #[serde(deserialize_with = "crate::util::de_decimal")]
    pub quantity: Decimal,
    pub unit: String,
    #[serde(deserialize_with = "crate::util::de_decimal")]
    pub rate: Decimal,
    #[serde(default)]
    pub category: Option<String>,
}

impl EstimateItemCreate {
    pub fn validate(&self) -> ApiResult<()> {
        validate_length("description", &self.description, 1, 500)?;
        if self.quantity <= Decimal::ZERO {
            return Err(ApiError::validation(
                "quantity",
                "ensure this value is greater than 0",
            ));
        }
        validate_length("unit", &self.unit, 1, 20)?;
        if self.rate.is_sign_negative() {
            return Err(ApiError::validation(
                "rate",
                "ensure this value is greater than or equal to 0",
            ));
        }
        if let Some(ref v) = self.category {
            validate_length("category", v, 0, 100)?;
        }
        Ok(())
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct EstimateItemUpdate {
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub quantity: Option<Decimal>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub rate: Option<Decimal>,
    #[serde(default)]
    pub category: Option<String>,
}

impl EstimateItemUpdate {
    pub fn validate(&self) -> ApiResult<()> {
        if let Some(ref v) = self.description {
            validate_length("description", v, 1, 500)?;
        }
        if let Some(v) = self.quantity
            && v <= Decimal::ZERO
        {
            return Err(ApiError::validation(
                "quantity",
                "ensure this value is greater than 0",
            ));
        }
        if let Some(ref v) = self.unit {
            validate_length("unit", v, 1, 20)?;
        }
        if let Some(v) = self.rate
            && v.is_sign_negative()
        {
            return Err(ApiError::validation(
                "rate",
                "ensure this value is greater than or equal to 0",
            ));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Purchase orders
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct PurchaseOrderCreate {
    pub project_id: Uuid,
    pub po_number: String,
    pub supplier_name: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub total_value: Option<Decimal>,
    #[serde(default)]
    pub line_items: Option<Value>,
}

impl PurchaseOrderCreate {
    pub fn validate(&self) -> ApiResult<()> {
        validate_length("po_number", &self.po_number, 1, 100)?;
        validate_length("supplier_name", &self.supplier_name, 1, 255)?;
        if let Some(ref v) = self.status {
            validate_length("status", v, 0, 50)?;
        }
        if let Some(v) = self.total_value
            && v.is_sign_negative()
        {
            return Err(ApiError::validation(
                "total_value",
                "ensure this value is greater than or equal to 0",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct PurchaseOrderUpdate {
    #[serde(default)]
    pub po_number: Option<String>,
    #[serde(default)]
    pub supplier_name: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub total_value: Option<Decimal>,
    #[serde(default)]
    pub line_items: Option<Value>,
}

impl PurchaseOrderUpdate {
    pub fn validate(&self) -> ApiResult<()> {
        if let Some(ref v) = self.po_number {
            validate_length("po_number", v, 1, 100)?;
        }
        if let Some(ref v) = self.supplier_name {
            validate_length("supplier_name", v, 1, 255)?;
        }
        if let Some(v) = self.total_value
            && v.is_sign_negative()
        {
            return Err(ApiError::validation(
                "total_value",
                "ensure this value is greater than or equal to 0",
            ));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Designs
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct DesignCreate {
    pub name: String,
    #[serde(rename = "type")]
    pub design_type: String,
    pub parameters: Value,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub cost_estimate: Option<Decimal>,
    #[serde(default)]
    pub structural_rating: Option<i32>,
    #[serde(default)]
    pub drawing_data: Option<Value>,
}

impl DesignCreate {
    pub fn validate(&self) -> ApiResult<()> {
        validate_length("name", &self.name, 1, 255)?;
        validate_length("type", &self.design_type, 1, 100)?;
        if let Some(v) = self.cost_estimate
            && v.is_sign_negative()
        {
            return Err(ApiError::validation(
                "cost_estimate",
                "ensure this value is greater than or equal to 0",
            ));
        }
        if let Some(v) = self.structural_rating
            && !(1..=10).contains(&v)
        {
            return Err(ApiError::validation(
                "structural_rating",
                "ensure this value is between 1 and 10",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct DesignUpdate {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, rename = "type")]
    pub design_type: Option<String>,
    #[serde(default)]
    pub parameters: Option<Value>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub cost_estimate: Option<Decimal>,
    #[serde(default)]
    pub structural_rating: Option<i32>,
    #[serde(default)]
    pub drawing_data: Option<Value>,
}

impl DesignUpdate {
    pub fn validate(&self) -> ApiResult<()> {
        if let Some(ref v) = self.name {
            validate_length("name", v, 1, 255)?;
        }
        if let Some(ref v) = self.design_type {
            validate_length("type", v, 1, 100)?;
        }
        if let Some(v) = self.structural_rating
            && !(1..=10).contains(&v)
        {
            return Err(ApiError::validation(
                "structural_rating",
                "ensure this value is between 1 and 10",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub struct DesignAlternativeCreate {
    pub name: String,
    #[serde(default)]
    pub variant: Option<String>,
    pub parameters: Value,
    #[serde(default, deserialize_with = "de_opt_decimal")]
    pub cost_estimate: Option<Decimal>,
    #[serde(default)]
    pub structural_rating: Option<i32>,
}

impl DesignAlternativeCreate {
    pub fn validate(&self) -> ApiResult<()> {
        validate_length("name", &self.name, 1, 255)?;
        if let Some(ref v) = self.variant {
            validate_length("variant", v, 0, 10)?;
        }
        if let Some(v) = self.structural_rating
            && !(1..=10).contains(&v)
        {
            return Err(ApiError::validation(
                "structural_rating",
                "ensure this value is between 1 and 10",
            ));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Comments
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct CommentCreate {
    pub content: String,
    #[serde(default, deserialize_with = "de_opt_i64_flex")]
    pub parent_id: Option<i64>,
}

impl CommentCreate {
    pub fn validate(&self) -> ApiResult<()> {
        validate_length("content", &self.content, 1, 10000)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------

#[derive(Debug, sqlx::FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub organisation_id: Option<Uuid>,
    pub email: String,
    pub hashed_password: String,
    pub first_name: String,
    pub last_name: String,
    pub role: String,
    pub created_at: Option<DateTime<Utc>>,
    /// Mirrors users.is_active; inactive users are filtered in SQL.
    #[allow(dead_code)]
    pub is_active: bool,
}

#[derive(Debug, sqlx::FromRow)]
pub struct ProjectRow {
    pub id: Uuid,
    /// Mirrors projects.organisation_id; org scoping happens in SQL.
    #[allow(dead_code)]
    pub organisation_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub project_number: Option<String>,
    pub status: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub country_code: Option<String>,
    pub client_name: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub budget: Option<Decimal>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
    pub is_archived: bool,
}

#[derive(Debug, sqlx::FromRow)]
pub struct MaterialRow {
    pub id: Uuid,
    pub name: String,
    pub category: String,
    pub unit: String,
    pub unit_cost: Decimal,
    pub supplier: Option<String>,
    pub grade: Option<String>,
    pub carbon_footprint: Option<Decimal>,
    pub availability: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct TaskRow {
    pub id: Uuid,
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub duration: Option<i32>,
    pub progress: Option<i32>,
    pub status: String,
    pub dependencies: Option<Vec<String>>,
    pub assignee: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct EstimateRow {
    pub id: Uuid,
    pub description: String,
    pub quantity: Decimal,
    pub unit: String,
    pub rate: Decimal,
    pub amount: Decimal,
    pub category: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct PurchaseOrderRow {
    pub id: Uuid,
    pub po_number: String,
    pub project_id: Uuid,
    pub supplier_name: String,
    pub status: String,
    pub total_value: Option<Decimal>,
    pub line_items: Option<Value>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct BomRow {
    pub id: Uuid,
    pub title: String,
    pub project_id: Uuid,
    pub line_items: Option<Value>,
    pub total_value: Option<Decimal>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct DesignRow {
    pub id: Uuid,
    pub project_id: Uuid,
    pub name: String,
    #[sqlx(rename = "type")]
    pub design_type: String,
    pub status: String,
    pub parameters: Value,
    pub score: Option<Decimal>,
    pub cost_estimate: Option<Decimal>,
    pub structural_rating: Option<i32>,
    pub compliance_status: Option<String>,
    pub drawing_data: Option<Value>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct DesignAlternativeRow {
    pub id: Uuid,
    pub design_id: Uuid,
    pub name: String,
    pub variant: Option<String>,
    pub parameters: Value,
    pub score: Option<Decimal>,
    pub cost_estimate: Option<Decimal>,
    pub structural_rating: Option<i32>,
    pub compliance_status: Option<String>,
    pub is_selected: bool,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct ReportRow {
    pub id: Uuid,
    pub project_id: Option<Uuid>,
    pub title: String,
    pub report_type: String,
    pub status: String,
    pub format: String,
    pub content: Option<Value>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct SensorRow {
    pub id: Uuid,
    pub label: String,
    pub unit: String,
    pub project_id: Option<Uuid>,
    pub warning_high: Option<Decimal>,
    pub critical_high: Option<Decimal>,
    pub warning_low: Option<Decimal>,
    pub critical_low: Option<Decimal>,
    pub is_active: bool,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct ReadingRow {
    pub id: i64,
    pub value: Decimal,
    pub recorded_at: Option<DateTime<Utc>>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct CommentRow {
    pub id: i64,
    pub project_id: Uuid,
    pub user_id: Option<Uuid>,
    pub parent_id: Option<i64>,
    pub content: String,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
    pub is_edited: bool,
}

#[derive(Debug, sqlx::FromRow)]
pub struct AttachmentRow {
    pub id: Uuid,
    pub filename: String,
    pub original_filename: String,
    pub file_size: i64,
    pub mime_type: Option<String>,
    pub description: Option<String>,
    pub uploaded_by: Option<Uuid>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct NotificationRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub project_id: Option<Uuid>,
    pub notification_type: String,
    pub title: String,
    pub content: Option<String>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub sender_id: Option<Uuid>,
    pub notification_metadata: Option<Value>,
    pub is_read: bool,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, sqlx::FromRow)]
pub struct VersionRow {
    pub id: i64,
    pub project_id: Uuid,
    pub version_number: i32,
    pub snapshot: Value,
    pub created_at: Option<DateTime<Utc>>,
}

// ---------------------------------------------------------------------------
// JSON serialisers (mirroring the FastAPI response shapes)
// ---------------------------------------------------------------------------

pub fn user_json(user: &UserRow) -> Value {
    json!({
        "id": user.id.to_string(),
        "email": user.email,
        "first_name": user.first_name,
        "last_name": user.last_name,
        "role": user.role,
        "organisation_id": user.organisation_id.map(|v| v.to_string()),
        "created_at": iso_or_now(user.created_at),
    })
}

pub fn user_me_json(user: &UserRow) -> Value {
    json!({
        "id": user.id.to_string(),
        "email": user.email,
        "first_name": user.first_name,
        "last_name": user.last_name,
        "role": user.role,
        "organisation_id": user.organisation_id.map(|v| v.to_string()),
    })
}

pub fn project_json(project: &ProjectRow) -> Value {
    json!({
        "id": project.id.to_string(),
        "name": project.name,
        "description": project.description,
        "project_number": project.project_number,
        "status": project.status,
        "client_name": project.client_name,
        "country_code": project.country_code,
        "start_date": project.start_date.map(date_string),
        "end_date": project.end_date.map(date_string),
        "budget": decimal_opt(project.budget),
        "created_at": iso_or_now(project.created_at),
        "updated_at": iso_or_now(project.updated_at),
        "is_archived": project.is_archived,
    })
}

pub fn material_json(material: &MaterialRow) -> Value {
    json!({
        "id": material.id.to_string(),
        "name": material.name,
        "category": material.category,
        "unit": material.unit,
        "unit_cost": decimal_to_f64(material.unit_cost),
        "supplier": material.supplier,
        "grade": material.grade,
        "carbon_footprint": decimal_truthy(material.carbon_footprint),
        "availability": material.availability,
    })
}

pub fn task_json(task: &TaskRow) -> Value {
    json!({
        "id": task.id.to_string(),
        "name": task.name,
        "start_date": date_string(task.start_date),
        "end_date": date_string(task.end_date),
        "duration": task.duration,
        "progress": task.progress,
        "status": task.status,
        "dependencies": task.dependencies.clone().unwrap_or_default(),
        "assignee": task.assignee,
    })
}

pub fn estimate_json(item: &EstimateRow) -> Value {
    json!({
        "id": item.id.to_string(),
        "description": item.description,
        "quantity": decimal_to_f64(item.quantity),
        "unit": item.unit,
        "rate": decimal_to_f64(item.rate),
        "amount": decimal_to_f64(item.amount),
        "category": item.category,
    })
}

pub fn purchase_order_json(po: &PurchaseOrderRow) -> Value {
    json!({
        "id": po.id.to_string(),
        "po_number": po.po_number,
        "project_id": po.project_id.to_string(),
        "supplier_name": po.supplier_name,
        "status": po.status,
        "total_value": decimal_to_f64(po.total_value.unwrap_or_default()),
        "line_items": po.line_items.clone().unwrap_or_else(|| json!([])),
        "created_at": iso_or_now(po.created_at),
    })
}

pub fn bom_json(bom: &BomRow) -> Value {
    json!({
        "id": bom.id.to_string(),
        "title": bom.title,
        "project_id": bom.project_id.to_string(),
        "line_items": bom.line_items.clone().unwrap_or_else(|| json!([])),
        "total_value": decimal_to_f64(bom.total_value.unwrap_or_default()),
        "created_at": iso_or_now(bom.created_at),
    })
}

pub fn design_json(design: &DesignRow) -> Value {
    json!({
        "id": design.id.to_string(),
        "project_id": design.project_id.to_string(),
        "name": design.name,
        "type": design.design_type,
        "status": design.status,
        "parameters": design.parameters,
        "score": decimal_truthy(design.score),
        "cost_estimate": decimal_truthy(design.cost_estimate),
        "structural_rating": design.structural_rating,
        "compliance_status": design.compliance_status,
        "drawing_data": design.drawing_data,
        "created_at": iso_or_now(design.created_at),
        "updated_at": iso_or_now(design.updated_at),
    })
}

pub fn design_alternative_json(alt: &DesignAlternativeRow) -> Value {
    json!({
        "id": alt.id.to_string(),
        "design_id": alt.design_id.to_string(),
        "name": alt.name,
        "variant": alt.variant,
        "parameters": alt.parameters,
        "score": decimal_truthy(alt.score),
        "cost_estimate": decimal_truthy(alt.cost_estimate),
        "structural_rating": alt.structural_rating,
        "compliance_status": alt.compliance_status,
        "is_selected": alt.is_selected,
        "created_at": iso_or_now(alt.created_at),
    })
}

pub fn report_json(report: &ReportRow, include_content: bool) -> Value {
    let mut value = json!({
        "id": report.id.to_string(),
        "title": report.title,
        "report_type": report.report_type,
        "status": report.status,
        "format": report.format,
        "project_id": report.project_id.map(|v| v.to_string()),
        "created_at": iso_or_now(report.created_at),
        "updated_at": iso_or_now(report.updated_at),
    });
    if include_content && let Some(map) = value.as_object_mut() {
        map.insert(
            "content".to_string(),
            report.content.clone().unwrap_or_else(|| json!({})),
        );
    }
    value
}

pub fn sensor_json(sensor: &SensorRow) -> Value {
    json!({
        "id": sensor.id.to_string(),
        "label": sensor.label,
        "unit": sensor.unit,
        "project_id": sensor.project_id.map(|v| v.to_string()),
        "warning_high": decimal_opt(sensor.warning_high),
        "critical_high": decimal_opt(sensor.critical_high),
        "warning_low": decimal_opt(sensor.warning_low),
        "critical_low": decimal_opt(sensor.critical_low),
        "is_active": sensor.is_active,
        "created_at": iso_or_now(sensor.created_at),
    })
}

pub fn reading_json(reading: &ReadingRow) -> Value {
    json!({
        "id": reading.id,
        "value": decimal_to_f64(reading.value),
        "recorded_at": iso_or_now(reading.recorded_at),
    })
}

pub fn comment_json(comment: &CommentRow) -> Value {
    json!({
        "id": comment.id,
        "project_id": comment.project_id.to_string(),
        "user_id": comment.user_id.map(|v| v.to_string()),
        "parent_id": comment.parent_id,
        "content": comment.content,
        "created_at": iso_or_now(comment.created_at),
        "updated_at": iso_or_now(comment.updated_at),
        "is_edited": comment.is_edited,
    })
}

pub fn attachment_json(attachment: &AttachmentRow) -> Value {
    json!({
        "id": attachment.id.to_string(),
        "filename": attachment.filename,
        "original_filename": attachment.original_filename,
        "file_size": attachment.file_size,
        "mime_type": attachment.mime_type,
        "description": attachment.description,
        "uploaded_by": attachment.uploaded_by.map(|v| v.to_string()),
        "created_at": iso_or_now(attachment.created_at),
    })
}

pub fn notification_json(notification: &NotificationRow) -> Value {
    json!({
        "id": notification.id.to_string(),
        "user_id": notification.user_id.to_string(),
        "project_id": notification.project_id.map(|v| v.to_string()),
        "notification_type": notification.notification_type,
        "title": notification.title,
        "content": notification.content,
        "entity_type": notification.entity_type,
        "entity_id": notification.entity_id.map(|v| v.to_string()),
        "sender_id": notification.sender_id.map(|v| v.to_string()),
        "notification_metadata": notification.notification_metadata,
        "is_read": notification.is_read,
        "read_at": iso_opt(notification.read_at),
        "created_at": iso_or_now(notification.created_at),
    })
}

pub fn version_json(version: &VersionRow) -> Value {
    json!({
        "id": version.id.to_string(),
        "project_id": version.project_id.to_string(),
        "version_number": version.version_number,
        "data": version.snapshot,
        "created_at": iso_or_now(version.created_at),
    })
}
