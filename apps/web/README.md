# Rolodex Web

The web app that the server delivers. It downloads encrypted contacts, opens them in the browser with the code of [`packages/client`](../../packages/client/src/lib.rs), and does everything else there too: search, links, duplicates, import and export.

## What the Browser Keeps

- The key and the open contacts are only in memory. Locking, reloading or closing the tab forgets them.
- An encrypted copy of the contacts is in IndexedDB, so that the next visit only asks for changes. Signing out deletes it.
- The session belongs to one tab and ends with it.
- In an [installed app](../../packages/native/README.md) the secret store of the system holds the session and the key.
- Theme, accent, columns, sorting and the pairs marked as different people stay in this browser. They hold no contact details, only ids.

[Encryption and sync](../../docs/sync.md) has the rest, including why a page is only as trustworthy as its server.

## Contact Tools

- Move between List, Cards and Relationships without losing the active filters. Each filter takes several values and matches any of them, and different filters narrow the list together. The list can also start with the contacts that were added last. Filters can be saved as a view, which then stands next to them on every device.
- The archive has its own search. Restore a contact there, or delete it forever after a confirmation.
- Select several contacts to label, export or archive them, or to choose them for the phone.
- Import previews a JSON, CSV or vCard file before writing. Exports are not encrypted and need a confirmation.
- Duplicate review shows what a merge adds and keeps. Merging fills in the first contact, moves links that pointed at the other one, and archives the other one.
- Birthdays are announced over the list, three days before unless Settings say otherwise. Only an open and unlocked Rolodex can do that, because the server does not know them.
- Review also finds probable mistakes: Phone Sync without a number, an email address that cannot be one, a birthday in the future, a link to a deleted contact, and a label that most contacts spell differently. The last two are put right with one button.
- Review also takes a suggestion from [an assistant](../dap/README.md#assistant) as JSON and compares it with the contact. Nothing changes until you use it.
- Press `?` for the keyboard shortcuts.

## Develop

`make dev` builds the WebAssembly and serves the app on port 4000 with the API behind it. Run `make wasm` after a change in `packages/{client,contracts,domain,wasm}`.

`make test-web` runs the browser tests against a real server on a database of its own, with security keys from Chrome's virtual authenticator.

The colors and sizes in `src/styles/tokens.css` follow the approved design. Each style file is a cascade layer, and `phone.css` holds the phone layout. The app bundles its fonts and loads nothing from another host.
