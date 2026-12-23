//! The rules, tested the way a client uses them.

use std::collections::HashMap;

use jiff::civil::{Date, date};
use jiff::{SignedDuration, Timestamp, ToSpan};
use rolodex_domain::{
    Book, Changes, Contact, ContactError, Entry, Filters, Item, Link, MergePlan, Question,
    Selection, Shared, StoredFile, View, Write, answer, birthdays, caller_name, connect,
    duplicates, export_contact, facets, fixes, merge, parse_import, plan_merge, read_proposal,
    select, upcoming_dates,
};
use serde_json::{Value, json};
use uuid::Uuid;

const TODAY: Date = date(2025, 6, 15);
/// Noon of that day.
const NOW: Timestamp = Timestamp::constant(1_749_988_800, 0);

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

fn fields(value: Value) -> Changes {
    serde_json::from_value(value).expect("an object")
}

fn contact(value: Value) -> Contact {
    serde_json::from_value(value).expect("a contact")
}

fn alice() -> Value {
    json!({
        "name": "Alice",
        "numbers": ["+1 202 555 0101"],
        "work": "Designer",
        "employer": "Example Ltd",
        "met": "Station Café",
        "notes": "Ask about\nthe garden",
        "phone_sync": true,
        "dates": { "Birthday": "1980-02-29" },
        "custom": { "City": "Oslo", "Gift Ideas": "Puzzle" },
        "tags": ["Work"],
        "relationships": [{ "type": "Friend", "name": "Dee" }],
        "photos": [{ "id": id(90), "name": "a.jpg", "mime": "image/jpeg", "size": 3, "preview": id(91) }],
        "attachments": [{ "id": id(92), "name": "memo.txt", "mime": "text/plain", "size": 5 }],
    })
}

fn store(book: &mut Book, writes: impl IntoIterator<Item = Write>) {
    for write in writes {
        match write.item {
            Some(item) => book.insert(
                write.id,
                Entry {
                    revision: write.revision + 1,
                    times: book.times(write.id, NOW),
                    item,
                },
            ),
            None => book.remove(write.id),
        }
    }
}

fn to_contact(write: &Write) -> &Contact {
    match &write.item {
        Some(Item::Contact(contact)) => contact,
        other => panic!("not a contact: {other:?}"),
    }
}

fn book(contacts: impl IntoIterator<Item = Value>) -> Book {
    let mut book = Book::default();
    for (index, value) in contacts.into_iter().enumerate() {
        let write = book
            .create(id(index as u128 + 1), fields(value))
            .expect("a valid contact");
        store(&mut book, [write]);
    }
    book
}

fn find(book: &Book, filters: Value) -> Vec<String> {
    let filters: Filters = serde_json::from_value(filters).expect("filters");
    let found = book.search(&filters, NOW, TODAY, 30).expect("a search");
    found
        .iter()
        .map(|(_, entry)| entry.contact.name.clone())
        .collect()
}

#[test]
fn upcoming_dates_come_back_every_year() {
    let today = date(2024, 12, 20);
    let person = contact(json!({ "name": "A", "dates": {
        "Birthday": "1990-01-03",
        "Work anniversary": "2020-12-20",
        "Meeting": "2025-01-19",
        "Old Meeting": "2010-01-01",
        "Later": "2025-01-20",
        "Future birthday": "2026-01-11",
    }}));
    let found = upcoming_dates(&person, today, 30).expect("dates");
    let found: Vec<_> = found
        .iter()
        .map(|item| (item.label.as_str(), item.date, item.years))
        .collect();
    assert_eq!(
        found,
        [
            ("Work anniversary", date(2024, 12, 20), 4),
            ("Birthday", date(2025, 1, 3), 35),
            ("Meeting", date(2025, 1, 19), 0),
        ]
    );
    assert!(upcoming_dates(&person, today, 0).is_err());
    assert!(upcoming_dates(&person, today, 367).is_err());

    let leap = contact(json!({ "name": "A", "dates": { "birthday": "1980-02-29" } }));
    for (today, expected) in [
        (date(2025, 2, 20), date(2025, 2, 28)),
        (date(2024, 2, 20), date(2024, 2, 29)),
    ] {
        assert_eq!(
            upcoming_dates(&leap, today, 30).expect("dates")[0].date,
            expected
        );
    }
}

#[test]
fn filters_narrow_together() {
    let mut everything = alice();
    everything["starred"] = json!(true);
    let mut book = book([everything, json!({ "name": "Other" })]);
    let filters = json!({
        "starred": true, "met": ["station café"], "tag": ["work", "none"], "employer": ["example"],
        "relationship": ["friend"], "phone_sync": true, "hasPhoto": true, "city": ["osl"],
        "hasBirthday": true, "birthdayMonth": 2, "lastEdited": "pastWeek", "hasCustom": ["gift ideas"],
    });
    assert_eq!(find(&book, filters.clone()), ["Alice"]);
    for (key, value) in filters.as_object().expect("filters") {
        if key == "lastEdited" {
            assert_eq!(find(&book, json!({ key: value })).len(), 2);
            continue;
        }
        assert_eq!(find(&book, json!({ key: value })), ["Alice"], "{key}");
    }
    assert_eq!(
        find(
            &book,
            json!({ "starred": false, "phone_sync": false, "hasPhoto": false, "hasBirthday": false })
        ),
        ["Other"]
    );
    assert!(find(&book, json!({ "starred": true, "tag": ["Other"] })).is_empty());

    let archived = book
        .update(id(1), 1, fields(json!({ "archived": true })), TODAY)
        .expect("archived");
    store(&mut book, [archived]);
    assert!(find(&book, filters.clone()).is_empty());
    let mut with_archive = filters;
    with_archive["archived"] = json!(true);
    assert_eq!(find(&book, with_archive), ["Alice"]);

    for refused in [
        json!({ "tag": [" "] }),
        json!({ "birthdayMonth": 13 }),
        json!({ "q": "x".repeat(513) }),
    ] {
        let filters: Filters = serde_json::from_value(refused).expect("filters");
        assert!(book.search(&filters, NOW, TODAY, 30).is_err());
    }
    assert!(serde_json::from_value::<Filters>(json!({ "other": true })).is_err());
}

#[test]
fn last_edited_looks_back_from_now() {
    let mut book = book([json!({ "name": "Ada" })]);
    let mut entry = book.item(id(1)).expect("there").clone();
    let mut find_after = |days: i64| {
        entry.times.edited = NOW - SignedDuration::from_hours(24 * days);
        book.insert(id(1), entry.clone());
        ["pastWeek", "pastMonth", "pastYear", "overYearAgo"]
            .map(|wanted| find(&book, json!({ "lastEdited": wanted })).len())
    };
    // A clock that is ahead counts as just now.
    assert_eq!(find_after(-1), [1, 1, 1, 0]);
    assert_eq!(find_after(7), [1, 1, 1, 0]);
    assert_eq!(find_after(8), [0, 1, 1, 0]);
    assert_eq!(find_after(300), [0, 0, 1, 0]);
    assert_eq!(find_after(366), [0, 0, 0, 1]);
}

#[test]
fn mistakes_are_found_and_most_put_right() {
    let lost = Link::to("Friend", id(9));
    let mut book = book([
        json!({ "name": "Ada", "tags": ["Work", "Home"], "phone_sync": true }),
        json!({ "name": "Bo", "tags": ["work", "Work "], "custom": { "E-Mail": "bo at example" } }),
        json!({ "name": "Cy", "tags": ["Work"], "dates": { "Birthday": "2999-01-01" } }),
        json!({
            "name": "Di", "phone_sync": true, "numbers": ["5550100"],
            "custom": { "Email": "di@example.org; d@mail.example.org" },
            "dates": { "Birthday": "1990-01-01", "Visit": "2999-01-01" },
        }),
    ]);
    let mut di = book.item(id(4)).expect("there").clone();
    let Item::Contact(contact) = &mut di.item else {
        panic!("not a contact");
    };
    contact.relationships = vec![lost, Link::named("Boss", "Eve")];
    book.insert(id(4), di);

    let found = fixes(&book, TODAY);
    let short: Vec<_> = found
        .iter()
        .map(|fix| (fix.id, fix.found.as_str(), fix.changes.is_some()))
        .collect();
    let expected = [
        (id(1), "", false),
        (id(2), "bo at example", false),
        (id(2), "work, Work ", true),
        (id(3), "2999-01-01", false),
        (id(4), "Friend", true),
    ];
    assert_eq!(short, expected);
    for fix in found {
        if let Some(changes) = fix.changes {
            let write = book.update(fix.id, 1, changes, TODAY).expect("fixed");
            store(&mut book, [write]);
        }
    }
    assert_eq!(book.get(id(2)).expect("Bo").contact.tags, ["Work"]);
    let links = &book.get(id(4)).expect("Di").contact.relationships;
    assert_eq!(links, &[Link::named("Boss", "Eve")]);
    assert_eq!(fixes(&book, TODAY).len(), 3);
}

#[test]
fn views_have_one_name_and_one_set_of_filters() {
    let view = |name: &str, filters: Value| View {
        name: name.to_owned(),
        filters: serde_json::from_value(filters).expect("filters"),
    };
    let work = json!({ "tag": ["Work"] });
    let mut book = book([json!({ "name": "Ada" })]);
    let write = book.save_view(id(50), view("Work", work.clone()));
    store(&mut book, [write.expect("a view")]);
    let write = book.save_view(id(51), view("At Home", json!({ "tag": ["Home"] })));
    store(&mut book, [write.expect("a view")]);
    let names = |book: &Book| {
        let views = book.views().into_iter();
        views
            .map(|(id, view)| (id, view.name.clone()))
            .collect::<Vec<_>>()
    };
    let both = [(id(51), "At Home".to_owned()), (id(50), "Work".to_owned())];
    assert_eq!(names(&book), both);

    // Views are no contacts.
    assert_eq!(find(&book, json!({})), ["Ada"]);
    assert_eq!(book.get(id(50)).err(), Some(ContactError::Missing));
    assert_eq!(book.delete_view(id(1)).err(), Some(ContactError::Missing));

    let renamed = book.save_view(id(52), view("Office", work.clone()));
    assert_eq!(renamed.expect("the same view").id, id(50));
    let replaced = book.save_view(id(52), view(" work ", json!({ "starred": true })));
    let replaced = replaced.expect("the same view");
    assert_eq!((replaced.id, replaced.revision), (id(50), 1));

    for (name, filters) in [
        ("", work.clone()),
        ("Everyone", json!({})),
        ("Gone", json!({ "archived": true })),
        ("Broken", json!({ "birthdayMonth": 13 })),
    ] {
        assert!(
            book.save_view(id(52), view(name, filters)).is_err(),
            "{name}"
        );
    }
    let gone = book.delete_view(id(50)).expect("deleted");
    store(&mut book, [gone]);
    assert_eq!(names(&book), both[..1]);
}

#[test]
fn birthdays_are_announced_some_days_before() {
    let born = |name: &str, day: &str| json!({ "name": name, "dates": { "Birthday": day } });
    let mut gone = born("Gone", "1990-06-15");
    gone["archived"] = json!(true);
    let book = book([
        born("Cy", "1990-06-18"),
        born("Ada", "1815-06-15"),
        born("Bo", "1990-06-15"),
        born("Late", "1990-06-14"),
        born("Future", "2025-06-16"),
        json!({ "name": "Wed", "dates": { "Anniversary": "2010-06-15" } }),
        gone,
    ]);
    let names = |today: Date, days: u32| {
        let found = birthdays(&book, today, days).into_iter();
        found.map(|birthday| birthday.name).collect::<Vec<_>>()
    };
    assert_eq!(names(TODAY, 0), ["Ada", "Bo"]);
    assert_eq!(names(TODAY, 2), ["Ada", "Bo"]);
    assert_eq!(names(TODAY, 3), ["Ada", "Bo", "Cy"]);
    assert_eq!(birthdays(&book, TODAY, 3)[2].date, date(2025, 6, 18));
}

#[test]
fn upcoming_looks_as_far_as_asked() {
    let soon = TODAY.saturating_add(40.days());
    let book = book([
        json!({ "name": "Event", "dates": { "Meeting": soon } }),
        json!({ "name": "Nobody" }),
    ]);
    assert!(find(&book, json!({ "upcoming": true })).is_empty());
    assert_eq!(find(&book, json!({ "upcoming": false })).len(), 2);
    let filters: Filters = serde_json::from_value(json!({ "upcoming": true })).expect("filters");
    assert_eq!(
        book.search(&filters, NOW, TODAY, 90).expect("found").len(),
        1
    );
}

#[test]
fn search_looks_everywhere() {
    let book = book([alice(), json!({ "name": "straße" })]);
    for query in [
        "ALICE oslo",
        "2025550101",
        "café",
        "1980-02",
        "memo.txt",
        "dee friend",
        "garden",
        "",
    ] {
        assert!(
            find(&book, json!({ "q": query })).contains(&"Alice".to_owned()),
            "{query}"
        );
    }
    assert_eq!(find(&book, json!({ "q": "STRASSE" })), ["straße"]);
    assert!(find(&book, json!({ "q": "alice nowhere" })).is_empty());
}

#[test]
fn facets_count_each_contact_once() {
    let book = book([
        json!({ "name": "A", "tags": ["Work", "work "], "custom": { "city": "Oslo" } }),
        json!({ "name": "B", "tags": ["WORK", "Art"] }),
    ]);
    let found = facets(book.contacts().map(|(_, entry)| entry.contact));
    let tags: Vec<_> = found
        .tag
        .iter()
        .map(|facet| (facet.value.as_str(), facet.count))
        .collect();
    assert_eq!(tags, [("Work", 2), ("Art", 1)]);
    assert_eq!(found.city[0].value, "Oslo");
}

#[test]
fn refuses_contacts_that_are_not_valid() {
    let book = book([]);
    let file =
        |mime: &str, size: u64| json!([{ "id": id(1), "name": "a", "mime": mime, "size": size }]);
    for refused in [
        json!({}),
        json!({ "name": " " }),
        json!({ "name": "A\u{0}" }),
        json!({ "name": "A\u{202E}B" }),
        json!({ "name": "A\nB" }),
        json!({ "name": "A", "other": 1 }),
        json!({ "name": "A", "starred": 1 }),
        json!({ "name": "A", "dates": { "Birthday": "1980-02-30" } }),
        json!({ "name": "A", "numbers": ["call me"] }),
        json!({ "name": "A", "numbers": ["()"] }),
        json!({ "name": "A", "profiles": ["http://example.org"] }),
        json!({ "name": "A", "profiles": ["https://me:secret@example.org"] }),
        json!({ "name": "A", "relationships": [{ "type": "friend" }] }),
        json!({ "name": "A", "relationships": [{ "type": "friend", "id": id(7) }] }),
        json!({ "name": "A", "relationships": [{ "type": "friend", "id": id(5) }] }),
        json!({ "name": "A", "tags": vec!["x"; 101] }),
        json!({ "name": "A", "photos": file("image/gif", 5) }),
        json!({ "name": "A", "attachments": file("text/plain", 0) }),
        json!({ "name": "A", "attachments": file("nothing", 5) }),
        json!({ "name": "A", "attachments": [{ "id": id(1), "name": "../a", "mime": "a/b", "size": 5 }] }),
    ] {
        assert!(
            book.create(id(5), fields(refused.clone())).is_err(),
            "{refused}"
        );
    }
    for accepted in ["👩‍👩‍👧 Family", "می‌خواهم", "O'Brien"] {
        assert!(
            book.create(id(5), fields(json!({ "name": accepted })))
                .is_ok()
        );
    }
}

#[test]
fn updates_check_the_revision_and_keep_the_rest() {
    let mut book = book([alice(), json!({ "name": "Bo" })]);
    let change = |value: Value| book.update(id(1), 1, fields(value), TODAY);
    assert_eq!(
        book.update(id(1), 2, fields(json!({ "name": "B" })), TODAY),
        Err(ContactError::Stale)
    );
    assert_eq!(
        book.update(id(9), 1, fields(json!({ "name": "B" })), TODAY),
        Err(ContactError::Missing)
    );
    assert!(change(json!({})).is_err());
    assert!(change(json!({ "name": null })).is_err());
    assert!(change(json!({ "relationships": [{ "type": "x", "id": id(1) }] })).is_err());
    let saved =
        change(json!({ "notes": null, "relationships": [{ "type": "Friend", "id": id(2) }] }))
            .expect("saved");
    let saved = to_contact(&saved);
    assert_eq!(
        (&saved.notes, saved.met.as_deref()),
        (&None, Some("Station Café"))
    );

    assert!(book.delete(id(1), 1).is_err());
    let archived = change(json!({ "archived": true })).expect("archived");
    let date = |write: &Write| to_contact(write).archived_on;
    assert_eq!(date(&archived), Some(TODAY));
    store(&mut book, [archived]);
    let restored = book
        .update(id(1), 2, fields(json!({ "archived": false })), TODAY)
        .expect("restored");
    assert_eq!(date(&restored), None);
    assert_eq!(book.delete(id(1), 2).expect("deleted").item, None);
}

#[test]
fn a_link_can_outlive_its_contact() {
    let mut book = book([
        json!({ "name": "Ana" }),
        json!({ "name": "Bo", "relationships": [{ "type": "Friend", "id": id(1) }] }),
    ]);
    book.remove(id(1));
    assert!(
        book.update(id(2), 1, fields(json!({ "notes": "Hi" })), TODAY)
            .is_ok()
    );
    assert_eq!(
        connect(book.contacts())[&id(2)][0].name,
        "Unavailable Contact"
    );
}

#[test]
fn relationships_show_on_both_sides() {
    let mut book = book([
        json!({ "name": "Ana", "relationships": [{ "type": "Parent", "name": "Kim" }] }),
        json!({ "name": "Bo", "relationships": [
            { "type": "Parent", "id": id(1) }, { "type": "Landlord", "id": id(1) },
        ] }),
    ]);
    let links = connect(book.contacts());
    let shown = |links: &[rolodex_domain::Connection]| -> Vec<(String, String)> {
        links
            .iter()
            .map(|link| (link.kind.clone(), link.label.clone()))
            .collect()
    };
    let pair = |kind: &str, label: &str| (kind.to_owned(), label.to_owned());
    assert_eq!(
        shown(&links[&id(1)]),
        [
            pair("Parent", "Child of Kim"),
            pair("Child", "Parent of Bo"),
            pair("Landlord of Bo", "Landlord of Bo"),
        ]
    );
    assert_eq!(
        shown(&links[&id(2)]),
        [
            pair("Parent", "Child of Ana"),
            pair("Landlord", "Landlord: Ana")
        ]
    );
    // Stored on both, shown once.
    let both = book
        .update(
            id(1),
            1,
            fields(json!({ "relationships": [{ "type": "child", "id": id(2) }] })),
            TODAY,
        )
        .expect("saved");
    store(&mut book, [both]);
    assert_eq!(connect(book.contacts())[&id(1)].len(), 2);
}

fn pair_to_merge() -> Book {
    book([
        json!({
            "name": "Alice", "numbers": ["+1 202 555 0101"],
            "custom": { "Email": "one@example.org" }, "tags": ["Friends"],
        }),
        json!({
            "name": "Al", "numbers": ["+12025550101"], "met": "Here",
            "custom": { "Email": "ONE@example.org", "City": "Berlin" },
            "tags": ["Friends", "Work"], "phone_sync": true,
            "relationships": [{ "type": "friend", "id": id(1) }],
            "photos": [{ "id": id(90), "name": "a.jpg", "mime": "image/jpeg", "size": 3 }],
        }),
        json!({ "name": "Cy", "relationships": [
            { "type": "friend", "id": id(1) }, { "type": "friend", "id": id(2) },
        ] }),
        json!({ "name": "alice", "archived": true }),
    ])
}

#[test]
fn duplicates_name_their_reasons() {
    let found = duplicates(&pair_to_merge());
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].left, found[0].right), (id(1), id(2)));
    assert_eq!(found[0].reasons, ["Same Email", "Same Phone Number"]);
}

#[test]
fn merging_moves_everything_to_the_first() {
    let mut book = pair_to_merge();
    let MergePlan { merged, conflicts } = plan_merge(&book, id(1), id(2)).expect("a plan");
    assert_eq!(conflicts, ["name", "custom.Email"]);
    assert_eq!(merged.met.as_deref(), Some("Here"));
    assert_eq!(merged.tags, ["Friends", "Work"]);
    assert_eq!(merged.numbers.len(), 1);
    assert_eq!(merged.custom["City"], "Berlin");
    assert!(!merged.phone_sync && merged.relationships.is_empty());
    for refused in [(id(1), id(1)), (id(1), id(4))] {
        assert!(plan_merge(&book, refused.0, refused.1).is_err());
    }

    assert_eq!(
        merge(&book, (id(1), 1), (id(2), 7), TODAY),
        Err(ContactError::Stale)
    );
    let writes = merge(&book, (id(1), 1), (id(2), 1), TODAY).expect("merged");
    assert_eq!(writes.len(), 3);
    store(&mut book, writes);
    let friends = &book.get(id(3)).expect("Cy").contact.relationships;
    assert_eq!(friends, &[Link::to("friend", id(1))]);
    let second = book.get(id(2)).expect("Al").contact;
    assert_eq!((second.archived, second.archived_on), (true, Some(TODAY)));
    // Both keep the photo until one of them is deleted.
    assert_eq!(
        book.get(id(1)).expect("Alice").contact.photos,
        second.photos
    );
}

fn new_ids(first: u128) -> impl FnMut() -> Uuid {
    let mut next = first;
    move || {
        next += 1;
        id(next)
    }
}

fn import(text: &str) -> Result<rolodex_domain::Import, ContactError> {
    parse_import(text, &mut new_ids(1000))
}

fn export(book: &Book, selection: &Selection, contents: &HashMap<Uuid, Vec<u8>>) -> String {
    let entries: Vec<String> = select(book, selection)
        .expect("a selection")
        .iter()
        .map(|(id, contact)| export_contact(*id, contact, contents).expect("an entry"))
        .collect();
    format!("{{\"contacts\":[{}]}}", entries.join(","))
}

#[test]
fn an_export_comes_back_as_new_contacts() {
    let mut first = alice();
    first["starred"] = json!(true);
    first["relationships"] = json!([]);
    let mut book = book([
        first,
        json!({ "name": "Bo", "relationships": [{ "type": "friend", "id": id(1) }] }),
    ]);
    let mutual = book
        .update(
            id(1),
            1,
            fields(json!({ "relationships": [{ "type": "friend", "id": id(2) }] })),
            TODAY,
        )
        .expect("saved");
    store(&mut book, [mutual]);
    let contents = HashMap::from([(id(90), b"jpg".to_vec()), (id(92), b"hello".to_vec())]);
    let text = export(&book, &Selection::All, &contents);

    let mut read = import(&text).expect("an import");
    assert_eq!(read.preview().names, ["Alice", "Bo"]);
    assert_eq!(read.preview().format, "JSON");
    assert_eq!(read.preview().warnings.len(), 1);
    let files = read.take_files();
    assert_eq!(
        files
            .iter()
            .map(|file| (file.is_photo, file.content.as_slice()))
            .collect::<Vec<_>>(),
        [(true, &b"jpg"[..]), (false, &b"hello"[..])]
    );
    let writes = read.into_writes(&HashMap::from([(files[0].id, id(7))]));
    let [one, two] = &writes[..] else {
        panic!("two contacts")
    };
    let (first, second) = (to_contact(one), to_contact(two));
    assert!(first.starred && !first.phone_sync);
    assert_eq!(first.relationships, [Link::to("friend", two.id)]);
    assert_eq!(second.relationships, [Link::to("friend", one.id)]);
    assert_eq!(
        first.photos,
        [StoredFile {
            id: files[0].id,
            name: "a.jpg".to_owned(),
            mime: "image/jpeg".to_owned(),
            size: 3,
            preview: Some(id(7)),
        }]
    );
    assert!(book.get(one.id).is_err() && book.get(two.id).is_err());

    // Without Alice in the file, Bo's friend is a name.
    let alone = export(&book, &Selection::Ids(vec![id(2)]), &contents);
    let writes = import(&alone)
        .expect("an import")
        .into_writes(&HashMap::new());
    let friends = &to_contact(&writes[0]).relationships;
    assert_eq!(friends, &[Link::named("friend", "Alice")]);
    assert!(select(&book, &Selection::Archived).is_err());
    assert!(
        export_contact(
            id(1),
            book.get(id(1)).expect("Alice").contact,
            &HashMap::new()
        )
        .is_err()
    );
}

#[test]
fn reads_csv() {
    let text = "\u{feff}Given Name,Family Name,E-mail 1 - Value,Phone 1 - Value,Company,Title,Home City,Birthday,Where Met,Notes,phone_sync\r\n\
        Sam,Brown,sam@example.org,+12025550111,\"Books, Inc.\",Manager,Leeds,20000115,Library,Private,true\r\n";
    let read = import(text).expect("an import");
    assert_eq!((read.preview().format, read.preview().count), ("CSV", 1));
    assert_eq!(read.preview().warnings.len(), 1);
    assert_eq!(
        to_contact(&read.into_writes(&HashMap::new())[0]),
        &contact(json!({
            "name": "Sam Brown", "numbers": ["+12025550111"], "dates": { "Birthday": "2000-01-15" },
            "custom": { "Email": "sam@example.org", "City": "Leeds" }, "met": "Library",
            "employer": "Books, Inc.", "work": "Manager",
        }))
    );
}

#[test]
fn reads_vcards() {
    let text = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Park\\, Jo\r\n an\r\n\
        item1.TEL;VALUE=uri:tel:+12025550111\r\nEMAIL:jo@example.org\r\n\
        ORG:Library;Department\r\nTITLE:Manager\r\nBDAY:2000-01-15\r\n\
        PHOTO:https://invalid.example.org/image.jpg\r\nNOTE:Private\r\nEND:VCARD\r\n\
        BEGIN:VCARD\nVERSION:3.0\nFN:Leo\nEND:VCARD\n";
    let read = import(text).expect("an import");
    assert_eq!(read.preview().names, ["Park, Joan", "Leo"]);
    assert_eq!(
        to_contact(&read.into_writes(&HashMap::new())[0]),
        &contact(json!({
            "name": "Park, Joan", "numbers": ["+12025550111"], "dates": { "Birthday": "2000-01-15" },
            "custom": { "Email": "jo@example.org" }, "employer": "Library", "work": "Manager",
        }))
    );
}

#[test]
fn refuses_files_that_are_not_valid() {
    let stranger =
        json!({ "contacts": [{ "name": "A", "relationships": [{ "type": "x", "id": id(5) }] }] });
    let myself = json!({ "contacts": [{ "id": id(5), "name": "A", "relationships": [{ "type": "x", "id": id(5) }] }] });
    let twice = json!({ "contacts": [{ "id": id(5), "name": "A" }, { "id": id(5), "name": "B" }] });
    let damaged = json!({ "contacts": [{ "name": "A", "attachments": [{ "name": "a", "mime": "a/b", "data": "?" }] }] });
    for text in [
        "",
        "{}",
        "{\"contacts\":[]}",
        "{\"contacts\":[{\"name\":\"A\",\"name\":\"B\"}]}",
        "{\"contacts\":[{\"name\":\"Ok\"},{\"name\":\"Bad\",\"extra\":1}]}",
        "{\"contacts\":[{\"name\":\"A\",\"starred\":\"yes\"}]}",
        &stranger.to_string(),
        &myself.to_string(),
        &twice.to_string(),
        &damaged.to_string(),
        "BEGIN:VCARD\nVERSION:2.1\nFN:Max\nEND:VCARD",
        "BEGIN:VCARD\nVERSION:3.0\nFN:Max",
        "BEGIN:VCARD\nVERSION:4.0\nFN;ENCODING=B:QQ==\nEND:VCARD",
        "Name,Email\nMax",
        "Name\nMax\nBad,extra",
        "Name\n\"Broken",
        "Email\nx@example.org",
        &format!("Name\n{}", "X\n".repeat(1001)),
        &format!("Name\n{}", "X".repeat(2 * 1024 * 1024)),
    ] {
        assert!(import(text).is_err(), "{}", &text[..text.len().min(60)]);
    }
}

#[test]
fn the_phone_gets_only_who_calls() {
    let photo = json!({ "id": id(7), "name": "a.jpg", "mime": "image/jpeg", "size": 3 });
    let mut chosen = alice();
    chosen["photos"] = json!([photo]);
    let person = contact(chosen.clone());
    let sent = serde_json::to_value(caller_name(&person)).unwrap();
    let expected = json!({ "name": "Alice", "numbers": ["+1 202 555 0101"], "photo": photo });
    assert_eq!(sent, expected);

    for change in [json!({ "phone_sync": false }), json!({ "archived": true })] {
        let mut other = chosen.clone();
        for (field, value) in change.as_object().unwrap() {
            other[field] = value.clone();
        }
        assert_eq!(caller_name(&contact(other)), None);
    }
}

#[test]
fn an_assistant_sees_only_what_is_shared() {
    let mut book = Book::default();
    let bob = json!({ "name": "Bob", "work": "Designer" });
    let mut alice = alice();
    for field in ["photos", "attachments"] {
        alice.as_object_mut().unwrap().remove(field);
    }
    for (number, person) in [(1, alice), (2, bob)] {
        let write = book.create(id(number), fields(person)).unwrap();
        store(&mut book, [write]);
    }
    let shared = |contacts: &[u128], fields: &[&str]| Shared {
        contacts: contacts.iter().copied().map(id).collect(),
        fields: fields.iter().map(ToString::to_string).collect(),
    };
    let ask = |book: &Book, shared: &Shared, question: Value| {
        let question: Question = serde_json::from_value(question).unwrap();
        answer(book, shared, &question, TODAY)
    };
    let search = |query: &str| json!({ "tool": "search", "arguments": { "query": query } });
    let lookup = |number| json!({ "tool": "lookup", "arguments": { "id": id(number) } });
    let propose = |changes: Value| {
        let arguments = json!({ "id": id(1), "revision": 1, "changes": changes });
        json!({ "tool": "propose", "arguments": arguments })
    };
    let nobody = json!({ "matches": [] });

    let some = shared(&[1], &["name", "work", "custom"]);
    let found = ask(&book, &some, search("")).unwrap();
    let expected = json!({ "matches": [{ "id": id(1), "revision": 1, "name": "Alice" }] });
    assert_eq!(found, expected);
    assert_eq!(
        ask(&book, &some, search("oslo designer")).unwrap(),
        expected
    );
    // Neither an answer nor a match tells about what is not shared.
    for hidden in ["garden", "Station", "Dee", "0101", "Bob"] {
        assert_eq!(ask(&book, &some, search(hidden)).unwrap(), nobody);
    }
    let found = ask(&book, &some, lookup(1)).unwrap();
    let custom = json!({ "City": "Oslo", "Gift Ideas": "Puzzle" });
    let expected = json!({ "name": "Alice", "work": "Designer", "custom": custom });
    assert_eq!(found["fields"], expected);
    let missing = Err(ContactError::Missing);
    assert_eq!(ask(&book, &some, lookup(2)), missing);
    assert_eq!(ask(&book, &Shared::default(), lookup(1)), missing);
    for field in ["notes", "relationships", "photos", "attachments", "starred"] {
        assert!(ask(&book, &shared(&[1], &[field]), lookup(1)).is_err());
    }

    // A suggestion changes nothing, and the review accepts it.
    let suggestion = ask(&book, &some, propose(json!({ "work": "Painter" }))).unwrap();
    assert!(read_proposal(&suggestion.to_string()).is_ok());
    assert_eq!(book.get(id(1)).unwrap().revision, 1);
    assert!(ask(&book, &some, propose(json!({ "employer": "Example" }))).is_err());
    assert!(ask(&book, &some, propose(json!({ "name": "" }))).is_err());

    let archived = fields(json!({ "archived": true }));
    let write = book.update(id(1), 1, archived, TODAY).unwrap();
    store(&mut book, [write]);
    assert_eq!(ask(&book, &some, lookup(1)), missing);
    assert_eq!(ask(&book, &some, search("")).unwrap(), nobody);
}
