"""
Contract tests for the security and correctness fixes in TODO.md Phase 23. Each class names the
finding it covers. They use the shared `client` fixture from conftest.py, which resets the database
before every test.
"""
import io

import pytest

PASSWORD = "SecurePass123!"


def register(client, email, org=None, org_id=None):
    body = {"email": email, "password": PASSWORD, "first_name": "Test", "last_name": "User"}
    if org:
        body["organisation_name"] = org
    if org_id:
        body["organisation_id"] = org_id
    return client.post("/auth/register", json=body)


def login(client, email, password=PASSWORD):
    return client.post("/auth/login", data={"username": email, "password": password})


def bearer(client, email, password=PASSWORD):
    return {"Authorization": f"Bearer {login(client, email, password).json()['access_token']}"}


@pytest.fixture
def owner(client):
    assert register(client, "owner-hardening@tpt.local", org="Hardening Ltd").status_code == 201
    return bearer(client, "owner-hardening@tpt.local")


@pytest.fixture
def project_id(client, owner):
    resp = client.post("/api/projects", json={"name": "Hardening Project"}, headers=owner)
    assert resp.status_code == 201
    return resp.json()["id"]


def member_id(client, owner, email):
    return next(u["id"] for u in client.get("/api/users", headers=owner).json() if u["email"] == email)


class TestAccounts:
    """Registration, login and token findings."""

    def test_registration_needs_an_organisation(self, client):
        assert register(client, "no-org@tpt.local").status_code == 422

    def test_joining_an_organisation_waits_for_activation(self, client, owner):
        org_id = client.get("/api/users/me", headers=owner).json()["organisation_id"]
        assert register(client, "joiner@tpt.local", org_id=org_id).status_code == 201
        assert login(client, "joiner@tpt.local").status_code == 403

        joiner = member_id(client, owner, "joiner@tpt.local")
        assert client.patch(f"/api/users/{joiner}", json={"is_active": True}, headers=owner).status_code == 200
        assert login(client, "joiner@tpt.local").status_code == 200

    def test_email_is_not_case_sensitive(self, client):
        assert register(client, "Mixed.Case@tpt.local", org="Case Ltd").status_code == 201
        assert login(client, "mixed.case@TPT.local").status_code == 200

    def test_deactivated_user_token_is_refused(self, client, owner):
        org_id = client.get("/api/users/me", headers=owner).json()["organisation_id"]
        register(client, "leaver@tpt.local", org_id=org_id)
        leaver = member_id(client, owner, "leaver@tpt.local")
        client.patch(f"/api/users/{leaver}", json={"is_active": True}, headers=owner)
        leaver_headers = bearer(client, "leaver@tpt.local")
        assert client.get("/api/users/me", headers=leaver_headers).status_code == 200

        client.patch(f"/api/users/{leaver}", json={"is_active": False}, headers=owner)
        assert client.get("/api/users/me", headers=leaver_headers).status_code == 403

    def test_password_change_revokes_old_tokens(self, client):
        register(client, "rotate@tpt.local", org="Rotate Ltd")
        old = bearer(client, "rotate@tpt.local")
        resp = client.patch(
            "/api/users/me",
            json={"current_password": PASSWORD, "new_password": "NewPassword456!"},
            headers=old,
        )
        assert resp.status_code == 200
        assert client.get("/api/users/me", headers=old).status_code == 401
        assert login(client, "rotate@tpt.local", "NewPassword456!").status_code == 200

    def test_reference_endpoints_need_a_session(self, client):
        assert client.get("/api/ai/status").status_code == 401
        assert client.get("/api/compliance/design-types").status_code == 401


class TestRoles:
    """A viewer is read-only."""

    def test_viewer_cannot_create_a_project(self, client, owner):
        org_id = client.get("/api/users/me", headers=owner).json()["organisation_id"]
        register(client, "viewer@tpt.local", org_id=org_id)
        viewer = member_id(client, owner, "viewer@tpt.local")
        client.patch(f"/api/users/{viewer}", json={"is_active": True}, headers=owner)

        resp = client.post("/api/projects", json={"name": "Not allowed"}, headers=bearer(client, "viewer@tpt.local"))
        assert resp.status_code == 403


class TestProjects:
    """Empty updates, archived projects and version snapshots."""

    def test_empty_update_is_422(self, client, owner, project_id):
        assert client.put(f"/api/projects/{project_id}", json={}, headers=owner).status_code == 422

    def test_archived_project_is_hidden_until_restored(self, client, owner, project_id):
        assert client.delete(f"/api/projects/{project_id}", headers=owner).status_code == 204
        assert client.get(f"/api/projects/{project_id}", headers=owner).status_code == 404
        assert client.put(f"/api/projects/{project_id}", json={"name": "Changed"}, headers=owner).status_code == 404

        restored = client.put(f"/api/projects/{project_id}", json={"is_archived": False}, headers=owner)
        assert restored.status_code == 200
        assert client.get(f"/api/projects/{project_id}", headers=owner).status_code == 200

    def test_version_is_the_state_after_the_change(self, client, owner, project_id):
        assert client.put(f"/api/projects/{project_id}", json={"name": "Second"}, headers=owner).status_code == 200
        versions = client.get(f"/api/projects/{project_id}/versions", headers=owner).json()
        assert versions[0]["data"]["name"] == "Second"


class TestReports:
    """The approval gate: no skipping straight to approved, and only approvers can approve."""

    def _report(self, client, owner, project_id):
        resp = client.post(
            "/api/reports",
            json={"project_id": project_id, "title": "Feasibility", "report_type": "feasibility"},
            headers=owner,
        )
        assert resp.status_code == 201
        return resp.json()["id"]

    def test_status_cannot_jump_to_approved(self, client, owner, project_id):
        report = self._report(client, owner, project_id)
        resp = client.patch(f"/api/reports/{report}/status", json={"status": "approved"}, headers=owner)
        assert resp.status_code == 422

    def test_approval_needs_submission_first(self, client, owner, project_id):
        report = self._report(client, owner, project_id)
        assert client.post(f"/api/reports/{report}/approve", headers=owner).status_code == 400

    def test_submit_then_approve_records_the_approver(self, client, owner, project_id):
        report = self._report(client, owner, project_id)
        assert client.patch(f"/api/reports/{report}/status", json={"status": "submitted"}, headers=owner).status_code == 200
        approved = client.post(f"/api/reports/{report}/approve", headers=owner)
        assert approved.status_code == 200
        assert approved.json()["status"] == "approved"

        detail = client.get(f"/api/reports/{report}", headers=owner).json()
        assert detail["content"]["decision"]["outcome"] == "approved"
        assert detail["content"]["decision"]["by"] is not None


class TestUploads:
    """Uploads: declared types, content checks, download and delete."""

    def _upload(self, client, headers, project_id, name, data, mime):
        return client.post(
            f"/api/projects/{project_id}/attachments",
            files={"file": (name, io.BytesIO(data), mime)},
            headers=headers,
        )

    def test_python_script_is_blocked_by_extension(self, client, owner, project_id):
        resp = self._upload(client, owner, project_id, "script.py", b"print('hi')", "text/x-python")
        assert resp.status_code == 403

    def test_undeclared_binary_type_is_refused(self, client, owner, project_id):
        resp = self._upload(client, owner, project_id, "notes.txt", b"plain", "application/octet-stream")
        assert resp.status_code == 415

    def test_declared_pdf_with_html_content_is_refused(self, client, owner, project_id):
        resp = self._upload(client, owner, project_id, "spec.pdf", b"<p>not a pdf</p>", "application/pdf")
        assert resp.status_code == 415

    def test_download_is_an_attachment_and_not_sniffed(self, client, owner, project_id):
        content = b"NZ Infrastructure document content"
        attachment = self._upload(client, owner, project_id, "report.txt", content, "text/plain").json()
        resp = client.get(
            f"/api/projects/{project_id}/attachments/{attachment['id']}/download",
            headers=owner,
        )
        assert resp.status_code == 200
        assert resp.content == content
        assert resp.headers["content-disposition"].startswith("attachment")
        assert resp.headers["x-content-type-options"] == "nosniff"

    def test_deleted_attachment_is_hidden(self, client, owner, project_id):
        attachment = self._upload(client, owner, project_id, "old.txt", b"old", "text/plain").json()
        url = f"/api/projects/{project_id}/attachments/{attachment['id']}"
        assert client.delete(url, headers=owner).status_code == 204
        assert client.get(f"{url}/download", headers=owner).status_code == 404
        listed = client.get(f"/api/projects/{project_id}/attachments", headers=owner).json()
        assert all(a["id"] != attachment["id"] for a in listed)


class TestCompliance:
    """Required inputs and generated bridges."""

    def test_unknown_design_type_is_422(self, client, owner):
        resp = client.post("/api/compliance/check", json={"design_type": "bridge", "params": {}}, headers=owner)
        assert resp.status_code == 422

    def test_missing_inputs_are_422(self, client, owner):
        resp = client.post(
            "/api/compliance/check",
            json={"design_type": "box_culvert", "params": {"span": 2.4}},
            headers=owner,
        )
        assert resp.status_code == 422

    def test_bridge_span_generates_three_alternatives(self, client, owner):
        resp = client.post("/api/designs/generate", json={"template": "bridge_span", "parameters": {}}, headers=owner)
        assert resp.status_code == 200
        body = resp.json()
        assert [a["variant"] for a in body["alternatives"]] == ["economy", "balanced", "robust"]
