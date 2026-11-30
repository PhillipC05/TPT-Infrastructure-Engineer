"""
Fixtures for the HTTP contract suite (see client_factory.py for the environment it needs).
"""
import pytest

from client_factory import LIVE_DB_URL, make_client, require_live_config, truncate_db


@pytest.fixture(autouse=True)
def reset_database_between_tests():
    """Each test starts from an empty database, so tests can register fixed emails."""
    require_live_config()
    truncate_db(LIVE_DB_URL)


@pytest.fixture
def client():
    client = make_client()
    yield client
    client.close()


@pytest.fixture
def test_user_credentials():
    return {
        "email": "test@tpt.local",
        "password": "TestPassword123!",
        "organisation": "Test Organisation",
    }
