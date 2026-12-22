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
| `packages/core` (`rolodex-core`) | Records, the revision rule, the service, the repository trait, `DomainError` | `axum`, `sqlx`, `tower`, `hyper`, database, middleware, logger, apps |
| `packages/database` (`rolodex-database`) | Postgres pool, env parsing, migrations, the sqlx repository | apps, middleware, `axum` |
| `packages/middleware` (`rolodex-middleware`) | Bearer auth, error handler and body, request id, request logger, extractors | database, `sqlx` |
| `packages/logger` (`rolodex-logger`) | tracing subscriber setup | database, `sqlx` |
| `apps/api` (`rolodex-api`) | Composition root, routes, entrypoints | (may use every crate above) |
| `apps/client` (Python) | Encryption, search, the local web service, MCP, phone sync | The server's internals. It only speaks the [HTTP API](../../../README.md#vault-api) |
| `apps/web` (`@rolodex/web`) | Screens of the local web service | The vault API and the key |

`boundaries.config.mjs` encodes the crate rules; `pnpm boundaries` checks them against `cargo metadata`. Read each rule's `comment` when unsure.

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
