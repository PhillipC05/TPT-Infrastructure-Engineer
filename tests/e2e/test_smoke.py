"""
Browser smoke test (Playwright, Chromium). It registers a user through the API, signs in through the
login page, and opens the Projects screen. It runs only when E2E_BASE_URL points at a running server
that serves a built frontend (npm run build, then the backend):

    E2E_BASE_URL=http://127.0.0.1:8000 python -m pytest tests/e2e -v

It is not part of the contract suite, because it needs a browser and a built frontend.
"""
import os
import re
import uuid

import httpx
import pytest

BASE = os.environ.get("E2E_BASE_URL", "").rstrip("/")
PASSWORD = "SecurePass123!"

pytestmark = pytest.mark.skipif(not BASE, reason="set E2E_BASE_URL to a running server to run the browser test")


def test_sign_in_and_open_projects():
    from playwright.sync_api import expect, sync_playwright

    email = f"e2e-{uuid.uuid4().hex[:10]}@tpt.local"
    with httpx.Client(base_url=BASE) as api:
        resp = api.post(
            "/auth/register",
            json={
                "email": email,
                "password": PASSWORD,
                "first_name": "Browser",
                "last_name": "Test",
                "organisation_name": f"E2E {uuid.uuid4().hex[:6]} Ltd",
            },
        )
        assert resp.status_code == 201, resp.text

    with sync_playwright() as p:
        browser = p.chromium.launch()
        try:
            page = browser.new_page()
            page.goto(f"{BASE}/login")
            page.fill('input[type="email"]', email)
            page.fill('input[type="password"]', PASSWORD)
            page.locator('button[type="submit"]').click()
            expect(page).to_have_url(re.compile(r".*/dashboard"))

            # A new account sees the onboarding tour once. Skip it, as a user would.
            skip = page.get_by_role("button", name="Skip tour")
            if skip.count():
                skip.click()

            page.get_by_role("button", name="Projects").first.click()
            expect(page).to_have_url(re.compile(r".*/projects$"))
        finally:
            browser.close()
