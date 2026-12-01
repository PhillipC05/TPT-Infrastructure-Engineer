"""
Rate limiting returns 429. The main suite runs with TESTING=true, which switches the limits off,
so this test needs a second server started without TESTING. Set TPT_TEST_RATE_LIMIT_URL to its
base URL (for example http://127.0.0.1:8001) and it runs; otherwise it is skipped.
"""
import os

import httpx
import pytest

RATE_URL = os.getenv("TPT_TEST_RATE_LIMIT_URL", "").rstrip("/")


@pytest.mark.skipif(not RATE_URL, reason="set TPT_TEST_RATE_LIMIT_URL to a server started without TESTING")
def test_login_is_limited_to_ten_attempts_a_minute():
    client = httpx.Client(base_url=RATE_URL, timeout=10)
    statuses = [
        client.post("/auth/login", data={"username": "nobody@tpt.local", "password": "wrong-pass"}).status_code
        for _ in range(12)
    ]
    assert 429 in statuses, statuses
    assert statuses.index(429) == 10, statuses
    assert statuses[-1] == 429
