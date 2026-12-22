# Rolodex Web

The browser interface runs on the trusted device that holds the vault key: a computer, or a phone with the [Android app](../apk/README.md). The Python client talks to your self-hosted vault over HTTPS, or over HTTP on loopback for local development. Use the browser interface on the same machine as the Python client.

## Build and Open

From the repository root, after [setting up the client](../client/README.md):

```sh
pnpm install
pnpm --filter @rolodex/web build
python -m pip install ./apps/client
rolodex-web --dist apps/web/dist
```

Open the printed loopback address and enter the local unlock code from the terminal. The code is generated each time the server starts. Lock the browser when you finish and stop the process when you no longer need it. The UI session expires after eight hours or when you restart the process.

The local service sends decrypted contact details to the browser on loopback. Treat the local user account, browser, and its extensions as part of the trust boundary. Do not put the loopback service behind a reverse proxy. Use the separate vault API for remote encrypted storage.

## Contact Tools

- Filters and search use the same Python client as the command line. Move between List, Cards and Relationships without losing the active filters.
- Each filter takes several values and matches any of them. Different filters narrow the list together.
- The archive has its own search. Restore a contact there, or delete it forever after a confirmation. Every change checks the original revision before replacing data.
- Select several contacts to label, export or archive them, or to turn on phone sync. Changes save one contact at a time and stop at the first failure.
- Import previews a UTF-8 JSON, CSV or vCard file before writing. Exports include private plaintext and require confirmation. Store downloads privately. See the [client service guide](../client/SERVICES.md) for the supported import formats and limits.
- Duplicate review suggests matches and shows what a merge adds and keeps. Merging fills in the first contact, moves links that pointed at the other one, and archives the other one.
- Phone selection updates the contact preference. The [CardDAV client](../../docs/phone.md) publishes opted-in contacts and the phone syncs on its own schedule.
- The [local MCP integration](../client/MCP.md) handles scoped assistant lookups and owner-reviewed proposals. To review a proposal in the browser, start `rolodex-web` with the same contact and field allowlists as MCP. In Review, open Suggestions, paste or drop the proposal, compare the current and suggested values, then use or dismiss them. The browser has no connected assistant or Immich session.

Theme, accent, columns, sorting and the pairs you marked as different people stay in this browser. They hold no contact details, only record IDs. Press `?` for the keyboard shortcuts.

## Develop

`pnpm --filter @rolodex/web dev` serves the app on port 4000 without the local service, so use a build with `rolodex-web` to work with real data. `pnpm test` runs the browser tests against a build and a stand-in for the service.

The colors and sizes in `src/styles/tokens.css` follow the approved design. Each style file is a cascade layer, and `phone.css` holds the phone layout. `phone.ts` talks to the Android app around the page. The app bundles its fonts and loads nothing from another host.
