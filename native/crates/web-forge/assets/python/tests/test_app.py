from fastapi.testclient import TestClient

from app.main import app

client = TestClient(app)


def test_home_has_security_headers():
    response = client.get("/")
    assert response.status_code == 200
    assert "default-src 'none'" in response.headers["content-security-policy"]
    assert response.headers["x-content-type-options"] == "nosniff"


def test_pages_and_assets_are_served():
    assert client.get("/style.css").status_code == 200
    assert client.get("/robots.txt").status_code == 200


def test_unknown_paths_and_traversal_are_refused():
    assert client.get("/missing").status_code == 404
    assert client.get("/..%2Fapp%2Fmain.py").status_code == 404


def test_contact_validates_and_limits():
    good = {"name": "Anna", "email": "anna@example.com", "message": "Ciao"}
    assert client.post("/api/contact", json=good).status_code == 202
    assert client.post("/api/contact", json={**good, "email": "x"}).status_code == 422
    assert client.post("/api/contact", json={**good, "extra": 1}).status_code == 422
    codes = [client.post("/api/contact", json=good).status_code for _ in range(6)]
    assert 429 in codes


def test_health():
    assert client.get("/api/health").json() == {"status": "ok"}
