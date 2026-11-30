//! Serves the built web UI from inside the binary, so the server is one file.
//!
//! The assets come from `frontend/dist`, embedded at compile time. Build the frontend first
//! (`npm run build`), or use `scripts/build-exe.ps1`, which does both steps.

use actix_web::{HttpRequest, HttpResponse};
use rust_embed::RustEmbed;
use serde_json::json;

#[derive(RustEmbed)]
#[folder = "../frontend/dist/"]
struct Assets;

/// Paths owned by the API. Unknown ones get a JSON 404, not the UI.
fn is_api_path(path: &str) -> bool {
    path == "api"
        || path.starts_with("api/")
        || path == "auth"
        || path.starts_with("auth/")
        || path == "health"
}

/// Serves an embedded file. Unknown paths fall back to `index.html` so client-side routes work.
pub async fn serve(req: HttpRequest) -> HttpResponse {
    let path = req.path().trim_start_matches('/');
    if is_api_path(path) {
        return HttpResponse::NotFound().json(json!({"detail": "Not Found", "status_code": 404}));
    }

    let name = if path.is_empty() { "index.html" } else { path };
    match Assets::get(name).or_else(|| Assets::get("index.html")) {
        Some(file) => {
            let served_name = if Assets::get(name).is_some() {
                name
            } else {
                "index.html"
            };
            let mime = mime_guess::from_path(served_name).first_or_octet_stream();
            HttpResponse::Ok()
                .content_type(mime.essence_str().to_string())
                .body(file.data.into_owned())
        }
        None => HttpResponse::NotFound()
            .content_type("text/plain; charset=utf-8")
            .body("The web UI was not built into this binary. Run scripts/build-exe.ps1."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_paths_are_not_ui_paths() {
        assert!(is_api_path("api/projects"));
        assert!(is_api_path("auth/login"));
        assert!(is_api_path("health"));
        assert!(!is_api_path("projects/123"));
        assert!(!is_api_path("apiary"));
    }
}
