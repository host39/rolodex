# Requirements and Delivery

| Requirement | Tracking |
| --- | --- |
| Rich records, media, custom fields, profile links without feeds, and typed relationships including outward links | [#4](https://github.com/host39/rolodex/issues/4) |
| End-to-end encryption for the full record | [#4](https://github.com/host39/rolodex/issues/4) |
| Search by meeting context, tags, relationships and other details, with separate archive and restore | [#5](https://github.com/host39/rolodex/issues/5) |
| Phone opt-in, minimal contact projection, native caller ID and messaging without Google sync | [#6](https://github.com/host39/rolodex/issues/6) |
| Authorized MCP lookup and owner-reviewed suggestions, including evaluation of photo and online enrichment | [#7](https://github.com/host39/rolodex/issues/7) |
| Optional relationship graph after contact lists and details are usable | [#8](https://github.com/host39/rolodex/issues/8) |
| Human-facing contact lists, detail, archive, editing and other designed screens | [#14](https://github.com/host39/rolodex/issues/14) |

The cross-feature acceptance flow runs through records and relationships in #4, finding by meeting context and restoring in #5, and the phone data minimization and device checks in #6. A self-hosted server has accounts, for example for a household ([ADR-002](../adr/002-end-to-end-encryption.md)). [#2](https://github.com/host39/rolodex/issues/2) tracks its starter conventions and verification.

## Relationship Navigation Decision

Defer a standalone graph for the first version. A contact detail with typed links already serves the core task of finding someone by meeting context and following a relationship. Named outward links can be shown without implying that they are full contacts. There is no evidence yet that a graph helps with that workflow.

Revisit the decision once the list and detail screens are usable. Compare them with a graph on a small, realistic sample. Ask the owner to find a shared connection and navigate a chain of relationships. Ship a graph only if it makes those tasks easier, stays legible on a phone, and respects archive visibility and local decryption. Keep the designed relation detail in scope for the UI.

The approved UI design subsequently requested a Relationships view alongside List and Cards. The web interface includes a bounded view of the filtered contacts and keeps relationship detail available directly from a contact. Use the owner workflow above to judge the value of expanding the graph.
