//! Request extractors that fail with the shared error body instead of axum's plain text. The
//! messages do not quote the input, which the error handler would log: it can hold a record id.

use axum::body::Bytes;
use axum::extract::{FromRequest, FromRequestParts, Path, Query, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;
use rolodex_core::DomainError;
use serde::de::DeserializeOwned;

use crate::error_handler::HttpError;

/// Query parameters. Use instead of `axum::extract::Query`, which answers in plain text.
#[derive(Clone, Copy, Debug, Default)]
pub struct QueryParams<T>(pub T);

impl<S, T> FromRequestParts<S> for QueryParams<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = HttpError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Query::<T>::from_request_parts(parts, state).await {
            Ok(Query(value)) => Ok(Self(value)),
            Err(_) => Err(DomainError::validation("Invalid query string.").into()),
        }
    }
}

/// Path parameters. Use instead of `axum::extract::Path`, which answers in plain text.
#[derive(Clone, Copy, Debug, Default)]
pub struct PathParams<T>(pub T);

impl<S, T> FromRequestParts<S> for PathParams<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Send,
{
    type Rejection = HttpError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Path::<T>::from_request_parts(parts, state).await {
            Ok(Path(value)) => Ok(Self(value)),
            Err(_) => Err(DomainError::validation("Invalid path.").into()),
        }
    }
}

/// The body as sent. Use instead of `axum::body::Bytes`, which answers in plain text.
#[derive(Clone, Debug, Default)]
pub struct RawBody(pub Bytes);

impl<S: Send + Sync> FromRequest<S> for RawBody {
    type Rejection = HttpError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Bytes::from_request(request, state).await {
            Ok(bytes) => Ok(Self(bytes)),
            Err(rejection) if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE => {
                Err(HttpError::status(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "Request body is too large.",
                    "PAYLOAD_TOO_LARGE",
                ))
            }
            Err(_) => Err(DomainError::validation("Could not read the request body.").into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::routing::get;
    use serde::Deserialize;
    use tower::ServiceExt;

    use super::*;

    #[derive(Deserialize)]
    struct Input {
        page: u32,
    }

    async fn status(uri: &str) -> StatusCode {
        let app = Router::new()
            .route(
                "/",
                get(|QueryParams(input): QueryParams<Input>| async move { input.page.to_string() }),
            )
            .route(
                "/{page}",
                get(|PathParams(page): PathParams<u32>| async move { page.to_string() }),
            );
        let request = Request::builder()
            .uri(uri)
            .body(Body::empty())
            .expect("request");
        app.oneshot(request).await.expect("response").status()
    }

    #[tokio::test]
    async fn rejects_bad_parameters_as_validation_errors() {
        assert_eq!(status("/?page=1").await, StatusCode::OK);
        assert_eq!(status("/1").await, StatusCode::OK);
        assert_eq!(status("/?page=one").await, StatusCode::BAD_REQUEST);
        assert_eq!(status("/one").await, StatusCode::BAD_REQUEST);
    }
}
