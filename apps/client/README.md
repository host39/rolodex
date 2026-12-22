# Trusted Rolodex Client

Run on a trusted POSIX machine with Python 3.11 or later. From this directory, install and test in a virtual environment.

```sh
python3 -m venv .venv
. .venv/bin/activate
python -m pip install .
python -m unittest discover -s tests
```

Set `ROLODEX_URL` to the service origin (HTTPS, or HTTP on loopback) and load the owner's `ROLODEX_TOKEN` into the environment from a secret manager. For a new vault, run `rolodex init` once. Keep the 32-byte key in a private directory at `~/.config/rolodex/key` or set `ROLODEX_KEY_FILE`. Back it up securely away from the service. Restore the same key with mode 0600 on another trusted machine. Losing the key makes the records unreadable. Replacing a token does not replace the encryption key.

## Create and Edit

Run `rolodex create` with a JSON object on standard input. Only `name` is required. Treat input files, shell history and output as private. The example uses synthetic data.

```sh
rolodex create <<'JSON'
{
  "name": "Max",
  "numbers": ["+1 202 555 0101"],
  "work": "Designer",
  "employer": "Example",
  "met": "West library",
  "dates": {"birthday": "1980-02-29"},
  "likes": ["Coffee"],
  "dislikes": ["Tea"],
  "notes": "Ask about the garden",
  "profiles": ["https://example.org/max"],
  "tags": ["Neighbors"],
  "custom": {"gift": "Puzzle"},
  "relationships": [{"type": "friend", "name": "Dee"}],
  "attachments": [{"name": "memo.txt", "mime": "text/plain", "data": "YWJj"}],
  "phone_sync": false
}
JSON
```

Save the returned ID and revision. Use `rolodex show ID` to read the full record. Pass changed fields to `rolodex update ID REVISION` on standard input. Supplied lists and objects replace that field completely. Use JSON `null` to remove a known optional field. On conflict, review the latest record before reapplying changes. After a connection failure verify whether a write succeeded before retrying.

Use `{"type":"spouse","id":"…"}` with an existing record UUID in place of the ellipsis to link a contact. Links are directional. Use `rolodex links ID` to resolve names and follow IDs with `show`. New links require an existing target. Links already on the contact stay as they are when their target is gone. Links to missing records are marked as missing. Named external contacts need no record. Profile URLs are never fetched.

Use `photos` with the same fields as attachments and standard base64. Original JPEG, PNG and WebP photos up to 40 megapixels are preserved. Attachments are opaque and should be treated as untrusted. The limit is 10 photos, 10 attachments and 16 MiB total after base64, JSON and encryption. Other collections allow 100 entries.

## Privacy Boundary

The local client encrypts UTF-8 JSON using AES-256-GCM. The binary envelope contains the ASCII marker RDX1, a random 12-byte nonce, ciphertext and a 16-byte authentication tag. Associated data concatenates RDX1, the canonical ASCII UUID and the unsigned 8-byte big-endian revision. The service sees IDs, revisions, record sizes, timing and access patterns. A malicious service can omit records or replay complete older versions. Protect the owner token and trust the client machine with all plaintext. A reserved encrypted record verifies the local key before new records can be created in the vault. Phone selection defaults to off.

## Search, Archive and Restore

Run `rolodex search` for the alphabetical active list or `rolodex search "west library"` to narrow it. Every case-insensitive word must occur somewhere in the record. Search includes meeting place, tags, compact numbers, custom labels and values, dates, relationship types, linked IDs, outward names and filenames. Use `links` to see linked contacts by name. File contents are excluded.

Use `rolodex archive ID REVISION`, then `rolodex search --archived "west"` for the archive. Restore with `rolodex restore ID NEW_REVISION`. This changes only the archive flag and the `archived_on` date. Delete an archived contact for good with `rolodex delete ID REVISION`. This cannot be undone. Direct access by ID still works. Archived contacts remain encrypted on the service.

The client decrypts and searches locally. The service lists every ID with its revision, and the client reads only the records that changed since its last search in the same process. Neither queries nor a plaintext index go to the service. Changes during a search may appear on the next one.

See the [phone sync guide](../../docs/phone.md) for the optional CardDAV projection.

See the [MCP guide](MCP.md) to grant a local host access to selected contacts and review proposed changes.
