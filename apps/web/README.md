# Rolodex Web

The browser interface runs on the trusted computer that holds the vault key. The Python client talks to your self-hosted vault over HTTPS, or over HTTP on loopback for local development. Use the browser interface on the same machine as the Python client.

## Build and open

From the repository root, after [setting up the client](../client/README.md):

```sh
npm --prefix apps/web ci
npm --prefix apps/web run build
python -m pip install ./apps/client
rolodex-web --dist apps/web/dist
```

Open the printed loopback address and enter the local unlock code from the terminal. The code is generated each time the server starts. Lock the browser when you finish and stop the process when you no longer need it. The UI session expires after eight hours or when you restart the process.

The local service sends decrypted contact details to the browser on loopback. Treat the local user account, browser, and its extensions as part of the trust boundary. Do not put the loopback service behind a reverse proxy. Use the separate vault API for remote encrypted storage.

## Contact tools

- Filters and search use the same Python client as the command line. Move between List, Cards and Relationships without losing the active search.
- The archive has its own search and restore actions. Updates check the original revision before replacing data.
- Import previews a UTF-8 JSON, CSV or vCard file before writing. Exports include private plaintext and require confirmation. Store downloads privately. See the [client service guide](../client/SERVICES.md) for the supported import formats and limits.
- Duplicate review suggests matches and shows proposed changes. Archived and phone-selected state require their own review.
- Phone selection updates the contact preference. The [CardDAV client](../../docs/phone.md) publishes opted-in contacts and the phone syncs on its own schedule.
- The [local MCP integration](../client/MCP.md) handles scoped assistant lookups and owner-reviewed proposals. To review a proposal in the browser, start `rolodex-web` with the same contact and field allowlists as MCP. In Review, paste or open the proposal, check the existing and suggested values, then explicitly apply. The browser has no connected assistant or Immich session.

The design references stay in the GitHub issue and its dedicated branch. The app bundles the design fonts and uses local styles without a font CDN.
