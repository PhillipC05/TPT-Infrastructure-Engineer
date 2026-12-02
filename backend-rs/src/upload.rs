//! Multipart upload helpers and the attachment safety checks shared by CSV import and
//! project attachments. Rules are ported from `backend/main.py` (`upload_project_attachment`).

use std::collections::HashMap;

use actix_web::http::StatusCode;
use actix_web::web;
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use futures_util::StreamExt;

use crate::error::{ApiError, ApiResult};

/// Hard ceiling for any single uploaded file (matches the Python backend).
pub const MAX_UPLOAD_BYTES: usize = 100 * 1024 * 1024;

/// Extensions refused outright: executables, installers, scripts, and anything a browser would
/// render or run if it were served back (markup, SVG, XML).
const BLOCKED_EXTENSIONS: &[&str] = &[
    "exe", "dll", "bat", "cmd", "com", "scr", "msi", "reg", "lnk", "hta", "jar", "js", "jse",
    "vbs", "vbe", "wsf", "ps1", "sh", "py", "pl", "rb", "cgi", "php", "phtml", "asp", "aspx",
    "jsp", "html", "htm", "xhtml", "svg", "xml",
];

/// Extensions for which a generic `application/octet-stream` upload is accepted: CAD, IFC and
/// archive formats, which browsers do not send with a specific type.
const OCTET_STREAM_EXTENSIONS: &[&str] = &["dwg", "dxf", "dwf", "ifc", "stp", "step", "zip"];

/// Content types accepted for attachments. Anything else is refused with 415.
pub const ALLOWED_MIME_TYPES: &[&str] = &[
    "application/pdf",
    "image/jpeg",
    "image/png",
    "image/gif",
    "image/webp",
    "application/dxf",
    "image/vnd.dwg",
    "application/x-dwf",
    "application/ifc",
    "application/x-step",
    "application/zip",
    "application/x-zip-compressed",
    "text/plain",
    "text/csv",
    "application/msword",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.ms-excel",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
];

/// Byte patterns that indicate embedded active content. Matched case-insensitively.
const DANGEROUS_PATTERNS: &[&[u8]] = &[
    b"<script",
    b"javascript:",
    b"eval(",
    b"<?php",
    b"<%",
    b"#!/bin/bash",
    b"#!/usr/bin/env",
];

pub struct UploadedFile {
    pub filename: String,
    pub content_type: Option<String>,
    pub bytes: Vec<u8>,
}

pub struct MultipartForm {
    pub file: Option<UploadedFile>,
    pub fields: HashMap<String, String>,
}

/// Reads a `multipart/form-data` body: the file field named `file_field` (size-capped) plus any
/// plain text fields. The body is collected under the cap before parsing because actix's
/// `Payload` is not `Send`, which `multer` requires.
pub async fn read_form(
    mut payload: web::Payload,
    content_type: &str,
    file_field: &str,
    max_bytes: usize,
) -> ApiResult<MultipartForm> {
    let boundary = multer::parse_boundary(content_type).map_err(|_| {
        ApiError::unprocessable("multipart/form-data body with a boundary is required")
    })?;

    let body_cap = max_bytes + 64 * 1024;
    let mut body = web::BytesMut::new();
    while let Some(chunk) = payload.next().await {
        let chunk = chunk.map_err(|e| ApiError::bad_request(format!("request body error: {e}")))?;
        if body.len() + chunk.len() > body_cap {
            return Err(too_large(max_bytes));
        }
        body.extend_from_slice(&chunk);
    }
    let stream = futures_util::stream::once(async move { Ok::<_, std::io::Error>(body.freeze()) });
    let mut multipart = multer::Multipart::new(stream, boundary);

    let mut form = MultipartForm {
        file: None,
        fields: HashMap::new(),
    };
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::bad_request(format!("malformed multipart body: {e}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == file_field && field.file_name().is_some() {
            let filename = field.file_name().unwrap_or_default().to_string();
            let content_type = field.content_type().map(|m| m.essence_str().to_string());
            let mut bytes = Vec::new();
            while let Some(chunk) = field
                .chunk()
                .await
                .map_err(|e| ApiError::bad_request(format!("malformed multipart body: {e}")))?
            {
                if bytes.len() + chunk.len() > max_bytes {
                    return Err(too_large(max_bytes));
                }
                bytes.extend_from_slice(&chunk);
            }
            form.file = Some(UploadedFile {
                filename,
                content_type,
                bytes,
            });
        } else {
            let text = field
                .text()
                .await
                .map_err(|e| ApiError::bad_request(format!("malformed multipart body: {e}")))?;
            form.fields.insert(name, text);
        }
    }
    Ok(form)
}

/// Convenience wrapper for endpoints that only take a file.
pub async fn read_file_field(
    payload: web::Payload,
    content_type: &str,
    field_name: &str,
    max_bytes: usize,
) -> ApiResult<Option<UploadedFile>> {
    Ok(read_form(payload, content_type, field_name, max_bytes)
        .await?
        .file)
}

fn too_large(max_bytes: usize) -> ApiError {
    ApiError::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        format!(
            "File size exceeds maximum allowed ({} MB)",
            max_bytes / (1024 * 1024)
        ),
    )
}

/// Returns the lowercase extension without the dot (`"DXF"` → `"dxf"`, `"plan"` → `""`).
pub fn extension_of(filename: &str) -> String {
    filename
        .rsplit_once('.')
        .filter(|(stem, _)| !stem.is_empty())
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Refuses executable/script extensions (403, as in the Python backend).
pub fn check_extension(filename: &str) -> ApiResult<()> {
    if BLOCKED_EXTENSIONS.contains(&extension_of(filename).as_str()) {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "File type is blocked for security reasons",
        ));
    }
    Ok(())
}

/// Refuses content types outside the allowlist (415). `application/octet-stream` is accepted only
/// for the CAD and archive extensions that send it. A missing content type is accepted, as before.
pub fn check_mime(content_type: Option<&str>, filename: &str) -> ApiResult<()> {
    match content_type {
        Some("application/octet-stream") => {
            if OCTET_STREAM_EXTENSIONS.contains(&extension_of(filename).as_str()) {
                Ok(())
            } else {
                Err(ApiError::new(
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    "A generic binary type is only accepted for CAD and archive files",
                ))
            }
        }
        Some(ct) if !ALLOWED_MIME_TYPES.contains(&ct) => Err(ApiError::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            format!("File type '{ct}' is not allowed"),
        )),
        _ => Ok(()),
    }
}

/// The leading bytes each declared type must start with. The declared type is the client's word;
/// this checks the content. Types without a known signature (text, CAD) are not checked here.
fn magic_matches(content_type: &str, bytes: &[u8]) -> Option<bool> {
    const ZIP: &[u8] = b"PK\x03\x04";
    const OLE2: &[u8] = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1";
    let starts = |sig: &[u8]| bytes.starts_with(sig);
    Some(match content_type {
        "application/pdf" => starts(b"%PDF-"),
        "image/png" => starts(b"\x89PNG\r\n\x1a\n"),
        "image/jpeg" => starts(b"\xFF\xD8\xFF"),
        "image/gif" => starts(b"GIF87a") || starts(b"GIF89a"),
        "image/webp" => starts(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()),
        "application/zip" | "application/x-zip-compressed" => starts(ZIP),
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => starts(ZIP),
        "application/msword" | "application/vnd.ms-excel" => starts(OLE2),
        _ => return None,
    })
}

/// Refuses a file whose content does not match its declared type (415). Without this, an HTML
/// page declared as a PDF would be stored and served as one.
pub fn check_magic(content_type: Option<&str>, bytes: &[u8]) -> ApiResult<()> {
    match content_type.and_then(|ct| magic_matches(ct, bytes)) {
        Some(false) => Err(ApiError::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "File content does not match its declared type",
        )),
        _ => Ok(()),
    }
}

/// A file name that is safe in a `Content-Disposition` header: no quotes, control characters or
/// path separators.
pub fn safe_download_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.trim().is_empty() {
        "attachment".to_string()
    } else {
        cleaned
    }
}

/// Scans text-like uploads for embedded active content.
///
/// Only `text/*` content is scanned. Binary formats (PDF, Office, ZIP, DWG…) contain arbitrary
/// bytes, so a byte-pattern scan flags them by chance; that was the false-positive bug noted in
/// TODO.md (Phase 21). Matching runs over the whole buffer, so patterns split across read boundaries are
/// still found (the Python version scanned 8 KB chunks independently and could miss them).
pub fn check_content(content_type: Option<&str>, bytes: &[u8]) -> ApiResult<()> {
    let is_text = content_type.is_some_and(|ct| ct.starts_with("text/"));
    if !is_text {
        return Ok(());
    }
    let lowered = bytes.to_ascii_lowercase();
    let hit = DANGEROUS_PATTERNS.iter().any(|pattern| {
        lowered
            .windows(pattern.len())
            .any(|window| window == *pattern)
    });
    if hit {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "File contains dangerous content",
        ));
    }
    Ok(())
}

/// Parses an ISO-8601 timestamp the way the Python backend's `datetime.fromisoformat` did for
/// the inputs we accept: RFC 3339 (including `Z`), or a naive `YYYY-MM-DD[T ]HH:MM[:SS]`
/// interpreted as UTC.
pub fn parse_timestamp(raw: &str) -> Option<DateTime<Utc>> {
    let raw = raw.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(&raw.replace('Z', "+00:00")) {
        return Some(dt.with_timezone(&Utc));
    }
    for fmt in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M",
    ] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(raw, fmt) {
            return Some(naive.and_utc());
        }
    }
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|n| n.and_utc())
}

/// A parsed CSV upload: the file name, the trimmed header names, and the data rows.
pub struct CsvUpload {
    pub filename: String,
    pub headers: Vec<String>,
    pub rows: Vec<csv::StringRecord>,
}

impl CsvUpload {
    /// The trimmed value of a named column in a row, or `None` when the column or cell is empty.
    pub fn field(&self, record: &csv::StringRecord, name: &str) -> Option<String> {
        self.headers
            .iter()
            .position(|h| h == name)
            .and_then(|i| record.get(i))
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    }

    /// Refuses the file unless every named column is present.
    pub fn require_columns(&self, names: &[&str]) -> ApiResult<()> {
        for name in names {
            if !self.headers.iter().any(|h| h == name) {
                return Err(ApiError::unprocessable(format!(
                    "CSV must have columns: {}. Missing: {name}",
                    names.join(", ")
                )));
            }
        }
        Ok(())
    }
}

/// Largest number of data rows accepted in one CSV import.
pub const CSV_MAX_ROWS: usize = 500;

/// Reads a CSV file from a multipart upload: the BOM is removed, the text must be UTF-8, and the
/// file must have a `.csv` name. Rows beyond `CSV_MAX_ROWS` are refused.
pub async fn read_csv_upload(
    req: &actix_web::HttpRequest,
    payload: web::Payload,
) -> ApiResult<CsvUpload> {
    let content_type = req
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let file = read_file_field(payload, &content_type, "file", MAX_UPLOAD_BYTES)
        .await?
        .ok_or_else(|| ApiError::unprocessable("A CSV file is required"))?;
    if !file.filename.to_lowercase().ends_with(".csv") {
        return Err(ApiError::unprocessable("Only CSV files are accepted"));
    }
    let text = std::str::from_utf8(
        file.bytes
            .strip_prefix(&[0xEF, 0xBB, 0xBF])
            .unwrap_or(&file.bytes),
    )
    .map_err(|_| ApiError::unprocessable("File must be UTF-8 encoded"))?;
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers: Vec<String> = reader
        .headers()
        .map_err(|e| ApiError::unprocessable(format!("Invalid CSV: {e}")))?
        .iter()
        .map(|h| h.trim().to_string())
        .collect();
    let mut rows = Vec::new();
    for record in reader.records() {
        if rows.len() >= CSV_MAX_ROWS {
            return Err(ApiError::unprocessable(format!(
                "A file may contain at most {CSV_MAX_ROWS} rows"
            )));
        }
        match record {
            Ok(r) => rows.push(r),
            Err(e) => return Err(ApiError::unprocessable(format!("Invalid CSV row: {e}"))),
        }
    }
    Ok(CsvUpload {
        filename: file.filename,
        headers,
        rows,
    })
}

/// Joins row errors into one message. Nothing has been written when this is returned.
pub fn import_refused(errors: &[String]) -> ApiError {
    let shown: Vec<&str> = errors.iter().take(20).map(String::as_str).collect();
    let more = errors.len().saturating_sub(shown.len());
    let mut message = format!(
        "Nothing was imported. {} row(s) have errors: {}",
        errors.len(),
        shown.join(" | ")
    );
    if more > 0 {
        message.push_str(&format!(" (and {more} more)"));
    }
    ApiError::unprocessable(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_iso_forms() {
        assert!(parse_timestamp("2026-05-01T10:00:00Z").is_some());
        assert!(parse_timestamp("2026-05-01T10:00:00+12:00").is_some());
        assert!(parse_timestamp("2026-05-01 10:00").is_some());
        assert!(parse_timestamp("2026-05-01").is_some());
        assert!(parse_timestamp("yesterday").is_none());
    }

    #[test]
    fn extension_handling() {
        assert_eq!(extension_of("Plan.DXF"), "dxf");
        assert_eq!(extension_of("archive.tar.gz"), "gz");
        assert_eq!(extension_of("README"), "");
        assert_eq!(extension_of(".hidden"), "");
        assert!(check_extension("setup.EXE").is_err());
        assert!(check_extension("drawing.dxf").is_ok());
    }

    #[test]
    fn mime_allowlist() {
        assert!(check_mime(Some("application/pdf"), "spec.pdf").is_ok());
        assert!(check_mime(Some("text/html"), "page.txt").is_err());
        assert!(check_mime(None, "anything.bin").is_ok());
    }

    #[test]
    fn generic_binary_type_only_for_cad_and_archives() {
        assert!(check_mime(Some("application/octet-stream"), "plan.dwg").is_ok());
        assert!(check_mime(Some("application/octet-stream"), "model.ifc").is_ok());
        assert!(check_mime(Some("application/octet-stream"), "notes.txt").is_err());
        assert!(check_mime(Some("application/octet-stream"), "page.bin").is_err());
    }

    #[test]
    fn markup_and_scripts_are_blocked_by_extension() {
        for name in [
            "page.html",
            "logo.SVG",
            "data.xml",
            "run.sh",
            "x.php",
            "a.aspx",
        ] {
            assert!(check_extension(name).is_err(), "{name}");
        }
    }

    #[test]
    fn content_must_match_the_declared_type() {
        assert!(check_magic(Some("application/pdf"), b"%PDF-1.7 rest").is_ok());
        assert!(check_magic(Some("application/pdf"), b"<html>not a pdf</html>").is_err());
        assert!(check_magic(Some("image/png"), b"\x89PNG\r\n\x1a\nrest").is_ok());
        assert!(check_magic(Some("image/jpeg"), b"GIF89a").is_err());
        assert!(check_magic(Some("image/webp"), b"RIFF\x00\x00\x00\x00WEBPVP8 ").is_ok());
        // Types with no known signature are not checked here.
        assert!(check_magic(Some("text/csv"), b"a,b\n").is_ok());
        assert!(check_magic(None, b"anything").is_ok());
    }

    #[test]
    fn download_names_cannot_break_the_header() {
        assert_eq!(safe_download_name("plan \"A\"\r\n.pdf"), "plan _A___.pdf");
        assert_eq!(safe_download_name("   "), "attachment");
    }

    #[test]
    fn content_scan_only_flags_text() {
        assert!(check_content(Some("text/plain"), b"hello <script>alert(1)</script>").is_err());
        assert!(check_content(Some("text/csv"), b"a,b\n1,2\n").is_ok());
        // The same bytes inside a binary container are not treated as a threat.
        assert!(check_content(Some("application/pdf"), b"<script>").is_ok());
        assert!(check_content(None, b"<%").is_ok());
    }

    #[test]
    fn content_scan_is_case_insensitive() {
        assert!(check_content(Some("text/plain"), b"JAVASCRIPT:void(0)").is_err());
    }
}
