"""
/api/ai/assist (TODO.md Phase 28). The test server has no AI provider configured, so a real prompt
must get a clear 503 rather than a made-up answer. Provider-backed answers are not tested here.
"""
import pytest

from test_hardening import bearer, register


@pytest.fixture
def owner(client):
    assert register(client, "owner-ai@tpt.local", org="AI Assist Ltd").status_code == 201
    return bearer(client, "owner-ai@tpt.local")


def test_assist_needs_a_session(client):
    assert client.post("/api/ai/assist", json={"prompt": "hello"}).status_code == 401


def test_empty_prompt_is_400(client, owner):
    assert client.post("/api/ai/assist", json={"prompt": "   "}, headers=owner).status_code == 400


def test_without_a_provider_the_answer_is_503_not_a_guess(client, owner):
    resp = client.post("/api/ai/assist", json={"prompt": "What is a gabion wall?"}, headers=owner)
    assert resp.status_code == 503
    assert "AI provider" in resp.json()["detail"]
