"""
Outbound webhook subscriptions: https only, public hosts only, known events only, secret shown once,
organisation-scoped, and never able to fail the request that caused the event.
"""
import pytest

from test_hardening import bearer, register


@pytest.fixture
def owner(client):
    assert register(client, "owner-hooks@tpt.local", org="Hooks Ltd").status_code == 201
    return bearer(client, "owner-hooks@tpt.local")


def subscribe(client, headers, url="https://hooks.tpt-test.invalid/receive", events=("project.created",)):
    return client.post("/api/webhooks", json={"url": url, "events": list(events)}, headers=headers)


def test_a_subscription_shows_its_secret_once(client, owner):
    resp = subscribe(client, owner)
    assert resp.status_code == 201, resp.text
    created = resp.json()
    assert created["secret"].startswith("whsec_")
    listed = client.get("/api/webhooks", headers=owner).json()
    entry = next(w for w in listed if w["id"] == created["id"])
    assert "secret" not in entry
    assert entry["events"] == ["project.created"]


@pytest.mark.parametrize("url", [
    "http://hooks.example.com/x",
    "https://localhost/x",
    "https://127.0.0.1/x",
    "https://192.168.0.10/x",
    "not a url",
])
def test_private_or_plain_urls_are_refused(client, owner, url):
    assert subscribe(client, owner, url=url).status_code == 422


def test_an_unknown_event_is_refused(client, owner):
    assert subscribe(client, owner, events=("project.deleted",)).status_code == 422


def test_at_least_one_event_is_required(client, owner):
    assert subscribe(client, owner, events=()).status_code == 422


def test_an_api_key_cannot_subscribe(client, owner):
    key = client.post("/api/api-keys", json={"name": "hooks"}, headers=owner).json()["key"]
    resp = subscribe(client, {"X-Api-Key": key})
    assert resp.status_code == 403


def test_revoking_a_subscription_is_once_only_and_organisation_scoped(client, owner):
    hook = subscribe(client, owner).json()
    assert register(client, "other-hooks@tpt.local", org="Other Hooks Ltd").status_code == 201
    other = bearer(client, "other-hooks@tpt.local")
    assert client.delete(f"/api/webhooks/{hook['id']}", headers=other).status_code == 404
    assert client.delete(f"/api/webhooks/{hook['id']}", headers=owner).status_code == 204
    assert client.delete(f"/api/webhooks/{hook['id']}", headers=owner).status_code == 404


def test_an_undeliverable_subscriber_never_fails_the_change(client, owner):
    subscribe(client, owner)
    resp = client.post("/api/projects", json={"name": "Hooked project", "budget": 500}, headers=owner)
    assert resp.status_code == 201


def test_sensor_threshold_is_a_subscribable_event(client, owner):
    resp = subscribe(client, owner, events=("sensor.threshold",))
    assert resp.status_code == 201, resp.text


def test_a_critical_reading_succeeds_when_the_subscriber_is_unreachable(client, owner):
    subscribe(client, owner, events=("sensor.threshold",))
    sensor = client.post(
        "/api/digital-twin/sensors",
        json={"label": "Piezometer hook", "unit": "kPa", "warning_high": 50, "critical_high": 80},
        headers=owner,
    ).json()["id"]
    resp = client.post(f"/api/digital-twin/sensors/{sensor}/readings", json={"value": 90}, headers=owner)
    assert resp.status_code == 201, resp.text
    assert resp.json()["alert_level"] == "critical"


def test_the_signing_secret_is_stored_sealed_not_in_plain_text(client, owner):
    import os

    import psycopg2

    created = subscribe(client, owner).json()
    conn = psycopg2.connect(os.environ["TPT_TEST_DATABASE_URL"])
    try:
        with conn.cursor() as cur:
            cur.execute("SELECT secret, secret_enc FROM webhooks WHERE id = %s", (created["id"],))
            plain, sealed = cur.fetchone()
    finally:
        conn.close()
    assert plain == ""
    assert sealed and created["secret"] not in sealed
    assert all(c in "0123456789abcdef" for c in sealed)
