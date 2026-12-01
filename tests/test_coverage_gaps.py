"""
Contract tests for the routes that had none (TODO.md Phase 28): reports, single tasks,
estimates and designs, notifications and mentions, the digital twin CSV import, and the
analysis engines. Shared helpers come from test_hardening.py.
"""
import io

import pytest

from test_hardening import bearer, member_id, register


@pytest.fixture
def owner(client):
    assert register(client, "owner-gaps@tpt.local", org="Coverage Gaps Ltd").status_code == 201
    return bearer(client, "owner-gaps@tpt.local")


@pytest.fixture
def project_id(client, owner):
    resp = client.post("/api/projects", json={"name": "Coverage Project"}, headers=owner)
    assert resp.status_code == 201
    return resp.json()["id"]


def activated_member(client, owner, email):
    """Registers a user in the owner's organisation, activates them, and returns (id, headers)."""
    org_id = client.get("/api/users/me", headers=owner).json()["organisation_id"]
    assert register(client, email, org_id=org_id).status_code == 201
    user_id = member_id(client, owner, email)
    assert client.patch(f"/api/users/{user_id}", json={"is_active": True}, headers=owner).status_code == 200
    return user_id, bearer(client, email)


class TestReports:
    def _create(self, client, owner, project_id, title="Feasibility"):
        resp = client.post(
            "/api/reports",
            json={"project_id": project_id, "title": title, "report_type": "feasibility"},
            headers=owner,
        )
        assert resp.status_code == 201
        return resp.json()

    def test_create_list_and_get(self, client, owner, project_id):
        report = self._create(client, owner, project_id)
        assert report["status"] == "draft"
        listed = client.get("/api/reports", headers=owner).json()
        assert any(r["id"] == report["id"] for r in listed)
        detail = client.get(f"/api/reports/{report['id']}", headers=owner)
        assert detail.status_code == 200
        assert "content" in detail.json()

    def test_reject_records_the_reason(self, client, owner, project_id):
        report = self._create(client, owner, project_id, "To reject")
        client.patch(f"/api/reports/{report['id']}/status", json={"status": "submitted"}, headers=owner)
        resp = client.post(
            f"/api/reports/{report['id']}/reject", json={"reason": "Missing survey data"}, headers=owner
        )
        assert resp.status_code == 200
        assert resp.json()["status"] == "rejected"
        detail = client.get(f"/api/reports/{report['id']}", headers=owner).json()
        assert detail["content"]["rejection_reason"] == "Missing survey data"

    def test_resubmit_after_rejection(self, client, owner, project_id):
        report = self._create(client, owner, project_id, "Resubmit")
        client.patch(f"/api/reports/{report['id']}/status", json={"status": "submitted"}, headers=owner)
        client.post(f"/api/reports/{report['id']}/reject", json={"reason": "Fix"}, headers=owner)
        resp = client.patch(f"/api/reports/{report['id']}/status", json={"status": "submitted"}, headers=owner)
        assert resp.status_code == 200

    def test_viewer_cannot_approve(self, client, owner, project_id):
        _, viewer = activated_member(client, owner, "viewer-gaps@tpt.local")
        report = self._create(client, owner, project_id, "Viewer approval")
        client.patch(f"/api/reports/{report['id']}/status", json={"status": "submitted"}, headers=owner)
        assert client.post(f"/api/reports/{report['id']}/approve", headers=viewer).status_code == 403

    def test_delete_report(self, client, owner, project_id):
        report = self._create(client, owner, project_id, "Delete me")
        assert client.delete(f"/api/reports/{report['id']}", headers=owner).status_code == 204
        assert client.get(f"/api/reports/{report['id']}", headers=owner).status_code == 404

    def test_report_without_title_is_422(self, client, owner, project_id):
        resp = client.post("/api/reports", json={"project_id": project_id, "title": ""}, headers=owner)
        assert resp.status_code == 422


class TestSingleTasksAndEstimates:
    def test_task_get_update_delete(self, client, owner, project_id):
        url = f"/api/projects/{project_id}/tasks"
        task = client.post(
            url,
            json={"name": "Earthworks", "start_date": "2026-07-01", "end_date": "2026-08-15", "duration": 45,
                  "progress": 0, "status": "not_started"},
            headers=owner,
        ).json()
        assert client.get(f"{url}/{task['id']}", headers=owner).status_code == 200
        updated = client.put(f"{url}/{task['id']}", json={"progress": 50, "status": "in_progress"}, headers=owner)
        assert updated.status_code == 200
        assert updated.json()["progress"] == 50
        assert client.delete(f"{url}/{task['id']}", headers=owner).status_code == 204
        assert client.get(f"{url}/{task['id']}", headers=owner).status_code == 404

    def test_estimate_get_update_delete(self, client, owner, project_id):
        url = f"/api/projects/{project_id}/estimates"
        item = client.post(
            url,
            json={"description": "Excavation", "quantity": "100.00", "unit": "m3", "rate": "45.00",
                  "category": "Civil"},
            headers=owner,
        ).json()
        assert client.get(f"{url}/{item['id']}", headers=owner).status_code == 200
        updated = client.put(f"{url}/{item['id']}", json={"rate": "50.00"}, headers=owner)
        assert updated.status_code == 200
        assert float(updated.json()["rate"]) == 50.0
        assert client.delete(f"{url}/{item['id']}", headers=owner).status_code == 204


class TestSingleDesigns:
    def test_design_get_update_delete(self, client, owner, project_id):
        url = f"/api/projects/{project_id}/designs"
        design = client.post(
            url,
            json={"name": "Option B", "type": "structural", "parameters": {"span": 60}, "status": "draft",
                  "cost_estimate": "1000.00", "structural_rating": 6},
            headers=owner,
        ).json()
        assert client.get(f"{url}/{design['id']}", headers=owner).status_code == 200
        updated = client.put(f"{url}/{design['id']}", json={"status": "approved"}, headers=owner)
        assert updated.status_code == 200
        assert updated.json()["status"] == "approved"
        assert client.delete(f"{url}/{design['id']}", headers=owner).status_code == 204
        assert client.get(f"{url}/{design['id']}", headers=owner).status_code == 404


class TestNotifications:
    def test_mention_notifies_once_and_can_be_marked_read(self, client, owner, project_id):
        user_id, member = activated_member(client, owner, "mentioned-gaps@tpt.local")
        mention = "@[Test User](" + user_id + ")"
        assert client.post(
            f"/api/projects/{project_id}/comments",
            json={"content": f"Please check this {mention} and {mention}"},
            headers=owner,
        ).status_code == 201

        listed = client.get("/api/notifications", headers=member)
        assert listed.status_code == 200
        notes = listed.json()
        assert len(notes) == 1, "a user mentioned twice in one comment is notified once"
        note_id = notes[0]["id"]

        assert client.post(f"/api/notifications/{note_id}/read", headers=member).status_code == 200
        unread = client.get("/api/notifications?unread_only=true", headers=member).json()
        assert all(n["id"] != note_id for n in unread)

    def test_mark_all_read(self, client, owner, project_id):
        user_id, member = activated_member(client, owner, "markall-gaps@tpt.local")
        client.post(
            f"/api/projects/{project_id}/comments",
            json={"content": "Hello @[Member](" + user_id + ")"},
            headers=owner,
        )
        assert client.post("/api/notifications/mark-all-read", headers=member).status_code == 200
        unread = client.get("/api/notifications?unread_only=true", headers=member).json()
        assert unread == []


class TestDigitalTwinImport:
    def test_good_rows_are_imported_and_bad_rows_reported(self, client, owner):
        sensor = client.post(
            "/api/digital-twin/sensors", json={"label": "Import sensor", "unit": "kPa"}, headers=owner
        ).json()["id"]
        csv_text = (
            "sensor_id,value,recorded_at\n"
            f"{sensor},12.5,2026-05-01T10:00:00Z\n"
            f"{sensor},not-a-number,2026-05-01T11:00:00Z\n"
        )
        resp = client.post(
            "/api/digital-twin/import",
            files={"file": ("readings.csv", io.BytesIO(csv_text.encode()), "text/csv")},
            headers=owner,
        )
        assert resp.status_code == 200
        body = resp.json()
        assert body["imported"] == 1
        assert len(body["errors"]) == 1


class TestAnalysisEngines:
    def test_status_answers_for_a_signed_in_user(self, client, owner):
        assert client.get("/api/ai/status", headers=owner).status_code == 200

    def test_anomaly_analysis_answers(self, client, owner):
        resp = client.post("/api/anomaly/analyse", json={"rates": {"conc_25mpa": 345.0}}, headers=owner)
        assert resp.status_code == 200

    def test_assistant_answers_a_question(self, client, owner):
        resp = client.post("/api/assistant/ask", json={"question": "What is a retaining wall?"}, headers=owner)
        assert resp.status_code == 200
