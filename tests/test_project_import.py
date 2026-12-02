"""
CSV import for estimate items and schedule tasks, per project. A file is all or nothing: if any row
is wrong, every error is listed and nothing is written.
"""
import pytest

from test_hardening import bearer, register


@pytest.fixture
def owner(client):
    assert register(client, "owner-project-import@tpt.local", org="Project Import Ltd").status_code == 201
    return bearer(client, "owner-project-import@tpt.local")


@pytest.fixture
def project_id(client, owner):
    resp = client.post("/api/projects", json={"name": "Import project", "budget": 100000}, headers=owner)
    assert resp.status_code == 201
    return resp.json()["id"]


def upload(client, path, headers, text):
    return client.post(path, files={"file": ("rows.csv", text.encode("utf-8"), "text/csv")}, headers=headers)


ESTIMATES = "description,quantity,unit,rate,category\nFormwork,50,m2,120,Structural\nGAP20,10,m3,42.5,Earthworks\n"
TASKS = "name,start_date,end_date,duration,progress,status,assignee\nExcavate,2026-03-01,2026-03-05,5,0,not_started,Ana\nPour footings,2026-03-06,2026-03-08,3,0,not_started,\n"


def test_a_good_estimate_file_imports_every_item_with_amounts(client, owner, project_id):
    resp = upload(client, f"/api/projects/{project_id}/estimates/import", owner, ESTIMATES)
    assert resp.status_code == 201, resp.text
    assert resp.json() == {"imported": 2}
    items = client.get(f"/api/projects/{project_id}/estimates", headers=owner).json()
    amounts = sorted(float(i["amount"]) for i in items)
    assert amounts == [425.0, 6000.0]


def test_one_bad_estimate_row_writes_nothing(client, owner, project_id):
    bad = "description,quantity,unit,rate\nGood,1,m2,10\nBroken,1,m2,ten\n"
    resp = upload(client, f"/api/projects/{project_id}/estimates/import", owner, bad)
    assert resp.status_code == 422
    assert "Row 3" in resp.json()["detail"]
    assert client.get(f"/api/projects/{project_id}/estimates", headers=owner).json() == []


def test_a_good_task_file_imports_every_task(client, owner, project_id):
    resp = upload(client, f"/api/projects/{project_id}/tasks/import", owner, TASKS)
    assert resp.status_code == 201, resp.text
    assert resp.json() == {"imported": 2}
    names = {t["name"] for t in client.get(f"/api/projects/{project_id}/tasks", headers=owner).json()}
    assert names == {"Excavate", "Pour footings"}


def test_a_bad_task_date_writes_nothing(client, owner, project_id):
    bad = "name,start_date,end_date\nGood,2026-03-01,2026-03-02\nBad,01/03/2026,2026-03-02\n"
    resp = upload(client, f"/api/projects/{project_id}/tasks/import", owner, bad)
    assert resp.status_code == 422
    assert "YYYY-MM-DD" in resp.json()["detail"]
    assert client.get(f"/api/projects/{project_id}/tasks", headers=owner).json() == []


def test_another_organisations_project_is_not_found(client, owner, project_id):
    assert register(client, "outsider-project-import@tpt.local", org="Outsider Project Ltd").status_code == 201
    outsider = bearer(client, "outsider-project-import@tpt.local")
    resp = upload(client, f"/api/projects/{project_id}/tasks/import", outsider, TASKS)
    assert resp.status_code == 404
