# Rolodex Features

A personal contact book. The owner finds people through context, keeps private notes and chooses specific disclosures to a phone or assistant. Administrators manage accounts but cannot browse contact contents. Search, filtering, relationships and conflict decisions run against the unlocked collection.

Supported describes behavior present in the reviewed revision. Required identifies approved work that remains. Open questions are outside those commitments.

## Feature Index

| ID | Area | Outcome | Status |
| --- | --- | --- | --- |
| [F-001](#f-001-enter-an-account) | Account and privacy | Enter an account | Supported |
| [F-002](#f-002-set-up-and-unlock-private-storage) | Account and privacy | Set up and unlock private storage | Supported |
| [F-003](#f-003-replace-keys-and-end-sessions) | Account and privacy | Replace keys and end sessions | Supported |
| [F-004](#f-004-maintain-a-detailed-record) | Contacts and relationships | Maintain a detailed record | Supported |
| [F-005](#f-005-keep-photos-and-attachments) | Contacts and relationships | Keep photos and attachments | Supported |
| [F-006](#f-006-follow-typed-relationships) | Contacts and relationships | Follow typed relationships | Supported |
| [F-007](#f-007-organize-a-selection) | Contacts and relationships | Organize a selection | Supported |
| [F-008](#f-008-archive-restore-and-remove) | Contacts and relationships | Archive, restore and remove | Supported |
| [F-009](#f-009-find-a-person-by-context) | Finding and review | Find a person by context | Supported |
| [F-010](#f-010-save-reusable-filters) | Finding and review | Save reusable filters | Supported |
| [F-011](#f-011-browse-visually) | Finding and review | Browse visually | Supported |
| [F-012](#f-012-remember-recurring-dates) | Finding and review | Remember recurring dates | Supported |
| [F-013](#f-013-review-probable-errors) | Finding and review | Review probable errors | Supported |
| [F-014](#f-014-resolve-duplicates-deliberately) | Finding and review | Resolve duplicates deliberately | Supported |
| [F-015](#f-015-import-and-export) | Finding and review | Import and export | Supported |
| [F-016](#f-016-exchange-revisions) | Sync and recovery | Exchange revisions | Supported |
| [F-017](#f-017-continue-while-disconnected) | Sync and recovery | Continue while disconnected | Supported |
| [F-018](#f-018-settle-competing-records) | Sync and recovery | Settle competing records | Supported |
| [F-019](#f-019-recover-from-server-restore) | Sync and recovery | Recover from server restore | Supported |
| [F-020](#f-020-manage-local-unlock) | Device and assistant access | Manage local unlock | Supported |
| [F-021](#f-021-identify-callers-on-android) | Device and assistant access | Identify callers on Android | Supported |
| [F-022](#f-022-delegate-a-limited-lookup) | Device and assistant access | Delegate a limited lookup | Supported |
| [F-023](#f-023-review-assistant-proposals) | Device and assistant access | Review assistant proposals | Supported |
| [F-024](#f-024-reduce-key-replacement-work) | Device and assistant access | Reduce key replacement work | Required |
| [F-025](#f-025-bound-transfers-and-finish-key-transitions) | Device and assistant access | Bound transfers and finish key transitions | Required |

## Account and privacy

### F-001 Enter an account

**Supported.** Set up the first owner. Support registration off, pending approval or open. Administrators invite, approve, reset or delete people. Scope every record request to its signed-in owner and conceal foreign identifiers as missing. A remembered device marker remains specific to a server and username and cannot unlock anything.

**Acceptance.** Resetting a user password restores an authentication path but gives neither administrator nor user the encrypted contacts without another unlock method.

### F-002 Set up and unlock private storage

**Supported.** Create an account key before first storage. Encrypt contacts, views, photos and files on the client for every account. Show a recovery key once. Support password unlock unless omitted, a separate passphrase and PRF-capable security keys or passkeys. A browser reload requires unlocking. Losing all methods means losing access.

**Acceptance.** Use a passphrase on a second browser and see the same photos. An account server can observe counts, sizes and exchange timing but cannot search names or see relationships.

### F-003 Replace keys and end sessions

**Supported.** A password change ends other sessions and retains the current owner's access. Key replacement re-encrypts stored material, ends the old recovery method and locks other devices until unlocked again. Reject an unexpected missing key. A session end cannot erase information already seen.

**Acceptance.** After losing a device, end its session and replace the key. A device still using the prior key must unlock again before writing.

## Contacts and relationships

### F-004 Maintain a detailed record

**Supported.** Create a named person with multiple phone numbers, work, employer, meeting context, notes, likes and dislikes, named dates, profile links, custom fields, labels, photos and attachments. Profile links point outward without importing feeds. Open details, edit selected values, choose a photo and preserve unrelated fields. Show save feedback.

**Acceptance.** Change employer without losing phone numbers, photo order or multiline notes. A missing required name cannot produce a usable new record.

### F-005 Keep photos and attachments

**Supported.** Store file contents separately from their name, type, size and preview. Limit each photo or file to 25 MiB, each contact to 20 photos plus 20 other attachments and the encrypted record alone to 4 MiB. Retain a smaller photo preview. Supply the original when available.

**Acceptance.** A twenty-first photo is refused without discarding an existing attachment. An offline preview must not imply the full original is present.

### F-006 Follow typed relationships

**Supported.** Link to another contact by a named relationship or record an outside name without inventing a contact. Show a linked relationship at both ends and let the owner navigate. An unresolved link can outlive its target and remain reviewable.

**Acceptance.** Follow a friend link from either person. A named outside colleague has no unrelated contact attached automatically.

### F-007 Organize a selection

**Supported.** Select several people, add or remove labels and inspect the resulting records. Preserve labels outside the requested change. Allow named custom values and label choices to distinguish groups.

**Acceptance.** Apply a shared label to two contacts that already have different labels. Filtering by the shared one finds both exactly once.

### F-008 Archive, restore and remove

**Supported.** Keep archived contacts out of the active directory and upcoming birthday notices. Provide a separate archive with restoration and intentional deletion. Deletion leaves an identifier and revision for other devices. Remove the selected phone projection on archive or delete.

**Acceptance.** Archive a colleague and restore them without retyping notes. A synchronized deletion cannot leave a live directory entry on another up-to-date device.

## Finding and review

### F-009 Find a person by context

**Supported.** Search across the record, including meeting place, notes, custom values and relationship context. Require every search word to match. Accept alternatives within one field. Employer and city allow substrings, other categorical choices match whole values. Offer starred, phone sync, photo presence, upcoming dates and birthday month. Recent windows cover 7, 30 and 365 days. Combine different filters by intersection and count each person at most once per facet. Offer sorting and date filters for creation and editing including recent changes. Device timestamps are for organization only.

**Acceptance.** Searching a café name and applying a work label returns colleagues met there. Editing a person's note updates recent edits without changing the creation date.

### F-010 Save reusable filters

**Supported.** Save a named combination as a view, apply it to current contacts, rename or remove it. Preserve distinct names and filter sets. Sync views with the same privacy as contacts.

**Acceptance.** A newly added matching contact appears on reuse. Deleting a view leaves contacts intact.

### F-011 Browse visually

**Supported.** Offer a list, cards, details and bounded relationships overview for the filtered set. Group the map around the owner with up to five principal groups and overflow and page through larger sets. Show up to eight surrounding links in the detail graph. Support narrow screens, phone tabs, keyboard shortcuts, light and dark themes.

**Acceptance.** Filter then switch from list to relationships. Unrelated records stay excluded and a crowded map remains navigable.

### F-012 Remember recurring dates

**Supported.** Recur yearly for labels containing birthday or anniversary. Use February 28 for February 29 in ordinary years. Other dates occur once. Limit the window to 366 days. Show upcoming events over the requested window. Announce birthdays above the list separately from other anniversaries. Exclude future birth years and archived people.

**Acceptance.** A zero-day birthday window includes two people born today in earlier years and excludes a wedding anniversary on the same date.

### F-013 Review probable errors

**Supported.** Flag inconsistent label spellings, questionable email values, impossible birthdays, missing relationship targets and phone sync without usable numbers. Offer applicable corrections for review. Leave ambiguous facts for the owner.

**Acceptance.** A future birthday is questioned without treating every future named date as an error. A missing target is never guessed from a similar name.

### F-014 Resolve duplicates deliberately

**Supported.** Show likely pairs and the matching reasons including common email or telephone number. Preview, choose values and merge only after a decision. Retain the first identity, move retained details and relationships and resolve references to the removed record.

**Acceptance.** Two people sharing a number can stay separate. Confirming a real duplicate keeps the selected facts and linked context.

### F-015 Import and export

**Supported.** Preview phone, Google or Outlook vCards, CSV by heading and Rolodex JSON. Show warnings before confirmation. Limit each import to 1000 contacts and 256 MiB. Export the collection or archived selection as readable JSON. Re-import as new records with internal references remapped. Protect the exported copy separately.

**Acceptance.** Cancel a warned import and see no change. A round trip of linked contacts keeps imported links within the new set.

## Sync and recovery

### F-016 Exchange revisions

**Supported.** Read changes oldest first in pages after a cursor. Upload files before the record naming them. Atomically accept up to 1000 writes with expected revisions, zero for creation. Recheck session and key at completion. Bound uploads to two per account and eight globally. Reject excess as UPLOAD_BUSY (429) and retry later. Default account storage is 2048 MB. Clear unreferenced uploads after one day.

**Acceptance.** One stale revision prevents a partial batch. Signing out before an upload completes prevents it becoming an authorized write.

### F-017 Continue while disconnected

**Supported.** Work from a local encrypted copy in an open page or installed client. Persist unsent encrypted changes and their files across restart. Sign-in, key, session and user changes and fetching missing media require connectivity. Check whether unacknowledged writes committed before retrying. Show unsent count before sign-out removes the local copy and pending work.

**Acceptance.** Edit offline, reopen and reconnect. Exactly one change is applied. Confirming sign-out before reconnecting intentionally loses that pending edit.

### F-018 Settle competing records

**Supported.** Treat identical versions as resolved. Otherwise compare mine and theirs field by field in Review and wait for a human decision, never a timestamp. Keeping a contact deleted remotely creates a new record without missing file content.

**Acceptance.** Two people using the same account change one field offline. Reconnection displays both values without overwriting either before review.

### F-019 Recover from server restore

**Supported.** When a cursor is unknown reread the complete collection. Resend locally retained contacts and available files the restored server lacks. Keep available photo copies when originals are gone and drop unrecoverable references. Do not promise recovery of unseen data.

**Acceptance.** Restore an older database. A device with newer local material can repopulate it but cannot reconstruct an absent attachment from its filename.

## Device and assistant access

### F-020 Manage local unlock

**Supported.** Linux can stay unlocked through the session password store. Locking, including configured idle locking, forgets the key. Disable persistence or use no password store to require sign-in on start. Installed Android and Linux WebViews do not provide security key unlock. Use HTTPS with trusted certificates including Android user CAs, with a Linux loopback exception. Android 13+ discards the key on lock or close and asks for fingerprint or screen lock when reopened. Without persistence or screen lock, sign in on each start. Android excludes app backups and hides recent-app content. Sign-out clears stored access and the local book.

**Acceptance.** Lock Linux manually before handing it over. Reopening needs an unlock. An unlocked desktop password store may expose retained access to other local programs.

### F-021 Identify callers on Android

**Supported.** Opt in per contact. Request contacts permission on first selection. Write only name, numbers and a smaller first photo without camera metadata into an unsynchronized Rolodex account. Calling, messaging and other contact readers can see those fields. Never read or change unrelated entries. Apply edits from other devices after opening and unlocking the phone app. Remove projections on opt-out, archive, deletion or sign-out.

**Acceptance.** Deny permission and keep using the book. Enable it for one person and verify caller identification without exposing notes or Google synchronization.

### F-022 Delegate a limited lookup

**Supported.** Run `rolodex mcp` on Linux with the application open and unlocked. Keep sharing choices on this computer and forget them on sign-out. Choose up to 25 contacts and specific fields for the local MCP process. Search only shared fields, returning name, ID and revision. Lookup returns permitted values. Never disclose notes, relationships, photos or files. An external assistant may retain shared data.

**Acceptance.** A match in a private note alone returns nothing. A person outside the selection cannot be fetched by identity.

### F-023 Review assistant proposals

**Supported.** Allow validated suggestions through the local assistant interface. Compare them with the current record in Review. Save only a change the owner explicitly uses. Keep potential gallery or online enrichment separate from verified facts.

**Acceptance.** An assistant suggests a job title. Dismissing it leaves the contact unchanged. Accepting it updates the chosen value through normal encrypted sync.

### F-024 Reduce key replacement work

**Required.** Give each encrypted file a separate key retained in its encrypted metadata. Account-key replacement should update the small records without downloading and re-uploading unchanged originals.

**Acceptance.** Rotate an account with large attachments and open them again without rewriting their content.

### F-025 Bound transfers and finish key transitions

**Required.** Limit outstanding downloads and imported material, keep private file permissions and complete the retirement of old keys even with inconsistent records. Surface material that could not be migrated.

**Acceptance.** Heavy downloads by one account leave another usable. Reject oversized imports before applying records and preserve owner-only local permissions. A single stale record cannot silently extend trust in an obsolete key.

## Open Questions

Server-readable contacts remain an owner-gated proposal. Existing encryption is mandatory. Automatic photo matching, online enrichment, a general-purpose graph and full design parity remain unverified. An owner must still judge the usefulness of the bounded map and native-device behavior.
