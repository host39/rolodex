# Encryption and Sync

How a device keeps contacts and exchanges them with the server. [ADR-002](adr/002-end-to-end-encryption.md) has the reasons, [`packages/contracts`](../packages/contracts/src/records.rs) the exact shapes, and [`packages/client`](../packages/client/src/lib.rs) is what every device runs.

## Who Can Read What

Contacts, saved views, photos and files are encrypted on the device before they leave it, for every account and without a switch. The formats and the cryptography come from [RSAuth](https://github.com/atb00ker/rsauth/blob/main/docs/integration.md). Rolodex has none of its own.

| Where | What is there |
| --- | --- |
| Memory of an unlocked device | The key and the open contacts |
| Secret store of the system, only for an installed app | The key and the session. [Android](../apps/apk/README.md#what-stays-on-the-phone) asks for a fingerprint or the screen lock each time, [Linux](../apps/dca/README.md#what-stays-on-the-computer) forgets the key when Rolodex locks |
| Storage of the device | Encrypted contacts and views, small copies of photos, their ids, revisions and sizes, and the user name. After signing out, only which key the account had and a token that names the device at the next sign-in |
| The phone's own contacts | Name, numbers and one photo of the people with Phone Sync on, for [caller names](../apps/apk/README.md#caller-names) |
| An assistant, and the company behind it | The fields and contacts that the person chose in the [Linux app](../apps/dca/README.md#assistant). Never notes, relationships, photos or files |
| Server | Encrypted contacts, views and files, their ids, revisions, sizes and times, which files belong to which contact, and the account: user name, sessions, and the key locked by each way to unlock |

The server cannot see a name, a number, a file name, a tag, a search or who is linked to whom. It cannot tell a view from a contact, but it can count both together and guess from sizes and times. It cannot read or change contacts.

A device does not believe everything that the server says.

| The server | The device |
| --- | --- |
| Has an older key for the account than before, or none | Stops, also after signing out and in again. It remembers this by the name that the person types. It sends nothing, and signing in again asks the person. They can go on when they know why, for example after the account was made again |
| Shows a signed statement that the key ended | Stops in the same way. Whoever has the key can sign that, but Rolodex never does |
| Passes a sign-in on to the person's real server | Signs in for the address that it sends requests to, so the real server refuses |
| Says that it stored a new key or a changed way to unlock, and did not | Stops in the same way |
| Has an older copy of a contact | Keeps its own and sends it again. Every edit is numbered inside the encryption |
| Has something that a replaced key encrypted, after everything got the new key | Does not open it |

A server that is not honest can still delete contacts or hide changes, bring back a deleted contact, and give older copies or keys to a device that never saw the newer ones. While a new key is on its way to everything, what the old key encrypted still counts.

**A page is only as trustworthy as the server that delivers it.** Whoever controls the server can change the web app so that it gives away the key at the next unlock. Installed apps do not have this limit.

## Keys

A new account makes its key before it can store anything. The key can be unlocked in these ways.

- **Password.** Signing in also unlocks. The server never gets the password, but someone who takes over the server can try to guess it, so use a strong one. This way can be left out.
- **Recovery key.** It is shown once. Without any way to unlock, nobody can open the contacts again.
- **Passphrase**, separate from the password.
- **Security keys and passkeys** that support the PRF extension.

Replacing the key encrypts everything again and locks every other device until it is unlocked again. Ending a session signs a device out, but a device that was unlocked may have kept what it saw. Replace the key when one is lost.

A device that signed in before keeps a token for its server and user name, also after signing out. Strangers who guess the password then lock out themselves, but not this device. The token opens nothing.

An administrator can approve, reset or delete an account. After a reset of the password, the contacts need one of the other ways to unlock.

## Records

| Request | Result |
| --- | --- |
| `GET /api/v1/records?cursor=` | What changed after the cursor, oldest first, in pages. Without a cursor, everything |
| `POST /api/v1/records` | Stores up to 1000 writes, all of them or none. Each names the revision that it replaces, `0` for a new one. A `null` body deletes |
| `PUT /api/v1/files/{id}` | Stores an encrypted photo or file, before the contact that names it. `X-Key-Id` says which key encrypted it |
| `GET /api/v1/files/{id}` | The encrypted file |
| `GET /api/v1/outdated?after=` | Some of what an earlier key encrypted, for a device to encrypt again |

Every request needs a session. A write looks at the session and the key again once its body has arrived, so a device that was signed out meanwhile stores nothing. An account only ever reaches its own records, and another id answers `404`. Signing in, sessions, keys and people are the routes of RSAuth under `/api/auth` and `/api/admin`.

These answers have a meaning for a device.

| Code | What the device does |
| --- | --- |
| `RECORD_CHANGED` | Reads the changes. Where both devices changed the same contact, it waits for the person. Nothing is overwritten |
| `CURSOR_UNKNOWN` | Reads everything again, because the server was restored from a backup, and sends the contacts that the server lost |
| `ENCRYPTION_KEY_REPLACED` | Asks to unlock with the new key |

A record is a contact, or a view, which is a name with filters. What it is stands inside the encryption.

## Without a Connection

Everything works from the encrypted copy on the device, in an installed app and in an open page. A browser still needs the server to load the page. Only signing in, a photo or file that is not on the device, and changes to keys, sessions and people need the server.

A change that cannot reach the server is encrypted and kept on the device. It waits together with its files, survives a restart, and goes out at the next exchange. After a write without an answer, the device first looks whether the server stored it.

Another device may have changed the same contact in the meantime. If both sides hold the same, nothing happens. Otherwise the contact is listed under **Review**, field by field, and the person decides. No clock decides, and nothing is overwritten before that. When a contact was added and last edited comes from the clocks of the devices. It is encrypted with the contact, and only for sorting and filters.

- A contact that another device deleted and the person keeps becomes a new contact. Its files that are not on this device are gone.
- When a restored server lost files, the device sends the ones that it has, which are small copies of photos most of the time. The others leave their contacts.
- Signing out deletes the copy with everything that waits, so the app says how many changes would be lost.

## Limits

| What | Limit |
| --- | --- |
| Photo or file | 25 MiB |
| Files of a contact | 20 photos and 20 other files |
| Encrypted contact without its files | 4 MiB |
| Import | 1000 contacts and 256 MiB at once |
| Storage of an account | `ACCOUNT_STORAGE_MB`, 2048 by default |
| Upload that no contact names | Deleted after a day |

The server accepts up to two concurrent uploads per account and eight across all accounts.
An upload that cannot reserve capacity gets `429` with `UPLOAD_BUSY`. Retry after an active upload
finishes.

A deleted contact leaves its id and revision on the server, so that other devices hear of it.

## Speed

Measured with 5,000 made-up contacts in Chrome's engine on a small cloud machine. The list takes 30 ms and a search through all text up to 58 ms. The first sign-in on a new browser takes 3.1 s including the password, and a later unlock 2.1 s. The web app downloads 631 KB of WebAssembly once.
