"""
API keys: created once and shown in full once, stored only as a hash, read-only, and revocable.
"""
import pytest

from test_hardening import bearer, register


@pytest.fixture
def owner(client):
    assert register(client, "owner-keys@tpt.local", org="Keys Ltd").status_code == 201
    return bearer(client, "owner-keys@tpt.local")


def create_key(client, headers, name="CI script"):
    resp = client.post("/api/api-keys", json={"name": name}, headers=headers)
    assert resp.status_code == 201, resp.text
    return resp.json()


def test_a_key_is_shown_once_and_the_list_never_shows_it(client, owner):
    created = create_key(client, owner)
    assert created["key"].startswith("tpt_")
    assert created["key_prefix"] == created["key"][:12]
    listed = client.get("/api/api-keys", headers=owner).json()
    assert any(k["id"] == created["id"] for k in listed)
    assert all("key" not in k for k in listed)


def test_a_key_reads_data(client, owner):
    key = create_key(client, owner)["key"]
    assert client.get("/api/projects", headers={"X-Api-Key": key}).status_code == 200


def test_a_key_cannot_write(client, owner):
    key = create_key(client, owner)["key"]
    resp = client.post("/api/projects", json={"name": "From a script", "budget": 1}, headers={"X-Api-Key": key})
    assert resp.status_code == 403
    assert "read-only" in resp.json()["detail"]


def test_a_wrong_key_is_refused(client):
    assert client.get("/api/projects", headers={"X-Api-Key": "tpt_not-a-real-key"}).status_code == 401


def test_a_revoked_key_stops_working_at_once(client, owner):
    created = create_key(client, owner)
    assert client.get("/api/projects", headers={"X-Api-Key": created["key"]}).status_code == 200
    assert client.delete(f"/api/api-keys/{created['id']}", headers=owner).status_code == 204
    assert client.get("/api/projects", headers={"X-Api-Key": created["key"]}).status_code == 401


def test_another_user_cannot_revoke_your_key(client, owner):
    created = create_key(client, owner)
    assert register(client, "other-keys@tpt.local", org="Other Keys Ltd").status_code == 201
    other = bearer(client, "other-keys@tpt.local")
    assert client.delete(f"/api/api-keys/{created['id']}", headers=other).status_code == 404
    assert client.get("/api/projects", headers={"X-Api-Key": created["key"]}).status_code == 200


def test_creating_a_key_needs_a_session(client):
    assert client.post("/api/api-keys", json={"name": "x"}).status_code == 401
