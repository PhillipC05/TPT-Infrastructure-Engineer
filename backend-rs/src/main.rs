mod audit;
mod auth;
mod bootstrap;
mod client_ip;
mod config;
mod db;
mod dto;
mod engines;
mod error;
mod frontend;
mod middleware;
mod report;
mod routes;
mod seed;
mod state;
mod template_catalogue;
mod tx;
mod upload;
mod util;
mod webhooks;
mod ws;

use actix_web::middleware::{Compress, from_fn};
use actix_web::{App, HttpServer, web};
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::routes::{
    activity, attachments, auth as auth_routes, comments, designs, digital_twin,
    engines as engine_routes, materials, parties, procurement, project_templates, projects,
    reports, tasks, team, ws as ws_routes,
};
use crate::state::AppState;

fn register_routes(cfg: &mut web::ServiceConfig) {
    cfg.route("/health", web::get().to(auth_routes::health))
        .route("/auth/login", web::post().to(auth_routes::login))
        .route("/auth/register", web::post().to(auth_routes::register))
        .route("/api/users/me", web::get().to(auth_routes::read_me))
        .route("/api/users/me", web::patch().to(auth_routes::update_me))
        .route("/api/ai/assist", web::post().to(auth_routes::ai_assist))
        // team: the literal `/me` routes above must stay before `/{user_id}`
        .route("/api/users", web::get().to(team::list_team))
        .route("/api/users/{user_id}", web::patch().to(team::update_member))
        // clients and suppliers
        .route("/api/clients", web::get().to(parties::list_clients))
        .route("/api/clients", web::post().to(parties::create_client))
        .route(
            "/api/clients/import",
            web::post().to(parties::import_clients),
        )
        .route(
            "/api/clients/{client_id}",
            web::get().to(parties::get_client),
        )
        .route(
            "/api/clients/{client_id}",
            web::put().to(parties::update_client),
        )
        .route(
            "/api/clients/{client_id}",
            web::delete().to(parties::delete_client),
        )
        .route("/api/suppliers", web::get().to(parties::list_suppliers))
        .route("/api/suppliers", web::post().to(parties::create_supplier))
        .route(
            "/api/suppliers/import",
            web::post().to(parties::import_suppliers),
        )
        .route(
            "/api/suppliers/{supplier_id}",
            web::get().to(parties::get_supplier),
        )
        .route(
            "/api/suppliers/{supplier_id}",
            web::put().to(parties::update_supplier),
        )
        .route(
            "/api/suppliers/{supplier_id}",
            web::delete().to(parties::delete_supplier),
        )
        // projects
        .route("/api/projects", web::get().to(projects::list_projects))
        .route("/api/projects", web::post().to(projects::create_project))
        // from-template and templates: literal paths before `/api/projects/{project_id}`
        .route(
            "/api/projects/from-template",
            web::post().to(project_templates::create_from_template),
        )
        .route(
            "/api/project-templates",
            web::get().to(project_templates::list_templates),
        )
        .route(
            "/api/project-templates",
            web::post().to(project_templates::create_template),
        )
        .route(
            "/api/project-templates/{template_id}",
            web::get().to(project_templates::get_template),
        )
        .route(
            "/api/project-templates/{template_id}",
            web::put().to(project_templates::update_template),
        )
        .route(
            "/api/project-templates/{template_id}",
            web::delete().to(project_templates::delete_template),
        )
        .route(
            "/api/projects/{project_id}/save-as-template",
            web::post().to(project_templates::save_as_template),
        )
        .route(
            "/api/projects/{project_id}",
            web::get().to(projects::get_project),
        )
        .route(
            "/api/projects/{project_id}",
            web::put().to(projects::update_project),
        )
        .route(
            "/api/projects/{project_id}",
            web::delete().to(projects::delete_project),
        )
        .route(
            "/api/projects/{project_id}/versions",
            web::get().to(projects::list_versions),
        )
        .route(
            "/api/projects/{project_id}/versions/{version_number}/restore",
            web::post().to(projects::restore_version),
        )
        .route("/api/stats", web::get().to(projects::stats))
        // materials: literal `/prices/live` must be registered before `/{material_id}`
        // API description (OpenAPI 3), public
        .route(
            "/api/docs/openapi.json",
            web::get().to(routes::docs::openapi),
        )
        // API keys: the caller's own keys
        .route("/api/api-keys", web::get().to(routes::api_keys::list_keys))
        .route(
            "/api/api-keys",
            web::post().to(routes::api_keys::create_key),
        )
        .route(
            "/api/api-keys/{key_id}",
            web::delete().to(routes::api_keys::revoke_key),
        )
        // webhooks: outbound, signed, per organisation
        .route(
            "/api/webhooks",
            web::get().to(routes::webhooks::list_webhooks),
        )
        .route(
            "/api/webhooks",
            web::post().to(routes::webhooks::create_webhook),
        )
        .route(
            "/api/webhooks/{webhook_id}",
            web::delete().to(routes::webhooks::revoke_webhook),
        )
        .route("/api/materials", web::get().to(materials::list_materials))
        .route("/api/materials", web::post().to(materials::create_material))
        .route(
            "/api/materials/import",
            web::post().to(materials::import_materials),
        )
        .route(
            "/api/materials/prices/live",
            web::get().to(materials::live_prices),
        )
        .route(
            "/api/materials/{material_id}",
            web::get().to(materials::get_material),
        )
        .route(
            "/api/materials/{material_id}",
            web::put().to(materials::update_material),
        )
        .route(
            "/api/materials/{material_id}",
            web::delete().to(materials::delete_material),
        )
        // carbon and cost summary for a project
        .route(
            "/api/projects/{project_id}/designs/{design_id}/alternatives/{alt_id}/select",
            web::post().to(designs::select_alternative),
        )
        .route(
            "/api/projects/{project_id}/carbon-cost",
            web::get().to(designs::carbon_cost),
        )
        // tasks
        .route(
            "/api/projects/{project_id}/tasks",
            web::get().to(tasks::list_tasks),
        )
        .route(
            "/api/projects/{project_id}/tasks/import",
            web::post().to(tasks::import_tasks),
        )
        .route(
            "/api/projects/{project_id}/estimates/import",
            web::post().to(tasks::import_estimates),
        )
        .route(
            "/api/projects/{project_id}/tasks",
            web::post().to(tasks::create_task),
        )
        .route(
            "/api/projects/{project_id}/tasks/{task_id}",
            web::get().to(tasks::get_task),
        )
        .route(
            "/api/projects/{project_id}/tasks/{task_id}",
            web::put().to(tasks::update_task),
        )
        .route(
            "/api/projects/{project_id}/tasks/{task_id}",
            web::delete().to(tasks::delete_task),
        )
        // estimates
        .route(
            "/api/projects/{project_id}/estimates",
            web::get().to(tasks::list_estimates),
        )
        .route(
            "/api/projects/{project_id}/estimates",
            web::post().to(tasks::create_estimate),
        )
        .route(
            "/api/projects/{project_id}/estimates/{item_id}",
            web::get().to(tasks::get_estimate),
        )
        .route(
            "/api/projects/{project_id}/estimates/{item_id}",
            web::put().to(tasks::update_estimate),
        )
        .route(
            "/api/projects/{project_id}/estimates/{item_id}",
            web::delete().to(tasks::delete_estimate),
        )
        // procurement
        .route(
            "/api/procurement/purchase-orders",
            web::get().to(procurement::list_purchase_orders),
        )
        .route(
            "/api/procurement/purchase-orders",
            web::post().to(procurement::create_purchase_order),
        )
        .route(
            "/api/procurement/purchase-orders/{po_id}",
            web::get().to(procurement::get_purchase_order),
        )
        .route(
            "/api/procurement/purchase-orders/{po_id}",
            web::put().to(procurement::update_purchase_order),
        )
        .route(
            "/api/procurement/purchase-orders/{po_id}",
            web::delete().to(procurement::delete_purchase_order),
        )
        .route(
            "/api/procurement/boms",
            web::get().to(procurement::list_boms),
        )
        .route(
            "/api/procurement/boms",
            web::post().to(procurement::create_bom),
        )
        .route(
            "/api/procurement/boms/{bom_id}/create-po",
            web::post().to(procurement::create_po_from_bom),
        )
        // designs
        .route(
            "/api/projects/{project_id}/designs",
            web::get().to(designs::list_designs),
        )
        .route(
            "/api/projects/{project_id}/designs",
            web::post().to(designs::create_design),
        )
        .route(
            "/api/projects/{project_id}/designs/{design_id}",
            web::get().to(designs::get_design),
        )
        .route(
            "/api/projects/{project_id}/designs/{design_id}",
            web::put().to(designs::update_design),
        )
        .route(
            "/api/projects/{project_id}/designs/{design_id}",
            web::delete().to(designs::delete_design),
        )
        .route(
            "/api/projects/{project_id}/designs/{design_id}/alternatives",
            web::get().to(designs::list_alternatives),
        )
        .route(
            "/api/projects/{project_id}/designs/{design_id}/alternatives",
            web::post().to(designs::create_alternative),
        )
        .route(
            "/api/projects/{project_id}/designs/{design_id}/alternatives/{alt_id}",
            web::delete().to(designs::delete_alternative),
        )
        // reports
        .route(
            "/api/reports/templates",
            web::get().to(reports::list_templates),
        )
        .route("/api/reports", web::get().to(reports::list_reports))
        .route("/api/reports", web::post().to(reports::create_report))
        .route(
            "/api/reports/{report_id}",
            web::get().to(reports::get_report),
        )
        .route(
            "/api/reports/{report_id}/print",
            web::get().to(reports::print_report),
        )
        .route(
            "/api/reports/{report_id}",
            web::delete().to(reports::delete_report),
        )
        .route(
            "/api/reports/{report_id}/approve",
            web::post().to(reports::approve_report),
        )
        .route(
            "/api/reports/{report_id}/reject",
            web::post().to(reports::reject_report),
        )
        .route(
            "/api/reports/{report_id}/status",
            web::patch().to(reports::update_report_status),
        )
        // engines
        .route("/api/ai/status", web::get().to(engine_routes::ai_status))
        .route(
            "/api/designs/templates",
            web::get().to(engine_routes::generation_templates),
        )
        .route(
            "/api/designs/generate",
            web::post().to(engine_routes::generate_design),
        )
        .route(
            "/api/compliance/check",
            web::post().to(engine_routes::compliance_check),
        )
        .route(
            "/api/compliance/design-types",
            web::get().to(engine_routes::design_types),
        )
        .route(
            "/api/anomaly/analyse",
            web::post().to(engine_routes::anomaly_analyse),
        )
        .route(
            "/api/assistant/ask",
            web::post().to(engine_routes::assistant_ask),
        )
        .route(
            "/api/carbon/calculate",
            web::post().to(engine_routes::carbon_calculate),
        )
        // realtime
        .route(
            "/api/ws/projects/{project_id}",
            web::get().to(ws_routes::project_socket),
        )
        // digital twin
        .route(
            "/api/digital-twin/sensors",
            web::get().to(digital_twin::list_sensors),
        )
        .route(
            "/api/digital-twin/sensors",
            web::post().to(digital_twin::create_sensor),
        )
        .route(
            "/api/digital-twin/sensors/{sensor_id}",
            web::delete().to(digital_twin::delete_sensor),
        )
        .route(
            "/api/digital-twin/sensors/{sensor_id}",
            web::put().to(digital_twin::update_sensor),
        )
        .route(
            "/api/digital-twin/sensors/{sensor_id}/readings",
            web::get().to(digital_twin::list_readings),
        )
        .route(
            "/api/digital-twin/sensors/{sensor_id}/readings",
            web::post().to(digital_twin::add_reading),
        )
        .route(
            "/api/digital-twin/import",
            web::post().to(digital_twin::import_csv),
        )
        // activity
        .route("/api/activity", web::get().to(activity::activity_feed))
        // comments & notifications
        .route(
            "/api/projects/{project_id}/comments",
            web::get().to(comments::list_comments),
        )
        .route(
            "/api/projects/{project_id}/comments",
            web::post().to(comments::create_comment),
        )
        .route(
            "/api/projects/{project_id}/comments/{comment_id}",
            web::put().to(comments::update_comment),
        )
        .route(
            "/api/projects/{project_id}/comments/{comment_id}",
            web::delete().to(comments::delete_comment),
        )
        .route(
            "/api/notifications",
            web::get().to(comments::list_notifications),
        )
        .route(
            "/api/notifications/mark-all-read",
            web::post().to(comments::mark_all_notifications_read),
        )
        .route(
            "/api/notifications/{notification_id}/read",
            web::post().to(comments::mark_notification_read),
        )
        // attachments
        .route(
            "/api/projects/{project_id}/attachments",
            web::get().to(attachments::list_attachments),
        )
        .route(
            "/api/projects/{project_id}/attachments",
            web::post().to(attachments::upload_attachment),
        )
        .route(
            "/api/projects/{project_id}/attachments/{attachment_id}/download",
            web::get().to(attachments::download_attachment),
        )
        .route(
            "/api/projects/{project_id}/attachments/{attachment_id}",
            web::delete().to(attachments::delete_attachment),
        );
}

/// FastAPI answers request-validation failures with 422 and a `detail` field. Actix defaults to
/// 400 for malformed bodies, so every extractor error is mapped to the 422 shape here.
fn validation_error(message: String) -> actix_web::Error {
    actix_web::error::InternalError::from_response(
        message.clone(),
        actix_web::HttpResponse::UnprocessableEntity().json(serde_json::json!({
            "detail": message,
            "status_code": 422,
        })),
    )
    .into()
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    match run().await {
        Ok(()) => Ok(()),
        Err(err) => {
            // Print once in plain words, then exit: returning Err would also print a raw Debug line.
            eprintln!("\nError: {err}");
            bootstrap::pause_before_exit();
            std::process::exit(1);
        }
    }
}

async fn run() -> std::io::Result<()> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    bootstrap::load_env_file()?;
    let config = Config::from_env();
    webhooks::init_seal_key(&config.secret_key);
    let bind = std::env::var("BIND_ADDRESS").unwrap_or_else(|_| "127.0.0.1:8000".to_string());
    bootstrap::ensure_database(&config.database_url)
        .await
        .map_err(std::io::Error::other)?;

    let pool = db::init_pool(&config.database_url)
        .await
        .map_err(|e| std::io::Error::other(format!("database connection failed: {e}")))?;
    db::run_migrations(&pool)
        .await
        .map_err(|e| std::io::Error::other(format!("migrations failed: {e}")))?;

    template_catalogue::ensure_system_templates(&pool)
        .await
        .map_err(|e| std::io::Error::other(format!("loading built-in templates failed: {e}")))?;

    // `tpt-backend seed-demo` loads demo data once and exits (see src/seed.rs).
    if std::env::args().nth(1).as_deref() == Some("seed-demo") {
        return match seed::seed_demo(&pool).await {
            Ok(Some(summary)) => {
                println!(
                    "Demo seed complete: login demo@tpt.local / {} ({} projects, {} materials)",
                    seed::DEMO_PASSWORD,
                    summary.projects,
                    summary.materials
                );
                Ok(())
            }
            Ok(None) => {
                println!("Demo data already exists; nothing to do.");
                Ok(())
            }
            Err(e) => Err(std::io::Error::other(format!("seed failed: {e:?}"))),
        };
    }

    let state = web::Data::new(AppState::new(pool, config.clone()));
    let origins = config.cors_origins.clone();

    tracing::info!(%bind, "starting tpt-backend");

    // Open the UI once the listener is up (a short delay gives the bind time to complete).
    let browser_url = format!("http://{}", bind.replace("0.0.0.0", "127.0.0.1"));
    actix_web::rt::spawn(async move {
        actix_web::rt::time::sleep(std::time::Duration::from_millis(800)).await;
        bootstrap::open_browser(&browser_url);
    });
    tracing::info!(%bind, "serving API and web UI");

    HttpServer::new(move || {
        let mut cors = actix_cors::Cors::default()
            .allow_any_method()
            .allow_any_header()
            .max_age(3600);
        for origin in &origins {
            cors = cors.allowed_origin(origin);
        }
        // Outermost last: CORS (preflight), then trusted host, gzip, headers, logging.
        App::new()
            .app_data(
                web::JsonConfig::default()
                    .error_handler(|err, _req| validation_error(err.to_string())),
            )
            .app_data(
                web::QueryConfig::default()
                    .error_handler(|err, _req| validation_error(err.to_string())),
            )
            .wrap(from_fn(middleware::transaction))
            .wrap(from_fn(middleware::request_logging))
            .wrap(from_fn(middleware::security_headers))
            .wrap(Compress::default())
            .wrap(from_fn(middleware::trusted_host))
            .wrap(cors)
            .app_data(state.clone())
            .configure(register_routes)
            // Anything the API does not own is the web UI (single-page app fallback).
            .default_service(web::get().to(frontend::serve))
    })
    .bind(&bind)?
    .run()
    .await
}
