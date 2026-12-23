---
name: architecture
description: DDD layer boundaries and dependency direction for this workspace. Use when adding crates or packages, wiring dependencies across layers, reviewing architecture, or unsure where code belongs (core vs database vs contracts vs middleware vs apps).
paths:
  - "packages/**"
  - "apps/**"
---

# Architecture

## When to Use

- Adding or moving code between crates
- Reviewing dependency direction or boundaries
- Unsure whether logic belongs in core, database, contracts, middleware, or an app

Dependencies point inward: adapters depend on the domain, never the reverse. See [docs/adr/001-domain-driven-design.md](../../../docs/adr/001-domain-driven-design.md).

## Layers

| Crate / app | Contains | Must NOT depend on |
| --- | --- | --- |
| `packages/domain` (`rolodex-domain`) | Every rule for contacts: validation, search, links, duplicates, import and export | IO, encryption, a clock, every other crate |
| `packages/client` (`rolodex-client`) | What a device does: sign in, unlock, encrypt, sync, files | The server's crates, a browser, storage. Those come in through `Device` |
| `packages/wasm` (`rolodex-wasm`) | The client for a browser | (only translates) |
| `packages/contracts` (`rolodex-contracts`) | What clients and server exchange | Every other crate |
| `packages/core` (`rolodex-core`) | Encrypted records, the revision rule, the service, the repository trait, `DomainError` | `axum`, `sqlx`, `tower`, `hyper`, database, middleware, logger, apps |
| `packages/database` (`rolodex-database`) | Postgres pool, env parsing, migrations, the sqlx repository | apps, middleware, `axum` |
| `packages/middleware` (`rolodex-middleware`) | The signed-in caller, CORS, error handler and body, request id, request logger, extractors | database, `sqlx` |
| `packages/logger` (`rolodex-logger`) | tracing subscriber setup | database, `sqlx` |
| `apps/api` (`rolodex-api`) | Composition root, routes, entrypoints | `packages/domain` and `packages/client`, except in tests |
| `apps/web` (`@rolodex/web`) | Screens and the browser's storage | Rules for contacts, encryption and the server's API. It asks `packages/wasm` |

`boundaries.config.mjs` encodes the crate rules; `pnpm boundaries` checks them against `cargo metadata`. Read each rule's `comment` when unsure.

Before you add a dependency to core or a domain crate, read [domain-driven design](https://github.com/atb00ker/dotmcp/blob/main/development/skills/domain-driven-design/SKILL.md). `pnpm boundaries` refuses any crate that is missing from the `only` list of its `approved-only` rule, and the owner approves additions.

## Logging Port

Every crate logs through the `tracing` macros (the facade); only `rolodex-logger` installs a subscriber. Core may use `tracing` but never `tracing-subscriber` or the logger crate.

## Error Handling

```rust
// BAD: build an HTTP response in a handler for a domain failure
return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Too short" }))).into_response();

// GOOD: fail in the service; HttpError maps DomainError to status + body
return Err(DomainError::validation("The record is too short."));
```

Infrastructure failures use `DomainError::internal("<dotted.key>", error)` and become a generic message. Log keys: `structured-logging` rule.

## Composition Root

`apps/api/src/helpers/bootstrap.rs` (`ApiContext::create`) parses config, installs the logger, creates the pool and the repository, and calls `create_app`. Services and repositories are built there or in `create_app`, stored in `AppState`, and read by handlers via `State<AppState>`. Route handlers never construct repositories or pools.

## Verification

```bash
pnpm boundaries
```
