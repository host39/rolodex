# Rolodex Architecture

## Clients and domain

Serve a web app alongside Linux and Android shells. The contact domain validates and projects unlocked records, saved views, relationships, filters, import and duplicate decisions. Native shells add device storage, local trust controls and platform integrations. Client-side presentation reads the same domain rules across entry points.

## Sealed synchronization

Authenticate with RSAuth and keep unlock state separate from account sign-in. Hold keys and decrypted data on authorized clients only. Encrypt contact and view data, thumbnails, files and the offline change queue at rest. The server persists opaque versioned records and separate media under each owner. Batch expected revisions atomically and carry deletions in the stream. A stale cursor after server restore prompts a fresh read and reuse of available local files. When changes diverge, compare them locally and retain both candidates until the owner decides.

## Device projections

The phone writes a per-contact opt-in projection of name, numbers and a photo to a dedicated local contact account. Remove it on logout, archival, deletion or opt-out. Linux local MCP works only from an open unlocked app and uses an explicit saved contact and field selection. Treat its output as disclosed data. Proposals enter user review and use normal encrypted synchronization if approved. Both clients keep persistent unlock optional and discard local session and book material on sign-out.
