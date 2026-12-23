# Data on the Server

What a Rolodex server stores, field by field, and what it can read. This page follows the schema and the code as of December 2026. Accounts, sessions and keys are in [RSAuth's page](https://github.com/atb00ker/rsauth/blob/main/docs/server-data.md). [Encryption and Sync](sync.md) describes the exchange.

Encryption is always on. An account without a key cannot store anything. Everything, files included, is in PostgreSQL.

## Encrypted End to End

| Data | Fields |
| --- | --- |
| Contact | Name, job, company, meeting place, notes, starred, phone sync, archived and when, dates, own fields, numbers, profiles, likes, dislikes, tags, relationships |
| List of photos and files | Name, type, size, preview |
| Saved view | Name and filters |
| Photos and files | The bytes |

## Readable for the Server

| Field | Why the server needs it | What it tells |
| --- | --- | --- |
| `user_id`, `id` | Finds the records of an account | How many contacts and views there are together. The server cannot tell the two apart |
| `revision`, `stored_at` | Sync, and refusing a change that is based on an earlier one | When somebody edits |
| An empty record | Other devices have to learn of a deletion | That something was deleted |
| `kid` and the size | Refuses content under a replaced key | Sizes of contacts in steps of 256 bytes. The size of a file is exact |
| `record_files` | Removes files that no contact uses | Which files belong to which record. A record with files is a contact |
| `histories` | Tells devices when the server was restored | Nothing about the contacts |

## Where End-to-End Encryption Does Not Apply

| Case | Why |
| --- | --- |
| The phone's own contacts | [Caller names](../apps/apk/README.md#caller-names) need the name and number in Android's contacts, where other apps with that permission read them. They never go to the Rolodex server |
| Assistants | An assistant and its company read the fields that the person chose in the Linux app. The server is not involved |
| An exported file | It is readable, and the person decides where it goes |
| Username and display name of the account | Needed to sign in and to administer |

## Leftovers and Copies

- There never was a readable copy on this server, so backups hold only encrypted contacts.
- An upload that no contact names is deleted after a day.
- The request log has the method, path, status and duration of each request, never a body or query.

## Differences From the Design

None found.
