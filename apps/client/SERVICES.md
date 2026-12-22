# Contact Filters, Transfer and Review

The trusted Python client runs these operations locally after decryption. Keep plaintext previews, search terms and exports off shared machines and out of logs. All changes to a vault go through the encrypted client.

## Filter Contacts

`client.search("library", filters={"starred": True, "tag": "Work"})` finds active contacts matching both filters and the usual text search. Add `archived=True` for the archive. Omit a filter to remove that constraint. Text comparisons ignore case. A text filter also takes a list and matches any of its values. Results leave out the contents of photos and attachments. `client.get(id)` reads the full record.

| Filter | Accepted value | Match |
| --- | --- | --- |
| `starred`, `phone_sync`, `hasPhoto` | Boolean | Missing flags and empty photos count as false |
| `upcoming` | Boolean | At least one upcoming date, or none for false |
| `met`, `tag`, `relationship` | Text | Exact meeting place, label or outgoing relationship type |
| `employer`, `city` | Text | Substring of the employer or the City custom field |
| `hasCustom` | Text | A custom field with this label exists |
| `birthdayMonth` | Integer from 1 to 12 | A date with “birthday” in its label falls in that month |

`upcoming_dates(data, days=90)` returns date and label pairs sorted by date. Use the same window in `client.search(..., upcoming_days=90)`. The default includes today through 30 days ahead, using the trusted machine's local date. Windows range from 1 through 366 days. Dates labeled with “birthday” or “anniversary” recur yearly from the recorded date onward. February 29 falls on February 28 in ordinary years. Other dates occur once. Stored dates never change.

`facets(records)` counts the meeting places, labels, relationship types, employers, cities and custom fields in use. `connect(records)` in `relations.py` lists each contact's links from both sides, including those stored on the other contact.

## Import and Export

Preview a local UTF-8 file first. `preview_import(text)` checks the whole batch and returns its format, count, names, warnings and digest. Show these to the owner. After explicit approval, call `apply_import(client, text, digest, confirmed=True)` with exactly that file. The digest detects changed input. The calling interface is responsible for obtaining confirmation. Importing the same file twice creates two sets of contacts.

Each import creates new IDs and leaves existing records untouched. Phone sync starts off for every imported contact. Rolodex JSON preserves archive and star settings. The client creates contacts before restoring internal links so two contacts can point to each other. The service saves one record at a time. If a connection or revision check fails, review the number of confirmed saves, look for missing links and check for duplicate contacts before importing anything else. A lost response can leave an additional saved record.

`export_json(records, confirmed=True)` returns **unencrypted JSON** containing all supplied contact details, including notes, original photos and attachments. Obtain approval before exporting. Store files privately. To export a few contacts, `select(client, ids)` picks them and turns links to anyone else into names. To preserve links, include every contact referenced by ID, including archived targets. The client rejects incomplete sets. The file carries the original IDs for remapping within the file. It contains no service credentials, keys or revision history.

### Supported Files

Each batch allows up to 1,000 contacts and 16 MiB of contact data. Standard record limits also apply.

- **Rolodex JSON** accepts up to 16 MiB. Use an object such as `{"contacts":[{"name":"Jo","starred":true}]}`. Each contact follows the [client schema](README.md) with an optional unique canonical UUID in `id`. Referenced IDs must be present in the file. Unknown fields, duplicate JSON keys, self-links and unresolved references fail preview.
- **CSV** accepts up to 2 MiB, comma separators, quoted values, and a header row with up to 100 columns. Use Name, Full Name, Display Name, or given and family name columns. Other recognized headings include Phone, Mobile Phone, Home Phone, Business Phone, Email, Company, Organization, Job Title, City, Birthday and Where Met. Numbered headings such as Phone 1 - Value and E-mail 1 - Value are recognized. Each row must match the header width.
- **vCard** accepts up to 2 MiB of UTF-8 version 3.0 or 4.0 cards with FN, including folded lines. Supported optional properties are TEL (plain numbers or simple tel URIs), EMAIL, TITLE, ORG (first component) and BDAY. Encoded values on supported fields, incomplete dates, extensions and complex parameters are outside this subset.

CSV and vCard keep distinct phone numbers and the first nonempty value of each other supported field. Use YYYY-MM-DD or YYYYMMDD birthdays. Email and city are stored in custom fields. Unsupported columns and properties, including notes, images and remote resources, are ignored. No URLs are fetched. Keep original files if they contain additional information.

## Duplicate Review

`duplicates(records)` suggests up to 100 active pairs using matching names, phone digits (minimum seven) or Email custom fields. It compares each entry with the first match per value and limits the local index to 100,000 values. Shared numbers and names can match different people. Review both records.

`merge_plan(primary, secondary)` returns proposed changes and a list of conflicts. It combines distinct list entries and missing fields, keeps the primary's values on conflict, and skips links between the pair. Neither archive nor phone selection is copied. Review any phone numbers or photos that would reach an already selected phone contact. Show the owner the proposed changes before applying a revision-checked update to the primary. The plan never saves anything.

`merge(client, primary, secondary, confirmed=True)` applies the plan to the two records the owner reviewed. It updates the primary, points other contacts' links at it and archives the secondary, one revision-checked save at a time. After a failure, plan and merge again to finish the rest.
