//! Control-endpoint transport rules shared by both binaries: one
//! request per connection, a 5 s request deadline and the JSON error
//! envelope when it is missed. Every response carries
//! `Connection: close`, which hyper honours by closing the socket
//! after the body.

use axum::extract::Request;
use axum::http::header::CONNECTION;
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::future::Future;
use std::time::Duration;

/// Spec 02 section 4 and spec 03 section 3: 5 s per request.
pub const CONTROL_DEADLINE: Duration = Duration::from_secs(5);

pub async fn single_request(req: Request, next: Next) -> Response {
    bounded(CONTROL_DEADLINE, next.run(req)).await
}

/// Reject a declared body over the route cap with the error envelope
/// before an extractor reads it. `DefaultBodyLimit` remains the
/// backstop for a body without a declared length.
pub async fn oversize_guard(req: Request, next: Next, cap: usize) -> Response {
    match oversize(&req, cap) {
        Some(response) => response,
        None => next.run(req).await,
    }
}

fn oversize(req: &Request, cap: usize) -> Option<Response> {
    let len = req
        .headers()
        .get(axum::http::header::CONTENT_LENGTH)?
        .to_str()
        .ok()?
        .parse::<u64>()
        .ok()?;
    if len <= cap as u64 {
        return None;
    }
    Some(
        (
            StatusCode::PAYLOAD_TOO_LARGE,
            axum::Json(webstack_types::err(
                "oversize",
                "request body exceeds the route cap",
            )),
        )
            .into_response(),
    )
}

async fn bounded<F>(deadline: Duration, work: F) -> Response
where
    F: Future<Output = Response>,
{
    let mut response = match tokio::time::timeout(deadline, work).await {
        Ok(response) => response,
        Err(_) => (
            StatusCode::REQUEST_TIMEOUT,
            axum::Json(webstack_types::err("timeout", "request deadline exceeded")),
        )
            .into_response(),
    };
    response
        .headers_mut()
        .insert(CONNECTION, HeaderValue::from_static("close"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::routing::get;
    use axum::Router;
    use tower::ServiceExt;

    async fn ok() -> &'static str {
        "ok"
    }

    fn app() -> Router {
        Router::new()
            .route("/", get(ok))
            .layer(axum::middleware::from_fn(single_request))
    }

    #[tokio::test]
    async fn every_response_closes_the_connection() {
        let response = app()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(CONNECTION).unwrap().to_str().unwrap(),
            "close"
        );
    }

    #[tokio::test]
    async fn a_missed_deadline_is_a_timeout_envelope() {
        let response = bounded(Duration::from_millis(5), async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            StatusCode::OK.into_response()
        })
        .await;
        assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
        assert_eq!(
            response.headers().get(CONNECTION).unwrap().to_str().unwrap(),
            "close"
        );
        let body = axum::body::to_bytes(response.into_body(), 1024).await.unwrap();
        assert!(std::str::from_utf8(&body)
            .unwrap()
            .contains("\"code\":\"timeout\""));
    }

    #[test]
    fn a_declared_body_over_the_cap_is_rejected() {
        let over = Request::builder()
            .header(axum::http::header::CONTENT_LENGTH, "4097")
            .body(Body::empty())
            .unwrap();
        let response = oversize(&over, 4096).expect("over the cap");
        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);

        let at_cap = Request::builder()
            .header(axum::http::header::CONTENT_LENGTH, "4096")
            .body(Body::empty())
            .unwrap();
        assert!(oversize(&at_cap, 4096).is_none());

        let undeclared = Request::builder().body(Body::empty()).unwrap();
        assert!(oversize(&undeclared, 4096).is_none());
    }
}
