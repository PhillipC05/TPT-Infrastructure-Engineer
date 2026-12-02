//! The API description, as OpenAPI 3. It is generated from the route table by
//! `scripts/gen_openapi.py` and embedded at build time, so it needs no file at runtime.

use actix_web::HttpResponse;

/// `GET /api/docs/openapi.json`. Public: the description contains no secrets.
pub async fn openapi() -> HttpResponse {
    HttpResponse::Ok()
        .content_type("application/json")
        .insert_header(("Cache-Control", "public, max-age=300"))
        .body(include_str!("../openapi.json"))
}
