"""
The API description at /api/docs/openapi.json. It is public, and it must match the route table: the
committed file is compared with a fresh build from backend-rs/src/main.rs.
"""
import importlib.util
from pathlib import Path

import httpx

REPO = Path(__file__).resolve().parent.parent


def load_generator():
    spec = importlib.util.spec_from_file_location("gen_openapi", REPO / "scripts" / "gen_openapi.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_the_description_is_public_and_lists_core_routes(client: httpx.Client):
    resp = client.get("/api/docs/openapi.json")
    assert resp.status_code == 200
    body = resp.json()
    assert body["openapi"].startswith("3.")
    assert "get" in body["paths"]["/api/projects"]
    assert "post" in body["paths"]["/api/api-keys"]
    assert "/api/projects/{project_id}/carbon-cost" in body["paths"]
    assert "bearerAuth" in body["components"]["securitySchemes"]


def test_health_needs_no_session_and_projects_do(client: httpx.Client):
    body = client.get("/api/docs/openapi.json").json()
    assert "security" not in body["paths"]["/health"]["get"]
    assert "security" in body["paths"]["/api/projects"]["get"]


def test_the_committed_description_matches_the_route_table():
    generator = load_generator()
    committed = (REPO / "backend-rs" / "src" / "openapi.json").read_text(encoding="utf-8")
    assert committed == generator.render(generator.build_spec()), (
        "openapi.json is out of date: run python scripts/gen_openapi.py and commit the result"
    )
