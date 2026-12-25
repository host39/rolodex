use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::routing::post;
use http_body_util::BodyExt;
use rolodex_middleware::JsonBody;
use tower::ServiceExt;

#[tokio::test]
async fn redacts_json_type_errors_in_responses_and_logs() {
    use std::io::{self, Write};
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);

    impl Write for Log {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("log").write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("test subscriber");
    let app = Router::new().route(
        "/",
        post(|JsonBody(_): JsonBody<rolodex_contracts::WriteRequest>| async { StatusCode::OK }),
    );
    let marker = "synthetic-private-value";
    let request = Request::builder()
        .method("POST")
        .uri("/")
        .header("content-type", "application/json")
        .body(Body::from(format!(r#"{{"writes":[{{"id":"00000000-0000-0000-0000-000000000001","revision":"{marker}"}}]}}"#)))
        .expect("request");
    let response = app.oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    assert!(!String::from_utf8_lossy(&bytes).contains(marker));
    let body: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(body["code"], "VALIDATION_ERROR");
    assert_eq!(body["field"], "revision");
    let captured = log.0.lock().expect("log");
    let captured = String::from_utf8_lossy(&captured);
    assert!(captured.contains("revision"), "{captured}");
    assert!(captured.contains("JSON fields do not match"));
    assert!(!captured.contains(marker));
}
