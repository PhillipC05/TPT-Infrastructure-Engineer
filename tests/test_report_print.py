"""
The server print view for a report: GET /api/reports/{id}/print returns an HTML page, with the report
content escaped and the page sent as text/html with nosniff.
"""
import pytest

from test_hardening import bearer, register


@pytest.fixture
def owner(client):
    assert register(client, "owner-print@tpt.local", org="Print Ltd").status_code == 201
    return bearer(client, "owner-print@tpt.local")


@pytest.fixture
def report(client, owner):
    project = client.post("/api/projects", json={"name": "Print project", "budget": 1000}, headers=owner)
    assert project.status_code == 201
    resp = client.post(
        "/api/reports",
        json={"project_id": project.json()["id"], "title": "Print <b>test</b>", "report_type": "feasibility"},
        headers=owner,
    )
    assert resp.status_code == 201
    return resp.json()


def test_the_print_view_is_html_with_the_report_title(client, owner, report):
    resp = client.get(f"/api/reports/{report['id']}/print", headers=owner)
    assert resp.status_code == 200
    assert resp.headers["content-type"].startswith("text/html")
    assert resp.headers["x-content-type-options"] == "nosniff"
    assert "Print &lt;b&gt;test&lt;/b&gt;" in resp.text
    assert "<b>test</b>" not in resp.text


def test_the_print_view_needs_a_session(client, report):
    assert client.get(f"/api/reports/{report['id']}/print").status_code == 401


def test_another_organisations_report_is_not_found(client, report):
    assert register(client, "outsider-print@tpt.local", org="Outsider Print Ltd").status_code == 201
    outsider = bearer(client, "outsider-print@tpt.local")
    assert client.get(f"/api/reports/{report['id']}/print", headers=outsider).status_code == 404
