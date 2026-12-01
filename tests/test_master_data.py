"""
Tests for master data: clients, suppliers, team members, and the links from projects, materials,
purchase orders and tasks to them. Also search (`q`) on list endpoints and the 0002 backfill.
"""
import pathlib

import httpx
import pytest
from sqlalchemy import create_engine, text

from client_factory import LIVE_DB_URL, make_client, sqlalchemy_url


def _register(client: httpx.Client, email: str, org: str, first: str = "Test") -> dict:
    client.post("/auth/register", json={
        "email": email,
        "password": "SecurePass123!",
        "first_name": first,
        "last_name": "User",
        "organisation_name": org,
    })
    resp = client.post("/auth/login", data={"username": email, "password": "SecurePass123!"})
    return {"Authorization": f"Bearer {resp.json()['access_token']}"}


@pytest.fixture
def client():
    c = make_client()
    yield c
    c.close()


@pytest.fixture
def auth(client: httpx.Client) -> dict:
    return _register(client, "owner@tpt.local", "Master Data Ltd", "Olive")


@pytest.fixture
def other_auth(client: httpx.Client) -> dict:
    return _register(client, "other@tpt.local", "Other Org Ltd", "Oscar")


@pytest.fixture
def project_id(client: httpx.Client, auth: dict) -> str:
    resp = client.post("/api/projects", json={"name": "Link Test Project"}, headers=auth)
    assert resp.status_code == 201
    return resp.json()["id"]


# ---------------------------------------------------------------------------
# Clients and suppliers (same behaviour, so one parametrised class)
# ---------------------------------------------------------------------------

@pytest.mark.parametrize("path", ["/api/clients", "/api/suppliers"])
class TestParties:
    def test_crud_and_archive(self, client, auth, path):
        created = client.post(path, json={"name": "Acme Civil", "email": "hello@acme.test"}, headers=auth)
        assert created.status_code == 201
        item = created.json()
        assert item["name"] == "Acme Civil"
        assert item["is_archived"] is False

        got = client.get(f"{path}/{item['id']}", headers=auth)
        assert got.status_code == 200

        updated = client.put(f"{path}/{item['id']}", json={"phone": "09 123 4567"}, headers=auth)
        assert updated.status_code == 200
        assert updated.json()["phone"] == "09 123 4567"

        deleted = client.delete(f"{path}/{item['id']}", headers=auth)
        assert deleted.status_code == 204

        active = client.get(path, headers=auth).json()
        assert all(x["id"] != item["id"] for x in active)
        archived = client.get(path, params={"archived": "true"}, headers=auth).json()
        assert any(x["id"] == item["id"] for x in archived)

    def test_requires_name(self, client, auth, path):
        resp = client.post(path, json={"name": "  "}, headers=auth)
        assert resp.status_code == 422

    def test_rejects_bad_email(self, client, auth, path):
        resp = client.post(path, json={"name": "X Ltd", "email": "not-an-email"}, headers=auth)
        assert resp.status_code == 422

    def test_duplicate_name_is_conflict(self, client, auth, path):
        assert client.post(path, json={"name": "Dupe Ltd"}, headers=auth).status_code == 201
        again = client.post(path, json={"name": "dupe ltd"}, headers=auth)
        assert again.status_code == 409

    def test_search_and_total_count(self, client, auth, path):
        for name in ["Alpha Ltd", "Beta Ltd", "Alpine Works"]:
            client.post(path, json={"name": name}, headers=auth)
        resp = client.get(path, params={"q": "alp"}, headers=auth)
        assert resp.status_code == 200
        assert sorted(x["name"] for x in resp.json()) == ["Alpha Ltd", "Alpine Works"]
        assert resp.headers["X-Total-Count"] == "2"

    def test_search_treats_wildcards_literally(self, client, auth, path):
        client.post(path, json={"name": "Plain Ltd"}, headers=auth)
        resp = client.get(path, params={"q": "%"}, headers=auth)
        assert resp.json() == []

    def test_organisation_isolation(self, client, auth, other_auth, path):
        item = client.post(path, json={"name": "Private Ltd"}, headers=auth).json()
        assert client.get(f"{path}/{item['id']}", headers=other_auth).status_code == 404
        assert client.put(f"{path}/{item['id']}", json={"name": "Hijacked"}, headers=other_auth).status_code == 404
        assert client.delete(f"{path}/{item['id']}", headers=other_auth).status_code == 404
        assert client.get(path, headers=other_auth).json() == []

    def test_requires_auth(self, client, path):
        assert client.get(path).status_code == 401


# ---------------------------------------------------------------------------
# Links from other resources
# ---------------------------------------------------------------------------

class TestLinks:
    def test_project_client_link_fills_name(self, client, auth):
        c = client.post("/api/clients", json={"name": "Waka Kotahi"}, headers=auth).json()
        resp = client.post("/api/projects", json={"name": "SH1 Upgrade", "client_id": c["id"]}, headers=auth)
        assert resp.status_code == 201
        assert resp.json()["client_id"] == c["id"]
        assert resp.json()["client_name"] == "Waka Kotahi"

    def test_project_client_link_rejects_foreign_client(self, client, auth, other_auth):
        c = client.post("/api/clients", json={"name": "Foreign"}, headers=other_auth).json()
        resp = client.post("/api/projects", json={"name": "Proj", "client_id": c["id"]}, headers=auth)
        assert resp.status_code == 404

    def test_project_update_switches_client_and_free_text_unlinks(self, client, auth, project_id):
        c = client.post("/api/clients", json={"name": "First Client"}, headers=auth).json()
        linked = client.put(f"/api/projects/{project_id}", json={"client_id": c["id"]}, headers=auth).json()
        assert linked["client_id"] == c["id"]
        unlinked = client.put(f"/api/projects/{project_id}", json={"client_name": "Someone Else"}, headers=auth).json()
        assert unlinked["client_id"] is None
        assert unlinked["client_name"] == "Someone Else"

    def test_renaming_client_updates_projects(self, client, auth):
        c = client.post("/api/clients", json={"name": "Old Name"}, headers=auth).json()
        p = client.post("/api/projects", json={"name": "Proj One", "client_id": c["id"]}, headers=auth).json()
        client.put(f"/api/clients/{c['id']}", json={"name": "New Name"}, headers=auth)
        assert client.get(f"/api/projects/{p['id']}", headers=auth).json()["client_name"] == "New Name"

    def test_material_supplier_link(self, client, auth):
        s = client.post("/api/suppliers", json={"name": "Hynds"}, headers=auth).json()
        resp = client.post("/api/materials", json={
            "name": "Pipe 300", "category": "Pipes", "unit": "m", "unit_cost": 90, "supplier_id": s["id"],
        }, headers=auth)
        assert resp.status_code == 201
        assert resp.json()["supplier_id"] == s["id"]
        assert resp.json()["supplier"] == "Hynds"

    def test_purchase_order_supplier_link_without_name(self, client, auth, project_id):
        s = client.post("/api/suppliers", json={"name": "Fulton Hogan"}, headers=auth).json()
        resp = client.post("/api/procurement/purchase-orders", json={
            "project_id": project_id, "po_number": "PO-1", "supplier_id": s["id"],
        }, headers=auth)
        assert resp.status_code == 201, resp.text
        assert resp.json()["supplier_name"] == "Fulton Hogan"
        assert resp.json()["supplier_id"] == s["id"]

    def test_purchase_order_needs_supplier_name_or_id(self, client, auth, project_id):
        resp = client.post("/api/procurement/purchase-orders", json={"project_id": project_id, "po_number": "PO-2"}, headers=auth)
        assert resp.status_code == 422

    def test_task_assignee_link(self, client, auth, project_id):
        me = client.get("/api/users/me", headers=auth).json()
        resp = client.post(f"/api/projects/{project_id}/tasks", json={
            "name": "Pour", "start_date": "2026-01-05", "end_date": "2026-01-09", "assignee_id": me["id"],
        }, headers=auth)
        assert resp.status_code == 201, resp.text
        assert resp.json()["assignee_id"] == me["id"]
        assert resp.json()["assignee"] == "Olive User"

    def test_task_assignee_rejects_user_from_other_org(self, client, auth, other_auth, project_id):
        stranger = client.get("/api/users/me", headers=other_auth).json()
        resp = client.post(f"/api/projects/{project_id}/tasks", json={
            "name": "Pour", "start_date": "2026-01-05", "end_date": "2026-01-09", "assignee_id": stranger["id"],
        }, headers=auth)
        assert resp.status_code == 404


# ---------------------------------------------------------------------------
# Search on existing list endpoints
# ---------------------------------------------------------------------------

class TestSearch:
    def test_project_search_by_name_number_and_client(self, client, auth):
        client.post("/api/projects", json={"name": "Bridge Replacement", "project_number": "BR-01"}, headers=auth)
        client.post("/api/projects", json={"name": "Culvert Upgrade", "client_name": "Hamilton Council"}, headers=auth)
        by_name = client.get("/api/projects", params={"q": "bridge"}, headers=auth).json()
        assert [p["name"] for p in by_name] == ["Bridge Replacement"]
        by_number = client.get("/api/projects", params={"q": "BR-01"}, headers=auth).json()
        assert len(by_number) == 1
        by_client = client.get("/api/projects", params={"q": "hamilton"}, headers=auth)
        assert [p["name"] for p in by_client.json()] == ["Culvert Upgrade"]
        assert by_client.headers["X-Total-Count"] == "1"

    def test_material_search(self, client, auth):
        for name, cat in [("Concrete 25 MPa", "Concrete"), ("Rebar 16mm", "Steel")]:
            client.post("/api/materials", json={"name": name, "category": cat, "unit": "m3", "unit_cost": 1}, headers=auth)
        resp = client.get("/api/materials", params={"q": "steel"}, headers=auth).json()
        assert [m["name"] for m in resp] == ["Rebar 16mm"]


# ---------------------------------------------------------------------------
# Team
# ---------------------------------------------------------------------------

class TestTeam:
    def test_list_is_org_scoped_and_searchable(self, client, auth, other_auth):
        users = client.get("/api/users", headers=auth).json()
        assert [u["email"] for u in users] == ["owner@tpt.local"]
        assert users[0]["is_active"] is True
        found = client.get("/api/users", params={"q": "olive"}, headers=auth).json()
        assert len(found) == 1
        assert client.get("/api/users", params={"q": "zzz"}, headers=auth).json() == []

    def test_last_owner_cannot_be_demoted_or_deactivated(self, client, auth):
        me = client.get("/api/users/me", headers=auth).json()
        assert client.patch(f"/api/users/{me['id']}", json={"role": "viewer"}, headers=auth).status_code == 400
        assert client.patch(f"/api/users/{me['id']}", json={"is_active": False}, headers=auth).status_code == 400

    def test_invalid_role_rejected(self, client, auth):
        me = client.get("/api/users/me", headers=auth).json()
        assert client.patch(f"/api/users/{me['id']}", json={"role": "wizard"}, headers=auth).status_code == 422

    def test_me_route_still_works(self, client, auth):
        assert client.get("/api/users/me", headers=auth).status_code == 200


# ---------------------------------------------------------------------------
# Backfill (migration 0002 is idempotent, so run its backfill again over free-text data)
# ---------------------------------------------------------------------------

class TestBackfill:
    def test_free_text_values_become_linked_records(self, client, auth, project_id):
        client.put(f"/api/projects/{project_id}", json={"client_name": "  Auckland Council "}, headers=auth)
        client.post("/api/materials", json={
            "name": "Gabion", "category": "Rock", "unit": "m3", "unit_cost": 5, "supplier": "Rock Co",
        }, headers=auth)
        client.post("/api/materials", json={
            "name": "Mystery", "category": "Rock", "unit": "m3", "unit_cost": 5, "supplier": "Unknown",
        }, headers=auth)

        sql = (pathlib.Path(__file__).parent.parent / "backend-rs" / "migrations" / "0002_master_data.sql").read_text()
        engine = create_engine(sqlalchemy_url(LIVE_DB_URL))
        with engine.begin() as conn:
            conn.exec_driver_sql(sql)
            conn.exec_driver_sql(sql)  # and again: it must be idempotent

        project = client.get(f"/api/projects/{project_id}", headers=auth).json()
        assert project["client_id"] is not None
        clients = client.get("/api/clients", headers=auth).json()
        assert [c["name"] for c in clients] == ["Auckland Council"]

        suppliers = client.get("/api/suppliers", headers=auth).json()
        assert [s["name"] for s in suppliers] == ["Rock Co"]
        materials = {m["name"]: m for m in client.get("/api/materials", headers=auth).json()}
        assert materials["Gabion"]["supplier_id"] == suppliers[0]["id"]
        assert materials["Mystery"]["supplier_id"] is None


# ---------------------------------------------------------------------------
# Project templates
# ---------------------------------------------------------------------------

def _template_by_slug(client: httpx.Client, auth: dict, slug: str) -> dict:
    for tpl in client.get("/api/project-templates", params={"limit": 500}, headers=auth).json():
        if tpl["slug"] == slug:
            return tpl
    raise AssertionError(f"built-in template {slug!r} not found")


class TestProjectTemplates:
    def test_built_in_catalogue_covers_many_sectors(self, client, auth):
        resp = client.get("/api/project-templates", params={"limit": 500}, headers=auth)
        assert resp.status_code == 200
        items = resp.json()
        assert len(items) >= 40
        sectors = {t["sector"] for t in items}
        assert {"Transport", "Three waters", "Ground and structures", "Flood and land",
                "Utilities", "Buildings and general"} <= sectors
        assert all(t["is_system"] for t in items)

    def test_search_and_sector_filter(self, client, auth):
        found = client.get("/api/project-templates", params={"q": "culvert"}, headers=auth).json()
        assert found and all("culvert" in (t["name"] + (t["description"] or "")).lower() for t in found)
        waters = client.get("/api/project-templates", params={"sector": "Three waters", "limit": 500}, headers=auth).json()
        assert waters and all(t["sector"] == "Three waters" for t in waters)

    def test_create_project_from_template_builds_schedule_and_estimate(self, client, auth):
        tpl = _template_by_slug(client, auth, "retaining-wall")
        c = client.post("/api/clients", json={"name": "Wall Client"}, headers=auth).json()
        resp = client.post("/api/projects/from-template", json={
            "template_id": tpl["id"], "name": "Garden Wall", "start_date": "2026-03-02", "client_id": c["id"],
        }, headers=auth)
        assert resp.status_code == 201, resp.text
        project = resp.json()
        assert project["client_name"] == "Wall Client"
        assert project["start_date"] == "2026-03-02"
        assert project["tasks_created"] == tpl["task_count"] > 0
        # the template's items plus one contingency line
        assert project["estimate_items_created"] == tpl["estimate_count"] + 1
        assert project["design_template"] == "retaining_wall"

        tasks = client.get(f"/api/projects/{project['id']}/tasks", headers=auth).json()
        assert len(tasks) == tpl["task_count"]
        by_name = {t["name"]: t for t in tasks}
        first = tasks[0]
        assert first["start_date"] == "2026-03-02"
        # every dependency is another task of this project, and a task starts after what it follows
        ids = {t["id"]: t for t in tasks}
        for t in tasks:
            for dep in t["dependencies"]:
                assert dep in ids
                assert ids[dep]["end_date"] < t["start_date"]
        assert project["end_date"] == max(t["end_date"] for t in tasks)
        assert "Procurement and tender" in by_name

        estimates = client.get(f"/api/projects/{project['id']}/estimates", headers=auth).json()
        assert any(e["category"] == "Contingency" for e in estimates)

    def test_blank_template_creates_empty_project(self, client, auth):
        tpl = _template_by_slug(client, auth, "blank")
        resp = client.post("/api/projects/from-template", json={"template_id": tpl["id"], "name": "Empty One"}, headers=auth)
        assert resp.status_code == 201
        assert resp.json()["tasks_created"] == 0
        assert resp.json()["estimate_items_created"] == 0

    def test_unknown_template_is_404(self, client, auth):
        resp = client.post("/api/projects/from-template", json={
            "template_id": "00000000-0000-0000-0000-000000000000", "name": "Nope Project",
        }, headers=auth)
        assert resp.status_code == 404

    def test_built_in_templates_are_read_only(self, client, auth):
        tpl = _template_by_slug(client, auth, "wharf")
        assert client.put(f"/api/project-templates/{tpl['id']}", json={"name": "Hacked"}, headers=auth).status_code == 403
        assert client.delete(f"/api/project-templates/{tpl['id']}", headers=auth).status_code == 403

    def test_own_template_crud_and_isolation(self, client, auth, other_auth):
        created = client.post("/api/project-templates", json={
            "name": "My Wall", "sector": "Ground and structures",
            "payload": {"tasks": [{"name": "Dig", "days": 2}, {"name": "Pour", "days": 3, "depends_on": [0]}]},
        }, headers=auth)
        assert created.status_code == 201, created.text
        tpl = created.json()
        assert tpl["is_system"] is False and tpl["task_count"] == 2

        assert client.put(f"/api/project-templates/{tpl['id']}", json={"description": "x"}, headers=auth).status_code == 200
        # another organisation can neither see nor use it
        assert client.get(f"/api/project-templates/{tpl['id']}", headers=other_auth).status_code == 404
        assert client.post("/api/projects/from-template", json={
            "template_id": tpl["id"], "name": "Stolen Use",
        }, headers=other_auth).status_code == 404
        assert all(t["id"] != tpl["id"] for t in client.get("/api/project-templates", headers=other_auth).json())

        assert client.delete(f"/api/project-templates/{tpl['id']}", headers=auth).status_code == 204
        assert client.get(f"/api/project-templates/{tpl['id']}", headers=auth).status_code == 404

    def test_template_payload_is_validated(self, client, auth):
        bad_dep = client.post("/api/project-templates", json={
            "name": "Bad", "payload": {"tasks": [{"name": "A", "days": 1, "depends_on": [1]}, {"name": "B", "days": 1}]},
        }, headers=auth)
        assert bad_dep.status_code == 422
        bad_days = client.post("/api/project-templates", json={
            "name": "Bad", "payload": {"tasks": [{"name": "A", "days": 0}]},
        }, headers=auth)
        assert bad_days.status_code == 422

    def test_save_project_as_template_round_trip(self, client, auth):
        tpl = _template_by_slug(client, auth, "stormwater-pipeline")
        project = client.post("/api/projects/from-template", json={
            "template_id": tpl["id"], "name": "Pipe Job", "start_date": "2026-05-04",
        }, headers=auth).json()

        saved = client.post(f"/api/projects/{project['id']}/save-as-template", json={"name": "Pipe Job Copy"}, headers=auth)
        assert saved.status_code == 201, saved.text
        copy = saved.json()
        assert copy["is_system"] is False
        assert copy["task_count"] == project["tasks_created"]

        again = client.post("/api/projects/from-template", json={
            "template_id": copy["id"], "name": "Pipe Job Two", "start_date": "2026-09-07",
        }, headers=auth).json()
        original = client.get(f"/api/projects/{project['id']}/tasks", headers=auth).json()
        repeated = client.get(f"/api/projects/{again['id']}/tasks", headers=auth).json()
        assert [t["name"] for t in original] == [t["name"] for t in repeated]
        assert [(t["end_date"] > t["start_date"]) or t["duration"] == 1 for t in repeated]
        assert repeated[0]["start_date"] == "2026-09-07"
        assert len(repeated[0]["dependencies"]) == 0
