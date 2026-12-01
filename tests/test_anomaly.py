"""
Anomaly baselines are per organisation (TODO.md Phase 23 and 28): one tenant's prices must never
shape another tenant's flags.
"""
from test_hardening import bearer, register

ITEM = "isolation-test-item"


def _org(client, email, name):
    assert register(client, email, org=name).status_code == 201
    return bearer(client, email)


def _flagged(result, item):
    return any(entry.get("item_id") == item for entry in result.get("anomalies", []))


def test_one_organisations_baseline_does_not_flag_another(client):
    org_a = _org(client, "anomaly-a@tpt.local", "Anomaly A Ltd")
    org_b = _org(client, "anomaly-b@tpt.local", "Anomaly B Ltd")

    # Organisation A builds a baseline of about 100 for the item.
    for rate in (100.0, 102.0, 98.0, 101.0):
        resp = client.post("/api/anomaly/analyse", json={"rates": {ITEM: rate}}, headers=org_a)
        assert resp.status_code == 200

    # Organisation A sees 500 as an outlier.
    own = client.post("/api/anomaly/analyse", json={"rates": {ITEM: 500.0}}, headers=org_a).json()
    assert _flagged(own, ITEM), own

    # Organisation B has no history for the item, so the same 500 is not judged against A's.
    other = client.post("/api/anomaly/analyse", json={"rates": {ITEM: 500.0}}, headers=org_b).json()
    assert not _flagged(other, ITEM), other
