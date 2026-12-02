"""
CSV import for materials (POST /api/materials/import). A file is all or nothing: if any row is wrong,
every error is listed and no row is written.
"""
import pytest

from test_hardening import bearer, register


@pytest.fixture
def owner(client):
    assert register(client, "owner-import@tpt.local", org="Import Ltd").status_code == 201
    return bearer(client, "owner-import@tpt.local")


def upload(client, headers, text, name="materials.csv"):
    return client.post(
        "/api/materials/import",
        files={"file": (name, text.encode("utf-8"), "text/csv")},
        headers=headers,
    )


def count(client, headers):
    return len(client.get("/api/materials", headers=headers).json())


GOOD = "name,category,unit,unit_cost,grade\nGAP20 aggregate,Aggregates,m3,42.50,\nSteel rebar 16mm,Steel,kg,3.20,500E\n"


def test_a_good_file_imports_every_row(client, owner):
    before = count(client, owner)
    resp = upload(client, owner, GOOD)
    assert resp.status_code == 201, resp.text
    assert resp.json() == {"imported": 2}
    assert count(client, owner) == before + 2


def test_one_bad_row_writes_nothing_and_names_the_row(client, owner):
    before = count(client, owner)
    bad = "name,category,unit,unit_cost\nGood,Aggregates,m3,10\nBad,Aggregates,m3,ten dollars\n"
    resp = upload(client, owner, bad)
    assert resp.status_code == 422
    assert "Row 3" in resp.json()["detail"]
    assert "Nothing was imported" in resp.json()["detail"]
    assert count(client, owner) == before


def test_missing_required_column_is_422(client, owner):
    resp = upload(client, owner, "name,category,unit\nX,Y,m3\n")
    assert resp.status_code == 422
    assert "unit_cost" in resp.json()["detail"]


def test_a_non_csv_upload_is_refused(client, owner):
    resp = client.post(
        "/api/materials/import",
        files={"file": ("materials.txt", GOOD.encode(), "text/plain")},
        headers=owner,
    )
    assert resp.status_code == 422


def test_the_import_needs_a_session(client):
    assert upload(client, {}, GOOD).status_code == 401


def test_an_imported_row_is_in_the_organisation_only(client, owner):
    assert upload(client, owner, GOOD).status_code == 201
    assert register(client, "other-import@tpt.local", org="Other Import Ltd").status_code == 201
    other = bearer(client, "other-import@tpt.local")
    assert all(m["name"] != "GAP20 aggregate" for m in client.get("/api/materials", headers=other).json())
