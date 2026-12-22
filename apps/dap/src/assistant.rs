//! The door for an assistant: a socket that only this person's programs can reach. The page decides
//! what to answer, because it has the contacts and knows what is shared.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::ipc::Channel;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, State, Wry};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::oneshot;
use tokio::time::timeout;

/// Longest question and longest answer.
const MAX_LINE: u64 = 4 * 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(15);
const NOT_OPEN: &str = "Rolodex is not open. Ask the person to open and unlock it.";
const NO_ANSWER: &str = "Rolodex did not answer.";

/// One line of JSON each way.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Found(Value),
    Refused(String),
}

#[derive(Clone, Serialize)]
pub struct Asked {
    number: u64,
    /// `{ tool, arguments }`, as JSON.
    question: String,
}

#[derive(Default)]
struct Door {
    page: Mutex<Option<Channel<Asked>>>,
    waiting: Mutex<HashMap<u64, oneshot::Sender<Answer>>>,
    count: AtomicU64,
}

impl Door {
    async fn ask(&self, question: String) -> Answer {
        let refuse = || Answer::Refused(NO_ANSWER.to_owned());
        let page = lock(&self.page).clone();
        let Some(page) = page else {
            return Answer::Refused(NOT_OPEN.to_owned());
        };
        let number = self.count.fetch_add(1, Ordering::Relaxed);
        let (send, receive) = oneshot::channel();
        lock(&self.waiting).insert(number, send);
        let answer = match page.send(Asked { number, question }) {
            Ok(()) => timeout(PATIENCE, receive).await.ok().and_then(Result::ok),
            Err(_) => None,
        };
        lock(&self.waiting).remove(&number);
        answer.unwrap_or_else(refuse)
    }
}

fn lock<T>(shared: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The page takes questions from now on.
#[tauri::command]
fn listen(door: State<'_, Arc<Door>>, questions: Channel<Asked>) {
    *lock(&door.page) = Some(questions);
}

#[tauri::command]
fn answer(door: State<'_, Arc<Door>>, number: u64, answer: Answer) {
    if let Some(waiting) = lock(&door.waiting).remove(&number) {
        // Too late.
        let _ = waiting.send(answer);
    }
}

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("assistant")
        .invoke_handler(tauri::generate_handler![listen, answer])
        .setup(|app, _| {
            let door = Arc::new(Door::default());
            app.manage(door.clone());
            // Contacts work without an assistant, so a desktop without the folder is no failure.
            tauri::async_runtime::spawn(async move { serve(door).await.ok() });
            Ok(())
        })
        .build()
}

/// In the folder that the system keeps for this person and empties at sign-out.
fn socket() -> io::Result<PathBuf> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").filter(|folder| !folder.is_empty());
    let folder = folder.ok_or(io::ErrorKind::NotFound)?;
    Ok(PathBuf::from(folder).join("rolodex"))
}

async fn serve(door: Arc<Door>) -> io::Result<()> {
    let folder = socket()?;
    fs::create_dir_all(&folder)?;
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700))?;
    let path = folder.join("assistant");
    // Left by a window that crashed. Only one window runs at a time.
    match fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let listener = UnixListener::bind(path)?;
    loop {
        let (stream, _) = listener.accept().await?;
        let door = door.clone();
        tauri::async_runtime::spawn(async move { reply(&door, stream).await.ok() });
    }
}

async fn reply(door: &Door, mut stream: UnixStream) -> io::Result<()> {
    let question = timeout(PATIENCE, read_line(&mut stream)).await??;
    let mut line = serde_json::to_vec(&door.ask(question).await)?;
    line.push(b'\n');
    stream.write_all(&line).await
}

async fn read_line(stream: &mut UnixStream) -> io::Result<String> {
    let mut line = String::new();
    BufReader::new(stream.take(MAX_LINE))
        .read_line(&mut line)
        .await?;
    Ok(line)
}

/// Asks the open window from another process.
pub async fn ask(question: &Value) -> Answer {
    let Ok(mut stream) = connect().await else {
        return Answer::Refused(NOT_OPEN.to_owned());
    };
    let exchange = async {
        stream.write_all(format!("{question}\n").as_bytes()).await?;
        let line = read_line(&mut stream).await?;
        io::Result::Ok(serde_json::from_str(&line)?)
    };
    // The window gives up first and says so.
    match timeout(PATIENCE * 2, exchange).await {
        Ok(Ok(answer)) => answer,
        _ => Answer::Refused(NO_ANSWER.to_owned()),
    }
}

async fn connect() -> io::Result<UnixStream> {
    UnixStream::connect(socket()?.join("assistant")).await
}
