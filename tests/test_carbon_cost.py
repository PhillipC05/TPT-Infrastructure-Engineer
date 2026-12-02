"""
Per-project carbon and cost summary: estimate totals by category, the chosen options' totals, and a
hint where a lower-carbon option is available. Options that fail their compliance check are never
suggested. Choosing an option is a separate step, and only one option per design is chosen.
"""
import pytest

from test_hardening import bearer, register


@pytest.fixture
def owner(client):
    assert register(client, "owner-carbon@tpt.local", org="Carbon Ltd").status_code == 201
    return bearer(client, "owner-carbon@tpt.local")


@pytest.fixture
def project_id(client, owner):
    resp = client.post("/api/projects", json={"name": "Carbon project", "budget": 100000}, headers=owner)
    assert resp.status_code == 201
    pid = resp.json()["id"]
    for item in [
        {"description": "Concrete", "quantity": "10", "unit": "m3", "rate": "300", "category": "Structural"},
        {"description": "Gravel", "quantity": "20", "unit": "m3", "rate": "50", "category": "Earthworks"},
    ]:
        assert client.post(f"/api/projects/{pid}/estimates", json=item, headers=owner).status_code == 201
    return pid


def make_design(client, owner, project_id, options):
    design = client.post(
        f"/api/projects/{project_id}/designs",
        json={"name": "Wall", "type": "retaining_wall", "parameters": {}, "status": "draft"},
        headers=owner,
    ).json()
    alt_ids = {}
    for name, cost, carbon, compliance in options:
        resp = client.post(
            f"/api/projects/{project_id}/designs/{design['id']}/alternatives",
            json={
                "name": name,
                "variant": name.lower(),
                "parameters": {},
                "cost_estimate": cost,
                "carbon_kg": carbon,
                "compliance_status": compliance,
            },
            headers=owner,
        )
        assert resp.status_code == 201, resp.text
        alt_ids[name] = resp.json()["id"]
    return design["id"], alt_ids


def summary(client, owner, project_id):
    resp = client.get(f"/api/projects/{project_id}/carbon-cost", headers=owner)
    assert resp.status_code == 200, resp.text
    return resp.json()


def test_the_estimate_is_totalled_by_category(client, owner, project_id):
    body = summary(client, owner, project_id)
    assert body["estimate"]["total"] == pytest.approx(3000 + 1000)
    categories = {c["category"]: c["amount"] for c in body["estimate"]["by_category"]}
    assert categories == {"Earthworks": 1000, "Structural": 3000}


def test_choosing_an_option_drives_the_selected_totals(client, owner, project_id):
    _, alts = make_design(client, owner, project_id, [("Economy", 1000, 500, "pass"), ("Robust", 2000, 300, "pass")])
    assert summary(client, owner, project_id)["selected"] == {"cost_estimate": 0.0, "carbon_kg": 0.0}
    pid_design = summary(client, owner, project_id)["designs"][0]["id"]
    resp = client.post(
        f"/api/projects/{project_id}/designs/{pid_design}/alternatives/{alts['Economy']}/select",
        headers=owner,
    )
    assert resp.status_code == 200
    body = summary(client, owner, project_id)
    assert body["selected"] == {"cost_estimate": 1000.0, "carbon_kg": 500.0}
    chosen = [a for d in body["designs"] for a in d["alternatives"] if a["is_selected"]]
    assert [a["name"] for a in chosen] == ["Economy"]


def test_a_lower_carbon_option_is_suggested_with_the_trade_off(client, owner, project_id):
    design_id, alts = make_design(client, owner, project_id, [("Economy", 1000, 500, "pass"), ("Robust", 1500, 250, "pass")])
    client.post(f"/api/projects/{project_id}/designs/{design_id}/alternatives/{alts['Economy']}/select", headers=owner)
    hints = summary(client, owner, project_id)["hints"]
    assert hints == ["Wall: Robust saves 50% carbon for 50% more cost than Economy"]


def test_a_failing_option_is_never_suggested(client, owner, project_id):
    design_id, alts = make_design(client, owner, project_id, [("Economy", 1000, 500, "pass"), ("Cheap", 900, 100, "fail")])
    client.post(f"/api/projects/{project_id}/designs/{design_id}/alternatives/{alts['Economy']}/select", headers=owner)
    assert summary(client, owner, project_id)["hints"] == []


def test_another_organisations_project_is_not_found(client, owner, project_id):
    assert register(client, "outsider-carbon@tpt.local", org="Outsider Carbon Ltd").status_code == 201
    outsider = bearer(client, "outsider-carbon@tpt.local")
    assert client.get(f"/api/projects/{project_id}/carbon-cost", headers=outsider).status_code == 404
