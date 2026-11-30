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

/// Extensions refused outright (executables, scripts, installers).
const BLOCKED_EXTENSIONS: &[&str] = &["exe", "dll", "bat", "cmd", "ps1", "vbs", "js", "jar", "msi"];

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
    "application/octet-stream",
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

/// Refuses content types outside the allowlist (415). A missing content type is accepted, as before.
pub fn check_mime(content_type: Option<&str>) -> ApiResult<()> {
    match content_type {
        Some(ct) if !ALLOWED_MIME_TYPES.contains(&ct) => Err(ApiError::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            format!("File type '{ct}' is not allowed"),
        )),
        _ => Ok(()),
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
        assert!(check_mime(Some("application/pdf")).is_ok());
        assert!(check_mime(Some("text/html")).is_err());
        assert!(check_mime(None).is_ok());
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
