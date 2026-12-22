# Recognize Selected Callers on Android

Use a **dedicated, private Radicale address book** and DAVx⁵. The trusted client decrypts contacts locally. Only explicitly selected, active people with numbers get cards. Each vCard contains an opaque identifier, the name, all numbers and at most one photo. The client picks the photo with the largest short side, corrects orientation and sends a fresh JPEG up to 720 pixels per side without the original metadata. Notes, relationships, employer, links, custom fields, tags and attachments stay out of the book.

**Privacy boundary.** Radicale and the phone can read these cards. The vault's end-to-end encryption ends at the client. Secure the server storage, device and backups. Disable cloud contacts uploads and automatic contact sharing. Review which apps have Contacts permission. No Google account or Google sync service is required.

## Set Up Once

1. Install the Rolodex Python client on the trusted computer and configure the vault as usual. Keep the vault key and token off the phone and the CardDAV server.
2. On your own authenticated Radicale server behind HTTPS, create a dedicated account and an empty address book. Copy its full collection URL. Use an account limited to this book. Do not reuse the vault token. TLS certificates must be trusted. Redirects are rejected. Plain HTTP works only on explicit loopback IPs for local testing.
3. In Bash, load credentials from your secret manager or use a hidden prompt. Replace the example URL and user. Keep these variables out of shell history, scripts and version control.

   ```bash
   export ROLODEX_CARDDAV_URL=https://contacts.example.org/owner/phone/
   export ROLODEX_CARDDAV_USER=owner
   read -rs -p "CardDAV password " ROLODEX_CARDDAV_PASSWORD
   echo
   export ROLODEX_CARDDAV_PASSWORD
   ```

4. On Android, install DAVx⁵ from F-Droid. Add an account using the server base URL and CardDAV credentials. Grant contact access, refresh address books, select only this book and enable read-only sync. Enable this account in the Contacts app and grant Contacts access to the dialer and messaging app.

## Sync and Verify

Set `phone_sync` to `true` for one test contact. Keep a second test contact unselected. Use the latest revision for updates.

```bash
printf '%s\n' '{"phone_sync":true}' | rolodex update "$id" "$revision"
rolodex-phone
```

Run `rolodex-phone` after changes, then request sync in DAVx⁵ or wait for its next interval. The command runs once and reports counts. Check the native contact, place a test call and send a message from the selected number. Verify the name and available photo, the absence of private fields and the absence of the unselected contact in this account. Caller photo presentation depends on the device and apps.

Setting `phone_sync` to `false`, archiving, deleting or clearing all numbers removes the managed card on the next successful sync. Restoring a still-selected person adds it back. Confirm removal in Contacts after DAVx⁵ sync. Previous call history, cached messages and backups may remain. To disconnect, deselect contacts and finish both sync steps before removing the account or credentials.

## Recovery

Keep one writer and back up `${XDG_STATE_HOME:-~/.local/state}/rolodex/phone.sqlite` privately. It stores opaque identifiers and fingerprints bound to the vault, key, server URL and account. Never reuse it for another book. If lost, restore the state before syncing. A contact deleted from the vault loses its card. When the vault returns no contacts at all, every card stays.

After an interruption, run the command again. Completed changes persist. Matching cards are left alone. Conflicts return a nonzero status and protect changed or unrecognized cards against replacement or removal. Check the dedicated book, preserve any independent edits elsewhere, resolve the conflicting card manually and rerun both sync steps. A failed sync can leave stale phone entries until resolved.
