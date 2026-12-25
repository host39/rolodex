# ADR-002: Accounts and End-to-End Encryption on Every Device

## Status

Accepted

## Context

Rolodex always encrypted contacts, but in one Python client with one key file and one token that had to be copied to each device by hand. There was no page to open from another computer, no way to replace the key and only one owner. The phone needed a Python runtime inside its app, and caller names went through a CardDAV server that could read them.

## Decision

- **Accounts and keys come from [RSAuth](https://github.com/atb00ker/rsauth).** It brings sign-in with OPAQUE, sessions, the key vault and the encryption of records and files. Rolodex writes no cryptography.
- **Encryption is always on.** Contacts are about other people, and the server needs none of their details for anything it does. An account without a key cannot store anything. This leaves out a second path that would have to be built and tested, and the question of what is encrypted.
- **One client in Rust.** `packages/domain` has the rules for contacts and `packages/client` what a device does. A rule exists once.
- **Installed apps are the same page in a Tauri shell.** The page brings its WebAssembly and its encrypted storage with it, and the shell adds only what a browser lacks: requests to a chosen server, the secret store of the system, and files. A second user interface or a second storage would have to repeat what the first one proved.
- **The server keeps files in PostgreSQL**, encrypted, so one backup has everything and a contact and its files change together.
- **Revisions decide, never clocks.** A write names the revision that it replaces. When another device was faster, the person sees both versions and chooses. A change made without a connection waits on the device, encrypted, and goes through the same check.
- **No second layer on the server.** Its disk is expected to be encrypted. Another encryption of what is encrypted already would add keys to keep and protect nothing new. Only the display names of accounts are sealed, which RSAuth does.

- **Devices check the server.** A review looked at a server that somebody took over, alone or together with the finder of a lost device whose key was replaced. [Sync](../sync.md#who-can-read-what) says what devices notice and what they cannot.

| Finding of the Review | Severity | Now |
| --- | --- | --- |
| After signing out, a server could bring back an earlier key, and new contacts were encrypted for whoever had it | High | The device remembers the newest key by the typed user name |
| A server could say that it stored a new key or removed a way to unlock, and go on with the earlier ones | High | After its own change, the device only accepts the version that follows |
| What a replaced key encrypted was still opened, and even encrypted again with the new key | Medium | Refused once everything has the new key |
| A server could give an older copy of a contact a new revision | Medium | Edits are numbered inside the encryption, and the newer one goes back |
| After a backup was restored, contacts that only devices still had were dropped | Low | They are sent again |
| Whoever had the key could sign its end, and a device then offered to start over with a new key | Medium | The device stops and asks, because Rolodex never ends encryption |

## Consequences

- Whoever loses every way to unlock loses the contacts. The recovery key is shown before the first contact can be stored.
- The server cannot search, find duplicates or remind anybody. Devices do that, and a device downloads all contacts once.
- Ids, sizes, times and the number of contacts stay visible to the server. [Sync](../sync.md#who-can-read-what) has the full list.
- The web app has to be trusted like the server that delivers it.
