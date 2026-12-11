use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

const MAX_BODY: usize = 16 * 1024;
const WINDOW: Duration = Duration::from_secs(60);
const LIMIT: usize = 5;
const HEADERS: [(&str, &str); 7] = [
    ("content-security-policy", "default-src 'none'; style-src 'self'; img-src 'self' https:; font-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"),
    ("strict-transport-security", "max-age=63072000; includeSubDomains"),
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "no-referrer"),
    ("permissions-policy", "camera=(), microphone=(), geolocation=()"),
    ("cross-origin-opener-policy", "same-origin"),
    ("cross-origin-resource-policy", "same-origin"),
];

#[derive(Clone, Default)]
struct Limiter(Arc<Mutex<HashMap<String, Vec<Instant>>>>);

impl Limiter {
    fn allow(&self, client: &str) -> bool {
        let Ok(mut map) = self.0.lock() else { return false };
        let now = Instant::now();
        let hits = map.entry(client.to_owned()).or_default();
        hits.retain(|t| now.duration_since(*t) < WINDOW);
        if hits.len() >= LIMIT {
            return false;
        }
        hits.push(now);
        true
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contact {
    name: String,
    email: String,
    message: String,
}

fn email_ok(email: &str) -> bool {
    let Some((user, domain)) = email.split_once('@') else { return false };
    !user.is_empty() && user.len() <= 64 && domain.contains('.') && domain.len() <= 190
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn valid(c: &Contact) -> bool {
    let name = c.name.trim().chars().count();
    let message = c.message.trim().chars().count();
    (1..=100).contains(&name) && (1..=5000).contains(&message) && email_ok(c.email.trim())
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({"status": "ok"}))
}

async fn contact(State(limiter): State<Limiter>, ConnectInfo(addr): ConnectInfo<SocketAddr>, Json(body): Json<Contact>) -> Response {
    if !valid(&body) {
        return (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({"error": "invalid"}))).into_response();
    }
    if !limiter.allow(&addr.ip().to_string()) {
        return (StatusCode::TOO_MANY_REQUESTS, Json(json!({"error": "too_many_requests"}))).into_response();
    }
    (StatusCode::ACCEPTED, Json(json!({"status": "received"}))).into_response()
}

fn app(site: &str) -> Router {
    let pages = ServeDir::new(site).append_index_html_on_directories(true);
    let mut router = Router::new()
        .route("/api/health", get(health))
        .route("/api/contact", post(contact))
        .fallback_service(pages)
        .with_state(Limiter::default())
        .layer(RequestBodyLimitLayer::new(MAX_BODY));
    for (name, value) in HEADERS {
        router = router.layer(SetResponseHeaderLayer::overriding(HeaderName::from_static(name), HeaderValue::from_static(value)));
    }
    router.layer(SetResponseHeaderLayer::overriding(header::SERVER, HeaderValue::from_static("app")))
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let port = std::env::var("PORT").ok().and_then(|p| p.parse::<u16>().ok()).unwrap_or(8080);
    let site = std::env::var("SITE_DIR").unwrap_or_else(|_| "site".to_owned());
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port))).await?;
    axum::serve(listener, app(&site).into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::extract::connect_info::MockConnectInfo;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn service() -> Router {
        app(concat!(env!("CARGO_MANIFEST_DIR"), "/site")).layer(MockConnectInfo(SocketAddr::from(([127, 0, 0, 1], 9))))
    }

    async fn call(request: Request<Body>) -> (StatusCode, axum::http::HeaderMap, String) {
        let response = service().oneshot(request).await.expect("response");
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.expect("body").to_bytes();
        (status, headers, String::from_utf8_lossy(&bytes).into_owned())
    }

    #[tokio::test]
    async fn home_has_security_headers() {
        let (status, headers, body) = call(Request::get("/").body(Body::empty()).expect("req")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("<!DOCTYPE html>"));
        assert!(headers["content-security-policy"].to_str().expect("csp").contains("default-src 'none'"));
        assert_eq!(headers["x-content-type-options"], "nosniff");
    }

    #[tokio::test]
    async fn contact_is_validated() {
        let good = r#"{"name":"Anna","email":"anna@example.com","message":"Ciao"}"#;
        let bad = r#"{"name":"Anna","email":"nope","message":"Ciao"}"#;
        let extra = r#"{"name":"Anna","email":"anna@example.com","message":"Ciao","x":1}"#;
        let post = |b: &'static str| Request::post("/api/contact").header("content-type", "application/json").body(Body::from(b)).expect("req");
        assert_eq!(call(post(good)).await.0, StatusCode::ACCEPTED);
        assert_eq!(call(post(bad)).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(call(post(extra)).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn oversized_bodies_are_refused() {
        let big = format!(r#"{{"name":"A","email":"a@example.com","message":"{}"}}"#, "x".repeat(MAX_BODY));
        let request = Request::post("/api/contact").header("content-type", "application/json").body(Body::from(big)).expect("req");
        assert_eq!(call(request).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[test]
    fn limiter_blocks_bursts() {
        let limiter = Limiter::default();
        assert!((0..LIMIT).all(|_| limiter.allow("1.2.3.4")));
        assert!(!limiter.allow("1.2.3.4"));
        assert!(limiter.allow("5.6.7.8"));
    }
}
