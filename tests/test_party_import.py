"""
CSV import for clients and suppliers. A file is all or nothing: if any row is wrong, every error is
listed and nothing is written.
"""
import pytest

from test_hardening import bearer, register


@pytest.fixture
def owner(client):
    assert register(client, "owner-party-import@tpt.local", org="Party Import Ltd").status_code == 201
    return bearer(client, "owner-party-import@tpt.local")


def upload(client, path, headers, text):
    return client.post(
        path,
        files={"file": ("parties.csv", text.encode("utf-8"), "text/csv")},
        headers=headers,
    )


def names(client, path, headers):
    return [p["name"] for p in client.get(path, headers=headers).json()]


CLIENTS = "name,contact_name,email,phone\nNorth Council,Ana Lee,ana@council.example,09 555 0100\nHarbour Trust,,,\n"


def test_a_good_client_file_imports_every_row(client, owner):
    resp = upload(client, "/api/clients/import", owner, CLIENTS)
    assert resp.status_code == 201, resp.text
    assert resp.json() == {"imported": 2}
    assert {"North Council", "Harbour Trust"} <= set(names(client, "/api/clients", owner))


def test_one_bad_client_row_writes_nothing(client, owner):
    before = len(names(client, "/api/clients", owner))
    bad = "name,email\nGood Client,\nBad Email,not-an-email\n"
    resp = upload(client, "/api/clients/import", owner, bad)
    assert resp.status_code == 422
    assert "Row 3" in resp.json()["detail"]
    assert len(names(client, "/api/clients", owner)) == before


def test_a_client_file_without_a_name_column_is_422(client, owner):
    resp = upload(client, "/api/clients/import", owner, "contact_name\nAna\n")
    assert resp.status_code == 422


def test_supplier_import_takes_category_and_payment_terms(client, owner):
    text = "name,category,payment_terms\nHi-Mix Concrete,Concrete,20 days\n"
    resp = upload(client, "/api/suppliers/import", owner, text)
    assert resp.status_code == 201, resp.text
    supplier = next(s for s in client.get("/api/suppliers", headers=owner).json() if s["name"] == "Hi-Mix Concrete")
    assert supplier["category"] == "Concrete"
    assert supplier["payment_terms"] == "20 days"


def test_party_import_needs_a_session(client):
    assert upload(client, "/api/clients/import", {}, CLIENTS).status_code == 401
