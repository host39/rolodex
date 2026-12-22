//! The vault's one bearer token. An accepted request also takes one of a few slots, so the
//! owner's client cannot exhaust the database pool.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

use crate::error_handler::HttpError;

/// Record requests served at once; more get `429`.
pub const RECORD_REQUESTS: usize = 8;

#[derive(Clone)]
pub struct Bearer {
    expected: Arc<str>,
    slots: Arc<Semaphore>,
}

impl Bearer {
    pub fn new(token: &str, requests: usize) -> Self {
        Self {
            expected: format!("Bearer {token}").into(),
            slots: Arc::new(Semaphore::new(requests)),
        }
    }

    /// Exactly one `Authorization` header with the expected value, compared in constant time.
    fn accepts(&self, request: &Request) -> bool {
        let mut values = request.headers().get_all(header::AUTHORIZATION).iter();
        let valid = values
            .next()
            .is_some_and(|value| bool::from(value.as_bytes().ct_eq(self.expected.as_bytes())));
        valid && values.next().is_none()
    }
}

pub async fn auth(State(bearer): State<Bearer>, request: Request, next: Next) -> Response {
    if !bearer.accepts(&request) {
        let mut response = HttpError::status(
            StatusCode::UNAUTHORIZED,
            "A valid token is required.",
            "UNAUTHORIZED",
        )
        .into_response();
        response
            .headers_mut()
            .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        return response;
    }
    let Ok(_slot) = bearer.slots.try_acquire() else {
        return HttpError::status(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many requests. Try again shortly.",
            "TOO_MANY_REQUESTS",
        )
        .into_response();
    };
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::body::Body;
    use axum::routing::get;
    use tower::ServiceExt;

    use super::*;

    async fn send(bearer: Bearer, tokens: &[&str]) -> Response {
        let app = Router::new()
            .route("/", get(|| async { "ok" }))
            .layer(axum::middleware::from_fn_with_state(bearer, auth));
        let mut request = Request::builder().uri("/");
        for token in tokens {
            request = request.header(header::AUTHORIZATION, *token);
        }
        app.oneshot(request.body(Body::empty()).expect("request"))
            .await
            .expect("response")
    }

    #[tokio::test]
    async fn accepts_only_the_one_token() {
        let bearer = || Bearer::new("secret", 1);
        let ok = send(bearer(), &["Bearer secret"]).await;
        assert_eq!(ok.status(), StatusCode::OK);
        for tokens in [
            &[] as &[&str],
            &["Bearer secre"],
            &["bearer secret"],
            &["secret"],
            &["Bearer secret", "Bearer secret"],
        ] {
            let refused = send(bearer(), tokens).await;
            assert_eq!(refused.status(), StatusCode::UNAUTHORIZED, "{tokens:?}");
            assert_eq!(refused.headers()[header::WWW_AUTHENTICATE], "Bearer");
        }
    }

    #[tokio::test]
    async fn answers_429_when_every_slot_is_taken() {
        let full = send(Bearer::new("secret", 0), &["Bearer secret"]).await;
        assert_eq!(full.status(), StatusCode::TOO_MANY_REQUESTS);
    }
}
