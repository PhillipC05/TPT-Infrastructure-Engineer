"""
WebSocket contract tests (TODO.md Phase 28): the token is taken from the subprotocol, not the query
string; presence; document locks are per project and per socket; other organisations are refused;
oversized messages close the socket.
"""
import json
import os

import pytest
from websockets.exceptions import ConnectionClosed, InvalidStatus
from websockets.sync.client import connect

from client_factory import LIVE_BASE_URL
from test_hardening import bearer, register

PASSWORD = "SecurePass123!"


def ws_url(path: str) -> str:
    return LIVE_BASE_URL.replace("http://", "ws://").replace("https://", "wss://") + path


def token_of(headers: dict) -> str:
    return headers["Authorization"].split(" ", 1)[1]


def open_socket(project_id: str, token: str):
    return connect(
        ws_url(f"/api/ws/projects/{project_id}"),
        subprotocols=["tpt.v1", token],
        open_timeout=10,
    )


def read_until(ws, kind: str, timeout: float = 5.0) -> dict:
    """Reads messages until one has the given type, or fails."""
    for _ in range(50):
        message = json.loads(ws.recv(timeout=timeout))
        if message.get("type") == kind:
            return message
    raise AssertionError(f"no {kind!r} message arrived")


@pytest.fixture
def owner(client):
    assert register(client, "owner-ws@tpt.local", org="Socket Ltd").status_code == 201
    return bearer(client, "owner-ws@tpt.local")


@pytest.fixture
def project_id(client, owner):
    resp = client.post("/api/projects", json={"name": "Socket Project"}, headers=owner)
    assert resp.status_code == 201
    return resp.json()["id"]


def test_token_in_the_query_string_is_no_longer_accepted(client, owner, project_id):
    token = token_of(owner)
    with pytest.raises(InvalidStatus) as refused:
        connect(ws_url(f"/api/ws/projects/{project_id}?token={token}"), open_timeout=10)
    assert refused.value.response.status_code == 401


def test_socket_takes_the_token_from_the_subprotocol_and_gets_presence(client, owner, project_id):
    with open_socket(project_id, token_of(owner)) as ws:
        assert ws.subprotocol == "tpt.v1"
        presence = read_until(ws, "presence_list")
        assert len(presence["users"]) >= 1


def test_project_from_another_organisation_is_refused(client, owner, project_id):
    assert register(client, "outsider-ws@tpt.local", org="Outsiders Ltd").status_code == 201
    outsider = bearer(client, "outsider-ws@tpt.local")
    with pytest.raises(InvalidStatus) as refused:
        open_socket(project_id, token_of(outsider))
    assert refused.value.response.status_code == 403


def test_lock_is_denied_to_a_second_socket_until_the_first_closes(client, owner, project_id):
    token = token_of(owner)
    document = {"type": "lock_document", "document_id": "drawing-17", "document_type": "design"}
    with open_socket(project_id, token) as first:
        read_until(first, "presence_list")
        first.send(json.dumps(document))
        assert read_until(first, "lock_granted")["document_id"] == "drawing-17"

        with open_socket(project_id, token) as second:
            read_until(second, "presence_list")
            second.send(json.dumps(document))
            denied = read_until(second, "lock_denied")
            assert denied["document_id"] == "drawing-17"

    # The first socket has closed: its lock is released, so the same user can take it on a new socket.
    with open_socket(project_id, token) as third:
        read_until(third, "presence_list")
        third.send(json.dumps(document))
        assert read_until(third, "lock_granted")["document_id"] == "drawing-17"


def test_oversized_message_closes_the_socket(client, owner, project_id):
    with open_socket(project_id, token_of(owner)) as ws:
        read_until(ws, "presence_list")
        ws.send("x" * (17 * 1024))
        with pytest.raises(ConnectionClosed):
            for _ in range(20):
                ws.recv(timeout=5)


def test_lock_on_an_unknown_type_or_bad_id_is_ignored(client, owner, project_id):
    token = token_of(owner)
    with open_socket(project_id, token) as first:
        read_until(first, "presence_list")
        first.send(json.dumps({"type": "lock_document", "document_id": "x-1", "document_type": "anything"}))
        first.send(json.dumps({"type": "lock_document", "document_id": "<b>", "document_type": "design"}))
        first.send(json.dumps({"type": "lock_document", "document_id": "drawing-18", "document_type": "design"}))
        assert read_until(first, "lock_granted")["document_id"] == "drawing-18"

        # While the first socket still holds its lock, only the valid target is listed.
        with open_socket(project_id, token) as second:
            listing = read_until(second, "active_locks")
            assert [lock["document_id"] for lock in listing["locks"]] == ["drawing-18"]
