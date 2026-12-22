//! HTTP cross-cutting concerns for axum apps.
//!
//! Layer order in `apps/api` (outermost first): [`security_headers()`], [`request_id()`],
//! [`request_logger()`], [`catch_panics()`], [`deadline()`], then [`auth()`] around the record
//! routes. Handlers return `Result<_, HttpError>` and let [`HttpError`] map domain errors to
//! status codes and the shared error body. There is no CORS layer: no browser calls this API.
//!
//! This crate must not depend on `rolodex-database`.

pub mod auth;
pub mod deadline;
pub mod error_handler;
pub mod error_response;
pub mod extract;
pub mod headers;
pub mod panics;
pub mod request_id;
pub mod request_logger;

pub use crate::auth::{Bearer, RECORD_REQUESTS, auth};
pub use crate::deadline::{REQUEST_TIMEOUT, deadline};
pub use crate::error_handler::{HttpError, method_not_allowed, not_found};
pub use crate::error_response::ErrorResponse;
pub use crate::extract::{PathParams, QueryParams, RawBody};
pub use crate::headers::security_headers;
pub use crate::panics::catch_panics;
pub use crate::request_id::{REQUEST_ID_HEADER, request_id};
pub use crate::request_logger::request_logger;
