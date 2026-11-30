//! First-run setup for the packaged program: configuration file, database, browser.
//!
//! Everything here is optional convenience for double-click use. A developer running
//! `cargo run` with a `.env` already in place is not affected.

use std::io;
use std::path::PathBuf;

use sqlx::{Connection, PgConnection};

/// Name of the configuration file written next to the executable on first run.
const ENV_FILE: &str = ".env";

/// Makes sure configuration is loaded before `Config::from_env` runs.
///
/// Looks for `.env` in the working directory and its parents (the usual developer layout), then
/// next to the executable. If neither exists, writes a default one next to the executable with a
/// freshly generated `SECRET_KEY`, so sessions survive restarts.
pub fn load_env_file() -> io::Result<()> {
    if dotenvy::dotenv().is_ok() {
        return Ok(());
    }
    let exe_env = exe_dir().join(ENV_FILE);
    if exe_env.exists() {
        dotenvy::from_path(&exe_env).map_err(io::Error::other)?;
        return Ok(());
    }
    std::fs::write(&exe_env, default_env_contents())?;
    dotenvy::from_path(&exe_env).map_err(io::Error::other)?;
    println!(
        "First run: created {} with a new SECRET_KEY and a default DATABASE_URL.",
        exe_env.display()
    );
    Ok(())
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn default_env_contents() -> String {
    let secret = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    format!(
        "# Created on first run. Edit DATABASE_URL if your PostgreSQL uses other credentials.\n\
         SECRET_KEY={secret}\n\
         DATABASE_URL=postgresql://postgres:postgres@localhost/tpt_engineer\n\
         BIND_ADDRESS=127.0.0.1:8000\n"
    )
}

/// Creates the database named in `database_url` if the server does not have it yet.
///
/// Connects to the `postgres` maintenance database with the same credentials. Only plain
/// identifiers are created (letters, digits, underscore), so the name cannot inject SQL.
pub async fn ensure_database(database_url: &str) -> Result<(), String> {
    let (maintenance_url, name) = split_database_url(database_url).ok_or_else(|| {
        "DATABASE_URL must look like postgresql://user:password@host:5432/dbname".to_string()
    })?;

    let mut conn = PgConnection::connect(&maintenance_url).await.map_err(|e| {
        format!(
            "Cannot reach PostgreSQL ({e}).\n\
             Install PostgreSQL 16 or later, or correct DATABASE_URL in {}.",
            exe_dir().join(ENV_FILE).display()
        )
    })?;

    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1)")
            .bind(&name)
            .fetch_one(&mut conn)
            .await
            .map_err(|e| format!("could not check for database '{name}': {e}"))?;

    if !exists {
        if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!(
                "database name '{name}' must contain only letters, digits and underscores"
            ));
        }
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE \"{name}\"")))
            .execute(&mut conn)
            .await
            .map_err(|e| format!("could not create database '{name}': {e}"))?;
        println!("Created database '{name}'.");
    }
    let _ = conn.close().await;
    Ok(())
}

/// Returns (same URL pointing at the `postgres` database, original database name).
fn split_database_url(url: &str) -> Option<(String, String)> {
    let (base, rest) = url.rsplit_once('/')?;
    let name = rest.split('?').next()?.to_string();
    if name.is_empty() || !base.contains("://") {
        return None;
    }
    let query = rest.strip_prefix(name.as_str()).unwrap_or("");
    Some((format!("{base}/postgres{query}"), name))
}

/// Opens the UI in the default browser on Windows. Set `TPT_NO_BROWSER=1` to skip.
pub fn open_browser(url: &str) {
    if std::env::var("TPT_NO_BROWSER").is_ok_and(|v| v == "1") {
        return;
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = url;
    }
}

/// On Windows, keeps the console open after an error so the message can be read.
pub fn pause_before_exit() {
    #[cfg(windows)]
    {
        use std::io::{BufRead, Write};

        print!("\nPress Enter to close this window...");
        let _ = io::stdout().flush();
        let mut line = String::new();
        let _ = io::stdin().lock().read_line(&mut line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_database_url() {
        let (maint, name) =
            split_database_url("postgresql://u:p@localhost:5432/tpt_infrastructure").unwrap();
        assert_eq!(maint, "postgresql://u:p@localhost:5432/postgres");
        assert_eq!(name, "tpt_infrastructure");

        let (maint, name) = split_database_url("postgresql://u:p@h/db?sslmode=require").unwrap();
        assert_eq!(maint, "postgresql://u:p@h/postgres?sslmode=require");
        assert_eq!(name, "db");
    }

    #[test]
    fn rejects_malformed_url() {
        assert!(split_database_url("not a url").is_none());
    }
}
