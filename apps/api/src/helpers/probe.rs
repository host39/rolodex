//! `server probe`: the container's health check, for images without a shell or HTTP client.
//! Asks the running server's `/ready` on its `PORT` and succeeds on `200`.

use std::process::ExitCode;
use std::time::Duration;

use rolodex_database::Env;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const TIMEOUT: Duration = Duration::from_secs(5);

pub async fn run() -> ExitCode {
    let env = Env::load();
    let address = format!("127.0.0.1:{}", env.get("PORT").unwrap_or("3000"));
    match tokio::time::timeout(TIMEOUT, ready(&address)).await {
        Ok(Ok(true)) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}

async fn ready(address: &str) -> std::io::Result<bool> {
    let mut stream = TcpStream::connect(address).await?;
    stream
        .write_all(b"GET /ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await?;
    let mut head = [0u8; 12];
    stream.read_exact(&mut head).await?;
    Ok(&head == b"HTTP/1.1 200")
}
