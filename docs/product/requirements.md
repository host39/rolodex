## The product

Rolodex is a private contact and relationship manager for one person. It should remember what a phone address book cannot: how the user knows someone, the people they are connected to, and the details that make a relationship easier to maintain. The full record lives on the self-hosted, encrypted service; the phone gets only what it needs for recognizing selected callers.

## Build and find a record

- Record a person's name, numbers, work and employer, where the user met them, important dates, interests, dislikes, notes, profile links, photos and relevant attachments. Allow user-defined fields, such as gift ideas, and tags. Store links to social profiles without copying their feeds.
- Connect records to show real relationships, such as spouses or friends, including connections to people beyond the user's immediate circle. Make the list and contact detail useful first. A graph or organization-chart-like view is optional and should only ship if it makes relationships easier to understand.
- Find a person by a detail the user remembers, not just by name. Search by meeting place, tag, relationship or other useful contact fields. Archive records out of everyday search and browsing while allowing the user to find them in the archive and restore them.

### Additional project details

- Record names, phone numbers, employment and work, where you met, notes, likes/dislikes, birthdays and other dates, high-quality photos, attachments, profile links (not social-feed contents), custom fields such as gift ideas, and tags. Represent relationships such as spouse or friend, including outward links beyond direct contacts.
- Offer a friends/phone-book-style list and powerful search over places met, tags and other fields for humans and AI. Archive contacts out of the normal list, with a separate archive and restore path. Consider an org-chart-style relationship graph only if useful and polished.

## Phone and AI workflows

- Opt in individual people to on-device contacts. The native calling or messaging app should show their name, number and available photo without using Google servers for Rolodex sync. Do not send notes, relationships, links or custom fields to the phone contact store. A user can maintain a large Rolodex without syncing everyone.
- Allow AI to look up authorized facts and help the user fill in gaps. A user might ask for a relevant photo from their own gallery or suggestions for missing details. Distinguish a suggested match from confirmed information; the product should not automatically turn an uncertain inference into a fact about a person.

### Additional project details

- Store full records with end-to-end encryption. Expose supported workflows via MCP, so Copilot can look up details or help fill gaps. Explore optional enrichment from the user's gallery, photos and appropriate online sources, without treating guesses as facts.
- Mobile: opt individual contacts into phone sync via a flag, tag or checkbox. Sync only name, number and the best supported contact photo. Verify caller ID and visibility in native calling and messaging without relying on Google servers. Keep the remainder off the phone and retain inactive contacts on the server. Add only low-effort features that preserve simplicity.

## What to validate

Find a person using only where they were met, see their linked relationships, then enable phone contact sync and confirm that native caller ID works without exporting the rest of the record. Archive and restore the contact without losing its history or details.
