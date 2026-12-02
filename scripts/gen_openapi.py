#!/usr/bin/env python3
"""
Writes backend-rs/src/openapi.json from the route table in backend-rs/src/main.rs.

Every route is listed with its method, path parameters, a summary taken from its handler name, and
whether it needs a session. Request and response schemas are NOT described: the document says so.
Run after adding or changing routes, then commit the result. The contract suite compares the
committed file with a fresh build, so a stale file fails the tests.
"""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAIN = ROOT / "backend-rs" / "src" / "main.rs"
OUT = ROOT / "backend-rs" / "src" / "openapi.json"

# Routes that do not need a session.
PUBLIC = {
    ("get", "/health"),
    ("post", "/auth/login"),
    ("post", "/auth/register"),
    ("get", "/api/docs/openapi.json"),
    ("get", "/api/compliance/design-types"),
    ("get", "/api/ai/status"),
}

ROUTE = re.compile(
    r'\.route\(\s*"([^"]+)",\s*web::(get|post|put|patch|delete)\(\)\.to\(\s*([\w:]+)\s*\)',
    re.S,
)
PLACEHOLDER = re.compile(r"\{([^}]+)\}")


def summary_for(handler: str) -> str:
    words = handler.split("::")[-1].replace("_", " ").strip()
    return words[:1].upper() + words[1:]


def tag_for(path: str) -> str:
    parts = [p for p in path.split("/") if p and not p.startswith("{")]
    if parts and parts[0] == "api" and len(parts) > 1:
        return parts[1]
    return parts[0] if parts else "root"


def build_spec() -> dict:
    text = MAIN.read_text(encoding="utf-8")
    paths: dict = {}
    for raw_path, method, handler in ROUTE.findall(text):
        params = [
            {"name": name, "in": "path", "required": True, "schema": {"type": "string"}}
            for name in PLACEHOLDER.findall(raw_path)
        ]
        operation = {
            "summary": summary_for(handler),
            "tags": [tag_for(raw_path)],
            "operationId": f"{method}_{handler.replace('::', '_')}",
            "parameters": params,
            "responses": {"default": {"description": "See the handler for the response shape."}},
        }
        if (method, raw_path) not in PUBLIC:
            operation["security"] = [{"bearerAuth": []}, {"apiKeyAuth": []}]
        paths.setdefault(raw_path, {})[method] = operation

    return {
        "openapi": "3.0.3",
        "info": {
            "title": "TPT Infrastructure Engineer API",
            "version": "0.2.0",
            "description": (
                "Generated from the route table. Each route lists its method, path parameters and "
                "whether it needs a session. Request and response bodies are not described yet, so "
                "read the handler's source for the exact shape. Preliminary designs are not "
                "structural designs."
            ),
        },
        "components": {
            "securitySchemes": {
                "bearerAuth": {"type": "http", "scheme": "bearer", "bearerFormat": "JWT"},
                "apiKeyAuth": {"type": "apiKey", "in": "header", "name": "X-Api-Key"},
            }
        },
        "paths": dict(sorted(paths.items())),
    }


def render(spec: dict) -> str:
    return json.dumps(spec, indent=2) + "\n"


def main() -> None:
    spec = build_spec()
    OUT.write_text(render(spec), encoding="utf-8")
    operations = sum(len(methods) for methods in spec["paths"].values())
    print(f"wrote {OUT} with {operations} operations on {len(spec['paths'])} paths")


if __name__ == "__main__":
    main()
