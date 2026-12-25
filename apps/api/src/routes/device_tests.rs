//! Whole devices, with the code that the apps run, against the whole server on a real database.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use axum::Router;
use axum::body::Body;
use axum::http::Request as HttpRequest;
use http_body_util::BodyExt;
use jiff::civil::{Date, date};
use jiff::{Timestamp, ToSpan};
use rolodex_client::{
    Access, Answer, Client, ClientError, Device, DeviceError, Meta, Method, Request, Secret,
    create_recovery_key,
};
use rolodex_contracts::{KEY_HEADER, RecordState, RecordWrite};
use rolodex_database::DbPool;
use rolodex_database::operations::migrate;
use rolodex_domain::{Changes, Filters, Selection};
use rsauth::vault::Keys;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use crate::helpers::testing::{PASSWORD, SERVER, SETUP_TOKEN, app_on};

const TODAY: Date = date(2025, 12, 22);
const NEW_PASSWORD: &str = "another long password";
const PASSPHRASE: &str = "seven quiet lanterns";

/// The id of its key, and the encrypted content.
type KeptFile = (String, Vec<u8>);

/// The network and the storage of one device. Clones are the same device.
#[derive(Clone)]
struct Machine {
    app: Router,
    /// The address that the person entered.
    server: Rc<Cell<&'static str>>,
    meta: Rc<RefCell<Option<Meta>>>,
    epochs: Rc<RefCell<BTreeMap<String, i64>>>,
    tokens: Rc<RefCell<BTreeMap<String, String>>>,
    records: Rc<RefCell<BTreeMap<Uuid, RecordState>>>,
    waiting: Rc<RefCell<BTreeMap<Uuid, RecordWrite>>>,
    files: Rc<RefCell<BTreeMap<Uuid, KeptFile>>>,
    clock: Rc<Cell<Timestamp>>,
    /// Everything that was sent, received or kept.
    seen: Rc<RefCell<Vec<u8>>>,
    /// Requests until the connection breaks, and whether that one still reaches the server.
    breaks: Rc<Cell<Option<(usize, bool)>>>,
    /// The server says that it changed the vault, and does not.
    pretends: Rc<Cell<bool>>,
}

impl Machine {
    fn new(app: &Router) -> Self {
        Self {
            app: app.clone(),
            server: Rc::new(Cell::new(SERVER)),
            meta: Rc::default(),
            epochs: Rc::default(),
            tokens: Rc::default(),
            records: Rc::default(),
            waiting: Rc::default(),
            files: Rc::default(),
            clock: Rc::default(),
            seen: Rc::default(),
            breaks: Rc::default(),
            pretends: Rc::default(),
        }
    }

    fn client(&self) -> Client<Self> {
        Client::new(self.clone())
    }

    fn has_seen(&self, text: &str) -> bool {
        contains(&self.seen.borrow(), text)
    }

    /// Fails once the connection is broken. `true` lets the request through although its answer
    /// gets lost.
    fn pass(&self) -> Result<bool, DeviceError> {
        let failed = || DeviceError("offline".to_owned());
        match self.breaks.get() {
            None => Ok(false),
            Some((0, true)) => {
                self.breaks.set(Some((0, false)));
                Ok(true)
            }
            Some((0, false)) => Err(failed()),
            Some((left, arrives)) => {
                self.breaks.set(Some((left - 1, arrives)));
                Ok(false)
            }
        }
    }
}

fn contains(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

impl Device for Machine {
    fn server(&self) -> String {
        self.server.get().to_owned()
    }

    async fn send(&self, request: Request) -> Result<Answer, DeviceError> {
        let is_lost = self.pass()?;
        let changes_vault = request.path.ends_with("/vault/rotate")
            || (request.method.as_str() == "PATCH" && request.path.ends_with("/vault"));
        if self.pretends.get() && changes_vault {
            return Ok(Answer {
                status: 200,
                kid: None,
                body: Vec::new(),
            });
        }
        self.seen.borrow_mut().extend(&request.body);
        self.seen.borrow_mut().extend(request.path.as_bytes());
        let mut built = HttpRequest::builder()
            .method(request.method.as_str())
            .uri(&request.path);
        if let Some(token) = &request.token {
            built = built.header("authorization", format!("Bearer {token}"));
        }
        built = match &request.kid {
            Some(kid) => built.header(KEY_HEADER, kid),
            None => built.header("content-type", "application/json"),
        };
        let built = built.body(Body::from(request.body)).expect("request");
        let response = self.app.clone().oneshot(built).await.expect("infallible");
        let status = response.status().as_u16();
        let kid = response
            .headers()
            .get(KEY_HEADER)
            .and_then(|kid| kid.to_str().ok())
            .map(str::to_owned);
        let body = response.into_body().collect().await.expect("body");
        let body = body.to_bytes().to_vec();
        if is_lost {
            return Err(DeviceError("offline".to_owned()));
        }
        self.seen.borrow_mut().extend(&body);
        Ok(Answer { status, kid, body })
    }

    async fn load_meta(&self, _: Uuid) -> Result<Option<Meta>, DeviceError> {
        Ok(self.meta.borrow().clone())
    }

    async fn load_epoch(&self, username: &str) -> Result<Option<i64>, DeviceError> {
        Ok(self.epochs.borrow().get(username).copied())
    }

    async fn save_epoch(&self, username: &str, epoch: Option<i64>) -> Result<(), DeviceError> {
        let mut epochs = self.epochs.borrow_mut();
        match epoch {
            Some(epoch) => epochs.insert(username.to_owned(), epoch),
            None => epochs.remove(username),
        };
        Ok(())
    }

    async fn load_token(&self, username: &str) -> Result<Option<String>, DeviceError> {
        Ok(self.tokens.borrow().get(username).cloned())
    }

    async fn save_token(&self, username: &str, token: &str) -> Result<(), DeviceError> {
        let mut tokens = self.tokens.borrow_mut();
        tokens.insert(username.to_owned(), token.to_owned());
        Ok(())
    }

    async fn load_records(&self, _: Uuid) -> Result<Vec<RecordState>, DeviceError> {
        Ok(self.records.borrow().values().cloned().collect())
    }

    async fn save(
        &self,
        _: Uuid,
        meta: &Meta,
        records: &[RecordState],
        anew: bool,
    ) -> Result<(), DeviceError> {
        let mut kept = self.records.borrow_mut();
        if anew {
            kept.clear();
        }
        for record in records {
            let json = serde_json::to_vec(record).expect("json");
            self.seen.borrow_mut().extend(json);
            kept.insert(record.id, record.clone());
        }
        *self.meta.borrow_mut() = Some(meta.clone());
        Ok(())
    }

    fn now(&self) -> Timestamp {
        self.clock.get()
    }

    async fn load_waiting(&self, _: Uuid) -> Result<Vec<RecordWrite>, DeviceError> {
        Ok(self.waiting.borrow().values().cloned().collect())
    }

    async fn save_waiting(
        &self,
        _: Uuid,
        writes: &[RecordWrite],
        settled: &[Uuid],
    ) -> Result<(), DeviceError> {
        let mut waiting = self.waiting.borrow_mut();
        for write in writes {
            let json = serde_json::to_vec(write).expect("json");
            self.seen.borrow_mut().extend(json);
            waiting.insert(write.id, write.clone());
        }
        waiting.retain(|id, _| !settled.contains(id));
        Ok(())
    }

    async fn load_file(&self, _: Uuid, id: Uuid) -> Result<Option<(String, Vec<u8>)>, DeviceError> {
        Ok(self.files.borrow().get(&id).cloned())
    }

    async fn save_file(
        &self,
        _: Uuid,
        id: Uuid,
        kid: &str,
        content: &[u8],
    ) -> Result<(), DeviceError> {
        self.seen.borrow_mut().extend(content);
        let file = (kid.to_owned(), content.to_vec());
        self.files.borrow_mut().insert(id, file);
        Ok(())
    }

    async fn remove_files(&self, _: Uuid, ids: &[Uuid]) -> Result<(), DeviceError> {
        self.files.borrow_mut().retain(|id, _| !ids.contains(id));
        Ok(())
    }

    async fn forget(&self, _: Uuid) -> Result<(), DeviceError> {
        self.meta.borrow_mut().take();
        self.records.borrow_mut().clear();
        self.waiting.borrow_mut().clear();
        self.files.borrow_mut().clear();
        Ok(())
    }

    async fn shrink(&self, _: &str, photo: &[u8]) -> Option<Vec<u8>> {
        Some([b"small ", photo].concat())
    }
}

fn fields(value: Value) -> Changes {
    match value {
        Value::Object(fields) => fields,
        _ => Changes::new(),
    }
}

/// An account with a key, unlocked.
async fn start(app: &Router) -> (Machine, Client<Machine>, String) {
    let machine = Machine::new(app);
    let client = machine.client();
    client
        .sign_up("ada", PASSWORD, Some(SETUP_TOKEN))
        .await
        .expect("signed up");
    assert_eq!(client.check().await, Ok(Access::New));
    let recovery_key = create_recovery_key();
    client
        .create_key(&recovery_key, true, None)
        .await
        .expect("a key");
    client.sync().await.expect("synced");
    (machine, client, recovery_key)
}

async fn add(client: &Client<Machine>, name: &str) -> (Uuid, i64) {
    let contact = client
        .create_contact(fields(json!({ "name": name })))
        .await
        .expect("created");
    (contact.id, contact.revision)
}

fn names(client: &Client<Machine>) -> Vec<String> {
    let overview = client.read_overview(TODAY).expect("unlocked");
    let names = overview.records.into_iter().map(|record| record.data.name);
    names.collect()
}

async fn count(db: &DbPool, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
        .fetch_one(db)
        .await
        .expect("counted")
}

/// Every table of the server as text.
async fn dump(db: &DbPool) -> String {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT format('%I.%I', schemaname, tablename) FROM pg_tables
         WHERE schemaname IN ('public', 'auth')",
    )
    .fetch_all(db)
    .await
    .expect("tables");
    let mut dump = String::new();
    for table in tables {
        let query = format!("SELECT coalesce(string_agg(t::text, ' '), '') FROM {table} AS t");
        let rows: String = sqlx::query_scalar(sqlx::AssertSqlSafe(query))
            .fetch_one(db)
            .await
            .expect("rows");
        dump.push_str(&rows);
    }
    dump
}

fn to_hex(text: &str) -> String {
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn only_the_devices_can_read_anything(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (laptop, client, recovery_key) = start(&app).await;
    let photo = client
        .save_photo("beach.jpg", "image/jpeg", b"photo of Grace")
        .await
        .expect("a photo");
    let letter = client
        .save_attachment("letter.pdf", "application/pdf", b"dear Grace")
        .await
        .expect("a file");
    let contact = json!({
        "name": "Grace Hopper", "notes": "met at the harbor", "numbers": ["+1 555 010 9999"],
        "photos": [photo], "attachments": [letter],
    });
    let created = client.create_contact(fields(contact)).await.expect("saved");

    // Another device needs only the name and the password.
    let phone = Machine::new(&app);
    let other = phone.client();
    other.sign_in("ada", PASSWORD).await.expect("signed in");
    assert_eq!(other.unlock_with_session().await, Ok(Access::Unlocked));
    other.sync().await.expect("synced");
    let search = Filters {
        q: "harbor".to_owned(),
        ..Filters::default()
    };
    let found = other.search(&search, TODAY, 30).expect("unlocked");
    assert_eq!(found.len(), 1);
    let read = other.read_contact(created.id).expect("there");
    assert_eq!(read.data, created.data);
    let photo_id = read.photo.expect("a photo");
    let small = other.read_file(photo_id).await.expect("opened");
    assert_eq!(small, b"small photo of Grace");
    assert_eq!(
        other.read_file(letter.id).await.expect("opened"),
        b"dear Grace"
    );
    let export = other.export(&Selection::All).await.expect("exported");
    assert!(export.contains("met at the harbor") && export.contains("letter.pdf"));

    let dump = dump(&db).await;
    assert!(dump.contains("ada"), "the dump has the accounts");
    let secrets = [
        "Grace",
        "harbor",
        "555 010",
        "beach",
        "letter",
        "image/jpeg",
        PASSWORD,
        &recovery_key,
    ];
    for secret in secrets {
        assert!(!dump.contains(secret), "the server has {secret}");
        assert!(!dump.contains(&to_hex(secret)), "the server has {secret}");
        for machine in [&laptop, &phone] {
            assert!(!machine.has_seen(secret), "{secret} left the device");
        }
    }
    assert!(phone.has_seen("RSF1"), "encrypted files were recorded");
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_deleted_contact_takes_its_files_with_it(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (machine, client, _) = start(&app).await;
    let photo = client.save_photo("a.png", "image/png", b"one").await;
    let photo = photo.expect("a photo");
    let (first, _) = add(&client, "Grace").await;
    let second = fields(json!({ "name": "Grace", "photos": [photo] }));
    let second = client.create_contact(second).await.expect("created");

    let review = client.review_merge(first, second.id).expect("a plan");
    assert_eq!(review.changes["photos"][0]["id"], json!(photo.id));
    let merged = client
        .merge_contacts(
            (first, review.primary_revision),
            (second.id, review.secondary_revision),
            TODAY,
        )
        .await
        .expect("merged");
    let archived = client.read_contact(second.id).expect("archived");
    client
        .delete_contact(second.id, archived.revision)
        .await
        .expect("deleted");
    assert_eq!(count(&db, "files").await, 2, "the merged contact has them");
    let archive = fields(json!({ "archived": true }));
    let archived = client
        .update_contact(first, merged.revision, archive, TODAY)
        .await
        .expect("archived");
    client
        .delete_contact(first, archived.revision)
        .await
        .expect("deleted");
    assert_eq!(count(&db, "files").await, 0);
    assert!(machine.files.borrow().is_empty(), "nor on the device");
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn nobody_overwrites_what_they_did_not_see(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let (_, laptop, _) = start(&app).await;
    let (id, revision) = add(&laptop, "Grace").await;
    let phone = Machine::new(&app).client();
    phone.sign_in("ada", PASSWORD).await.expect("signed in");
    phone.unlock_with_session().await.expect("unlocked");
    phone.sync().await.expect("synced");
    let change = |work: &str| fields(json!({ "work": work }));
    laptop
        .update_contact(id, revision, change("Admiral"), TODAY)
        .await
        .expect("saved");
    let refused = phone
        .update_contact(id, revision, change("Pilot"), TODAY)
        .await
        .expect_err("refused");
    assert_eq!(refused.code(), "STALE");
    let read = phone.read_contact(id).expect("there");
    assert_eq!(read.data.work.as_deref(), Some("Admiral"));
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_lost_answer_stores_a_contact_once(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let (machine, client, _) = start(&app).await;
    machine.breaks.set(Some((0, true)));
    add(&client, "Grace").await;
    assert_eq!(client.read_unsent().expect("unlocked").count, 1);
    machine.breaks.set(None);
    client.sync().await.expect("synced");
    assert_eq!(names(&client), ["Grace"]);
    assert_eq!(client.read_unsent().expect("unlocked").count, 0);
    assert_eq!(
        client
            .read_overview(TODAY)
            .expect("unlocked")
            .duplicates
            .len(),
        0
    );
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_device_opens_its_copy_without_a_connection(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let (machine, client, recovery_key) = start(&app).await;
    add(&client, "Grace").await;
    client.add_passphrase(PASSPHRASE).await.expect("added");
    client.sync().await.expect("synced");
    client.lock();
    assert_eq!(client.read_overview(TODAY).err(), Some(ClientError::Locked));

    let session = client.sign_in("ada", PASSWORD).await.expect("signed in");
    let again = machine.client();
    again.resume(session);
    machine.breaks.set(Some((0, false)));
    assert_eq!(again.check().await, Ok(Access::Locked));
    let wrong = Secret::Passphrase("something else".to_owned());
    let refused = again.unlock(&wrong).await.expect_err("wrong");
    assert_eq!(refused.code(), "WRONG_SECRET");
    let passphrase = Secret::Passphrase(PASSPHRASE.to_owned());
    again.unlock(&passphrase).await.expect("unlocked");
    assert_eq!(names(&again), ["Grace"]);
    again.lock();
    let recovery_key = Secret::RecoveryKey(recovery_key);
    again.unlock(&recovery_key).await.expect("unlocked");

    machine.breaks.set(None);
    again.sign_out().await.expect("signed out");
    assert!(machine.records.borrow().is_empty() && machine.meta.borrow().is_none());
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_new_password_unlocks_again(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let (_, client, recovery_key) = start(&app).await;
    add(&client, "Grace").await;
    client
        .change_password(PASSWORD, NEW_PASSWORD)
        .await
        .expect("changed");
    assert!(client.ways().iter().all(|way| !way.stale));
    let other = Machine::new(&app).client();
    let old = other.sign_in("ada", PASSWORD).await.err();
    assert_eq!(old.expect("refused").code(), "INVALID_CREDENTIALS");
    other.sign_in("ada", NEW_PASSWORD).await.expect("signed in");
    assert_eq!(other.unlock_with_session().await, Ok(Access::Unlocked));

    // An administrator hands out a link to set a password, because the old one was forgotten.
    let people = client.list_people().await.expect("an administrator");
    assert!(people[0].username == "ada" && !people[0].pending);
    let enrollment = client.reset_password(people[0].id).await.expect("a link");
    let third = Machine::new(&app).client();
    third.enroll(&enrollment, PASSWORD).await.expect("set");
    third.sign_in("ada", PASSWORD).await.expect("signed in");
    assert_eq!(third.unlock_with_session().await, Ok(Access::Locked));
    third
        .unlock(&Secret::RecoveryKey(recovery_key))
        .await
        .expect("unlocked");
    third.sync().await.expect("synced");
    assert_eq!(names(&third), ["Grace"]);
    // The password opens the contacts again from then on.
    let fourth = Machine::new(&app).client();
    fourth.sign_in("ada", PASSWORD).await.expect("signed in");
    assert_eq!(fourth.unlock_with_session().await, Ok(Access::Unlocked));
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn an_invited_person_has_contacts_of_their_own(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (_, client, _) = start(&app).await;
    add(&client, "Grace").await;
    let enrollment = client.invite("grace").await.expect("invited");
    let other = Machine::new(&app).client();
    other.enroll(&enrollment, NEW_PASSWORD).await.expect("set");
    let session = other.sign_in("grace", NEW_PASSWORD).await;
    let session = session.expect("signed in");
    assert!(!session.is_administrator);
    assert_eq!(other.check().await, Ok(Access::New));
    let key = create_recovery_key();
    other.create_key(&key, false, None).await.expect("a key");
    other.sync().await.expect("synced");
    assert_eq!(names(&other), [""; 0]);
    add(&other, "Linus").await;
    let refused = other.list_people().await.expect_err("refused");
    assert_eq!(refused.code(), "FORBIDDEN");

    let devices = other.list_devices().await.expect("listed");
    assert!(devices.len() == 1 && devices[0].current);
    client
        .delete_person(session.user_id)
        .await
        .expect("deleted");
    assert_eq!(count(&db, "records").await, 1, "only those of ada");
    assert_eq!(other.sync().await, Err(ClientError::SignedOut));
}

/// Another device of ada, unlocked.
async fn join(app: &Router) -> (Machine, Client<Machine>) {
    let machine = Machine::new(app);
    let client = machine.client();
    client.sign_in("ada", PASSWORD).await.expect("signed in");
    client.unlock_with_session().await.expect("unlocked");
    client.sync().await.expect("synced");
    (machine, client)
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_contact_keeps_when_it_was_added_and_edited(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let (machine, phone, _) = start(&app).await;
    let added: Timestamp = "2021-03-04T05:06:07Z".parse().expect("a time");
    machine.clock.set(added);
    let (grace, revision) = add(&phone, "Grace").await;

    // One edit reaches the server at once, and the other one waits.
    let edited = added + 48.hours();
    machine.clock.set(edited);
    let change = fields(json!({ "work": "Admiral" }));
    let changed = phone.update_contact(grace, revision, change, TODAY).await;
    let changed = changed.expect("changed");
    assert_eq!((changed.added, changed.edited), (added, edited));
    let later = edited + 1.hour();
    machine.clock.set(later);
    machine.breaks.set(OFFLINE);
    let change = fields(json!({ "work": "Teacher" }));
    let changed = phone.update_contact(grace, changed.revision, change, TODAY);
    assert_eq!(changed.await.expect("kept here").edited, later);
    machine.breaks.set(None);
    phone.sync().await.expect("sent");

    let (_, laptop) = join(&app).await;
    let seen = laptop.read_contact(grace).expect("arrived");
    assert_eq!((seen.added, seen.edited), (added, later));
    let search = |wanted: &str| {
        let filters = serde_json::from_value(json!({ "lastEdited": wanted })).expect("filters");
        phone.search(&filters, TODAY, 30).expect("unlocked").len()
    };
    assert_eq!((search("pastWeek"), search("overYearAgo")), (1, 0));
    machine.clock.set(later + (24 * 400).hours());
    assert_eq!((search("pastWeek"), search("overYearAgo")), (0, 1));
    assert!(!machine.has_seen("2021-03"), "times are encrypted");
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn views_reach_other_devices_and_nobody_else(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (machine, phone, _) = start(&app).await;
    let (_, laptop) = join(&app).await;
    let view = |name: &str, label: &str| {
        let view = json!({ "name": name, "filters": { "tag": [label] } });
        serde_json::from_value(view).expect("a view")
    };
    let views = |client: &Client<Machine>| client.read_overview(TODAY).expect("unlocked").views;
    phone
        .save_view(view("Sailing", "Harbor"))
        .await
        .expect("saved");
    laptop.sync().await.expect("synced");
    assert_eq!(views(&laptop)[0].name, "Sailing");
    assert_eq!(views(&laptop)[0].filters.tag, ["Harbor"]);
    assert!(
        laptop
            .read_overview(TODAY)
            .expect("unlocked")
            .records
            .is_empty()
    );
    let dump = dump(&db).await;
    for secret in ["Sailing", "Harbor"] {
        assert!(!dump.contains(secret) && !machine.has_seen(secret));
        assert!(!dump.contains(&to_hex(secret)), "the server has {secret}");
    }

    // Both devices change it, and the person decides.
    machine.breaks.set(OFFLINE);
    phone
        .save_view(view("Boats", "Harbor"))
        .await
        .expect("kept here");
    let id = views(&laptop)[0].id;
    laptop
        .save_view(view("Ships", "Harbor"))
        .await
        .expect("saved");
    machine.breaks.set(None);
    phone.sync().await.expect("read");
    let unsent = phone.read_unsent().expect("unlocked");
    assert_eq!(unsent.conflicts.len(), 1);
    phone.settle(id, true).await.expect("settled");
    laptop.sync().await.expect("synced");
    assert_eq!(views(&laptop)[0].name, "Boats");
    laptop.delete_view(id).await.expect("deleted");
    phone.sync().await.expect("synced");
    assert!(views(&phone).is_empty());
}

const OFFLINE: Option<(usize, bool)> = Some((0, false));

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn changes_without_a_connection_are_sent_later(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (machine, phone, _) = start(&app).await;
    let (_, laptop) = join(&app).await;
    let (grace, revision) = add(&phone, "Grace").await;

    machine.breaks.set(OFFLINE);
    let large = vec![7; 300 * 1024];
    let photo = phone.save_photo("a.png", "image/png", &large).await;
    let photo = photo.expect("kept here");
    let change = fields(json!({ "work": "Admiral", "photos": [photo] }));
    let changed = phone.update_contact(grace, revision, change, TODAY).await;
    assert!(changed.expect("kept here").is_waiting);
    let unused = phone.save_attachment("b.txt", "text/plain", b"never saved");
    unused.await.expect("kept here");
    let (ada, _) = add(&phone, "Ada").await;
    let again = fields(json!({ "archived": true }));
    phone
        .update_contact(ada, 0, again, TODAY)
        .await
        .expect("changed twice");
    let (gone, _) = add(&phone, "Nobody").await;
    let archive = fields(json!({ "archived": true }));
    phone
        .update_contact(gone, 0, archive, TODAY)
        .await
        .expect("archived");
    phone.delete_contact(gone, 0).await.expect("deleted");
    assert_eq!(phone.read_unsent().expect("unlocked").count, 2);
    assert!(!machine.has_seen("Admiral") && !machine.has_seen("Nobody"));

    // The app was closed meanwhile, and opens with the keys from the secret store.
    let keys = phone.export_keys().expect("unlocked");
    let session = phone.session().expect("signed in");
    drop(phone);
    let phone = machine.client();
    phone.resume(session);
    assert_eq!(phone.unlock_with_keys(&keys).await, Ok(Access::Unlocked));
    assert_eq!(machine.files.borrow().len(), 2, "without the unused one");
    let kept = phone.read_contact(grace).expect("there");
    assert_eq!(kept.data.work.as_deref(), Some("Admiral"));
    assert_eq!(phone.read_file(photo.id).await.expect("here"), large);

    machine.breaks.set(None);
    phone.sync().await.expect("sent");
    assert_eq!(phone.read_unsent().expect("unlocked").count, 0);
    assert!(machine.waiting.borrow().is_empty());
    assert!(machine.files.borrow().is_empty(), "large files do not stay");
    assert_eq!(count(&db, "records").await, 2);
    laptop.sync().await.expect("synced");
    let seen = laptop.read_contact(grace).expect("arrived");
    assert_eq!(seen.data.work.as_deref(), Some("Admiral"));
    assert_eq!(laptop.read_file(photo.id).await.expect("sent"), large);
    assert!(laptop.read_contact(ada).expect("arrived").data.archived);
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn the_person_decides_a_conflict(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let (machine, phone, _) = start(&app).await;
    let mut contacts = Vec::new();
    for name in ["Ada", "Grace", "Linus", "Margaret"] {
        contacts.push(add(&phone, name).await);
    }
    let (_, laptop) = join(&app).await;
    let change = |work: &str| fields(json!({ "work": work }));
    let archive = || fields(json!({ "archived": true }));

    machine.breaks.set(OFFLINE);
    for (id, revision) in &contacts {
        let changed = phone.update_contact(*id, *revision, change("Phone"), TODAY);
        changed.await.expect("kept here");
    }
    for (id, revision) in &contacts[..2] {
        let changed = laptop.update_contact(*id, *revision, change("Laptop"), TODAY);
        changed.await.expect("saved");
    }
    // The same change on both sides is none, and a deleted contact is one.
    let (same, revision) = contacts[2];
    let changed = laptop.update_contact(same, revision, change("Phone"), TODAY);
    changed.await.expect("saved");
    let (deleted, revision) = contacts[3];
    let archived = laptop.update_contact(deleted, revision, archive(), TODAY);
    let archived = archived.await.expect("archived");
    let done = laptop.delete_contact(deleted, archived.revision).await;
    done.expect("deleted");

    machine.breaks.set(None);
    phone.sync().await.expect("synced");
    let unsent = phone.read_unsent().expect("unlocked");
    assert_eq!((unsent.count, unsent.conflicts.len()), (3, 3));
    for conflict in &unsent.conflicts {
        let mine = conflict.mine.as_ref().expect("changed here");
        assert_eq!(mine["work"], json!("Phone"));
        match &conflict.theirs {
            Some(theirs) => assert_eq!(theirs["work"], json!("Laptop")),
            None => assert_eq!(conflict.id, deleted),
        }
    }
    laptop.sync().await.expect("synced");
    let untouched = laptop.read_contact(contacts[0].0).expect("there");
    assert_eq!(untouched.data.work.as_deref(), Some("Laptop"));

    phone.settle(contacts[0].0, true).await.expect("mine");
    phone.settle(contacts[1].0, false).await.expect("theirs");
    phone.settle(deleted, true).await.expect("mine");
    assert_eq!(phone.read_unsent().expect("unlocked").count, 0);
    laptop.sync().await.expect("synced");
    for client in [&phone, &laptop] {
        let work = |id| client.read_contact(id).expect("there").data.work;
        assert_eq!(work(contacts[0].0).as_deref(), Some("Phone"));
        assert_eq!(work(contacts[1].0).as_deref(), Some("Laptop"));
        assert_eq!(names(client).len(), 4);
        assert!(client.read_contact(deleted).is_err(), "it has another id");
    }
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_change_survives_a_new_key_and_a_restored_server(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (machine, phone, _) = start(&app).await;
    let (grace, revision) = add(&phone, "Grace").await;
    let (_, laptop) = join(&app).await;
    let old_keys = phone.export_keys().expect("unlocked");
    let work = |work: &str| fields(json!({ "work": work }));

    machine.breaks.set(OFFLINE);
    let changed = phone.update_contact(grace, revision, work("Admiral"), TODAY);
    changed.await.expect("kept here");
    let next = create_recovery_key();
    laptop.replace_key(PASSWORD, &next).await.expect("replaced");
    machine.breaks.set(None);
    assert_eq!(phone.sync().await.err(), Some(ClientError::Locked));
    assert_eq!(phone.unlock_with_keys(&old_keys).await, Ok(Access::Locked));
    let unlocked = phone.unlock(&Secret::RecoveryKey(next)).await;
    unlocked.expect("with the new key");
    phone.sync().await.expect("sent");
    let unsent = phone.read_unsent().expect("unlocked");
    assert_eq!((unsent.count, unsent.conflicts.len()), (0, 0));
    laptop.sync().await.expect("synced");
    let seen = laptop.read_contact(grace).expect("there");
    assert_eq!(seen.data.work.as_deref(), Some("Admiral"));

    machine.breaks.set(OFFLINE);
    add(&phone, "Ada").await;
    let changed = phone.update_contact(grace, seen.revision, work("Retired"), TODAY);
    changed.await.expect("kept here");
    sqlx::raw_sql("DELETE FROM records; UPDATE histories SET id = gen_random_uuid(), revision = 0")
        .execute(&db)
        .await
        .expect("restored");
    machine.breaks.set(None);
    phone.sync().await.expect("sent");
    assert_eq!(names(&phone), ["Ada", "Grace"]);
    assert_eq!(count(&db, "records").await, 2);
}

/// Breaks the connection at every request of a replacement of the key, before or after it reached
/// the server. Another device then goes on.
#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn another_device_finishes_a_new_key(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (machine, client, recovery_key) = start(&app).await;
    let photo = client.save_photo("a.png", "image/png", b"one").await;
    let contact = json!({ "name": "Grace", "photos": [photo.expect("a photo")] });
    client.create_contact(fields(contact)).await.expect("saved");
    add(&client, "Ada").await;

    let mut current = recovery_key;
    let mut completed = false;
    for step in 0..60 {
        let arrives = step % 2 == 1;
        let next = create_recovery_key();
        machine.breaks.set(Some((step / 2, arrives)));
        let result = client.replace_key(PASSWORD, &next).await;
        completed = machine.breaks.get().is_some_and(|(left, _)| left > 0) && result.is_ok();
        machine.breaks.set(None);

        let other = Machine::new(&app).client();
        other.sign_in("ada", PASSWORD).await.expect("signed in");
        other.check().await.expect("checked");
        let old = other.unlock(&Secret::RecoveryKey(current.clone())).await;
        let new = other.unlock(&Secret::RecoveryKey(next.clone())).await;
        assert!(old.is_ok() != new.is_ok(), "step {step}: one key opens it");
        if new.is_ok() {
            current = next;
        }
        other.sync().await.expect("finished");
        assert_eq!(names(&other), ["Ada", "Grace"], "step {step}");
        assert_eq!(other.count_unreadable(), 0);
        let kids: i64 = sqlx::query_scalar(
            "SELECT count(DISTINCT kid) FROM (SELECT kid FROM records UNION SELECT kid FROM files) AS used",
        )
        .fetch_one(&db)
        .await
        .expect("counted");
        assert_eq!(kids, 1, "step {step}");
        let overview = other.read_overview(TODAY).expect("unlocked");
        let photo = overview.records[1].photo.expect("a photo");
        assert_eq!(other.read_file(photo).await.expect("opened"), b"small one");

        // The first device goes on with the key that the account has now.
        client.sign_in("ada", PASSWORD).await.expect("signed in");
        assert_eq!(client.unlock_with_session().await, Ok(Access::Unlocked));
        client.sync().await.expect("synced");
        if completed {
            break;
        }
    }
    assert!(completed, "every request was interrupted");
}

/// Copies the records and the keys of the server to other tables, or back.
async fn back_up(db: &DbPool) {
    let copy = "CREATE TABLE old_records AS TABLE records;
         CREATE TABLE old_vaults AS TABLE auth.vaults;
         CREATE TABLE old_slots AS TABLE auth.vault_slots";
    sqlx::raw_sql(copy).execute(db).await.expect("copied");
}

/// The server hands out older copies as if they were new.
async fn replay(db: &DbPool) {
    let replay = "UPDATE histories SET revision = revision + 1000;
         UPDATE records AS now SET sealed = old.sealed, kid = old.kid,
           revision = old.revision + (SELECT revision FROM histories) - 100
         FROM old_records AS old WHERE old.id = now.id AND old.user_id = now.user_id;
         UPDATE histories SET revision = (SELECT max(revision) FROM records)";
    sqlx::raw_sql(replay).execute(db).await.expect("replayed");
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn an_older_copy_of_a_contact_is_noticed(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (machine, phone, _) = start(&app).await;
    let (grace, revision) = add(&phone, "Grace").await;
    add(&phone, "Ada").await;
    back_up(&db).await;
    let work = |work: &str| fields(json!({ "work": work }));
    let changed = phone.update_contact(grace, revision, work("Admiral"), TODAY);
    changed.await.expect("saved");
    let read = |client: &Client<Machine>| client.read_contact(grace).expect("there").data.work;

    replay(&db).await;
    phone.sync().await.expect("synced");
    assert_eq!(read(&phone).as_deref(), Some("Admiral"));
    let unsent = phone.read_unsent().expect("unlocked");
    assert_eq!((unsent.count, unsent.conflicts.len()), (0, 0));
    let (_, laptop) = join(&app).await;
    assert_eq!(read(&laptop).as_deref(), Some("Admiral"));

    // The same with a server that says that it was restored, and after a restart of the device.
    let photo = phone.save_photo("a.png", "image/png", b"one").await;
    let letter = vec![7; 300_000];
    let letter = phone.save_attachment("letter.pdf", "application/pdf", &letter);
    let files = json!({
        "name": "Linus",
        "photos": [photo.expect("a photo")],
        "attachments": [letter.await.expect("a file")],
    });
    let linus = phone.create_contact(fields(files)).await.expect("saved").id;
    laptop.sync().await.expect("synced");
    let keys = phone.export_keys().expect("unlocked");
    let session = phone.session().expect("signed in");
    let restored = "TRUNCATE records, files CASCADE; INSERT INTO records SELECT * FROM old_records;
         DELETE FROM records WHERE revision > 1;
         UPDATE histories SET id = gen_random_uuid(), revision = 1";
    sqlx::raw_sql(restored)
        .execute(&db)
        .await
        .expect("restored");
    let phone = machine.client();
    phone.resume(session);
    let access = phone.unlock_with_keys(&keys).await;
    assert_eq!(access, Ok(Access::Unlocked));
    phone.sync().await.expect("synced");
    laptop.sync().await.expect("synced");
    for client in [&phone, &laptop] {
        assert_eq!(read(client).as_deref(), Some("Admiral"));
        assert_eq!(names(client), ["Ada", "Grace", "Linus"]);
        assert_eq!(client.read_unsent().expect("unlocked").count, 0);
        // The file was too large to stay on a device.
        let linus = client.read_contact(linus).expect("there").data;
        assert_eq!((linus.photos.len(), linus.attachments.len()), (1, 0));
    }
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_replaced_key_makes_nothing_new(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (_, phone, _) = start(&app).await;
    let (_, laptop) = join(&app).await;
    let (grace, _) = add(&phone, "Grace").await;
    let photo = phone.save_photo("a.png", "image/png", b"one").await;
    let contact = json!({ "name": "Ada", "photos": [photo.expect("a photo")] });
    phone.create_contact(fields(contact)).await.expect("saved");

    // Whoever found a lost device makes contacts with its key, and the server hands them out.
    let lost = Machine::new(&app).client();
    lost.sign_in("ada", PASSWORD).await.expect("signed in");
    lost.unlock_with_session().await.expect("unlocked");
    let (forged, _) = add(&lost, "Forged").await;
    let take = "CREATE TABLE forged AS SELECT * FROM records WHERE id = $1";
    let take = take.replace("$1", &format!("'{forged}'"));
    sqlx::raw_sql(sqlx::AssertSqlSafe(take))
        .execute(&db)
        .await
        .expect("kept");
    let hide = "DELETE FROM records WHERE id IN (SELECT id FROM forged);
         UPDATE histories SET revision = (SELECT max(revision) FROM records)";
    sqlx::raw_sql(hide).execute(&db).await.expect("hidden");

    let next = create_recovery_key();
    phone.replace_key(PASSWORD, &next).await.expect("replaced");
    assert_eq!(laptop.sync().await.err(), Some(ClientError::Locked));
    let unlocked = laptop.unlock(&Secret::Password(PASSWORD.to_owned())).await;
    unlocked.expect("unlocked");
    laptop.sync().await.expect("synced");

    let forge = "UPDATE histories SET revision = revision + 1;
         INSERT INTO records SELECT (r).* FROM (
           SELECT jsonb_populate_record(NULL::records, to_jsonb(f)
             || jsonb_build_object('revision', (SELECT revision FROM histories))) AS r
           FROM forged AS f) AS made";
    sqlx::raw_sql(forge).execute(&db).await.expect("forged");
    for client in [&phone, &laptop] {
        client.sync().await.expect("synced");
        assert_eq!(names(client), ["Ada", "Grace"]);
        assert!(client.read_contact(grace).is_ok());
        assert_eq!(client.count_unreadable(), 1);
    }
    // Nobody encrypted it again with the new key.
    let kids: i64 = sqlx::query_scalar("SELECT count(DISTINCT kid) FROM records")
        .fetch_one(&db)
        .await
        .expect("counted");
    assert_eq!(kids, 2);
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn an_older_key_is_noticed_after_signing_out(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (_, phone, _) = start(&app).await;
    back_up(&db).await;
    let next = create_recovery_key();
    phone.replace_key(PASSWORD, &next).await.expect("replaced");
    phone.sign_out().await.expect("signed out");

    // The server brings back the key of a lost device.
    let restored = "DELETE FROM auth.vaults; INSERT INTO auth.vaults SELECT * FROM old_vaults;
         DELETE FROM auth.vault_slots; INSERT INTO auth.vault_slots SELECT * FROM old_slots";
    sqlx::raw_sql(restored)
        .execute(&db)
        .await
        .expect("restored");
    phone.sign_in("Ada", PASSWORD).await.expect("signed in");
    let refused = phone.unlock_with_session().await;
    assert_eq!(refused.expect_err("refused").code(), "UNTRUSTED");
    sqlx::raw_sql("DELETE FROM auth.vaults")
        .execute(&db)
        .await
        .expect("deleted");
    let refused = phone.check().await;
    assert_eq!(refused.expect_err("refused").code(), "UNTRUSTED");

    // The person knows that the account was made again.
    phone.forget_epoch("ada").await.expect("forgotten");
    assert_eq!(phone.check().await, Ok(Access::New));
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_change_of_the_key_that_only_seems_stored_is_noticed(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (machine, phone, _) = start(&app).await;
    let other = machine.client();
    machine.pretends.set(true);
    let refused = phone.replace_key(PASSWORD, &create_recovery_key()).await;
    assert_eq!(refused.expect_err("refused").code(), "UNTRUSTED");

    let (second, tablet) = join(&app).await;
    second.pretends.set(true);
    let refused = tablet.add_passphrase("correct horse battery staple").await;
    assert_eq!(refused.expect_err("refused").code(), "UNTRUSTED");

    // Also after another start.
    other.sign_in("Ada", PASSWORD).await.expect("signed in");
    let refused = other.unlock_with_session().await;
    assert_eq!(refused.expect_err("refused").code(), "UNTRUSTED");
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_sign_in_is_worth_nothing_at_another_server(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let (machine, client, _) = start(&app).await;
    // A dishonest server passes on what this device sends to it.
    machine.server.set("https://rolodex.example.net");
    let refused = client.sign_in("ada", PASSWORD).await.err();
    assert_eq!(refused.expect("refused").code(), "INVALID_CREDENTIALS");
    let refused = client.change_password(PASSWORD, NEW_PASSWORD).await;
    assert!(refused.is_err());
    machine.server.set(SERVER);
    client.sign_in("ada", PASSWORD).await.expect("signed in");
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn strangers_who_guess_do_not_lock_out_a_known_device(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db).await;
    let (machine, phone, _) = start(&app).await;
    phone.sign_in("Ada", PASSWORD).await.expect("signed in");
    let token = machine.tokens.borrow().get("ada").cloned();
    assert!(token.is_some());
    phone.sign_out().await.expect("signed out");

    let stranger = Machine::new(&app).client();
    for _ in 0..5 {
        let refused = stranger.sign_in("ada", NEW_PASSWORD).await.err();
        assert_eq!(refused.expect("refused").code(), "INVALID_CREDENTIALS");
    }
    let locked = stranger.sign_in("ada", PASSWORD).await.err();
    assert_eq!(locked.expect("locked").code(), "ACCOUNT_LOCKED");
    phone.sign_in(" ADA ", PASSWORD).await.expect("signed in");
    let changed = phone.change_password(PASSWORD, NEW_PASSWORD).await;
    changed.expect("changed");
    phone.sign_in("ada", NEW_PASSWORD).await.expect("signed in");
    assert_eq!(machine.tokens.borrow().get("ada").cloned(), token);
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres; see the local checks in CLAUDE.md"]
async fn a_signed_end_of_the_key_is_not_believed(db: DbPool) {
    migrate::prepare(&db, true).await.expect("migrated");
    let app = app_on(db.clone()).await;
    let (machine, phone, _) = start(&app).await;
    add(&phone, "Grace").await;
    back_up(&db).await;
    let exported = phone.export_keys().expect("unlocked");
    let keys = Keys::import(&exported).expect("a key");
    let header = machine.meta.borrow().clone().and_then(|meta| meta.header);
    let end = keys.disable(&header.expect("a vault"), None);
    let end = end.expect("signed");

    // Whoever found a lost device ends the key, and the server shows the statement.
    let session = phone.session().expect("signed in");
    let path = "/api/auth/vault/disable";
    let request = Request {
        method: Method::Post,
        path: path.to_owned(),
        token: Some(session.token),
        kid: None,
        body: serde_json::to_vec(&end).expect("json"),
    };
    let ended = machine.send(request).await.expect("an answer");
    assert_eq!(ended.status, 204);
    assert_eq!(count(&db, "auth.vaults").await, 0);

    machine.breaks.set(OFFLINE);
    add(&phone, "Ada").await;
    machine.breaks.set(None);
    let before = dump(&db).await;
    for _ in 0..2 {
        let refused = phone.sync().await.expect_err("refused");
        assert_eq!(refused.code(), "UNTRUSTED");
    }
    assert_eq!(dump(&db).await, before, "nothing was sent");
    assert_eq!(phone.export_keys(), Ok(exported), "the key stays");

    // It goes on once the server has the key again.
    let restored = "INSERT INTO auth.vaults SELECT * FROM old_vaults;
         INSERT INTO auth.vault_slots SELECT * FROM old_slots";
    let restored = sqlx::raw_sql(restored).execute(&db).await;
    restored.expect("restored");
    phone.sync().await.expect("sent");
    assert_eq!(names(&phone), ["Ada", "Grace"]);
    assert_eq!(count(&db, "records").await, 2);

    // Only the person starts over.
    let gone = sqlx::raw_sql("DELETE FROM auth.vaults").execute(&db).await;
    gone.expect("deleted");
    phone.sign_in("ada", PASSWORD).await.expect("signed in");
    let refused = phone.unlock_with_session().await;
    assert_eq!(refused.expect_err("refused").code(), "UNTRUSTED");
    phone.forget_epoch("ada").await.expect("forgotten");
    for _ in 0..2 {
        assert_eq!(phone.check().await, Ok(Access::New), "asks once");
    }
    let next = create_recovery_key();
    phone.create_key(&next, true, None).await.expect("a key");
    add(&phone, "Linus").await;
    phone.sync().await.expect("synced");
    assert_eq!(names(&phone), ["Linus"]);
}
