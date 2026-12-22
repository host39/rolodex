# ADR-001: Domain-Driven Design and Clean Architecture

## Status

Accepted

## Context

Rolodex shares its layering with the other projects built from RustInit, so engineers can move between them without learning again where logic lives. Business logic stays independent of axum and of Postgres.

## Decision

Dependencies point inward: adapters depend on the domain, never the reverse.

```mermaid
flowchart TB
  Web["apps/web (React)"] --> Wasm["packages/wasm"]
  Wasm --> Client["packages/client"]
  Client --> Domain["packages/domain"]
  Client -->|HTTP, encrypted| API["apps/api (axum)"]
  Client --> Contracts["packages/contracts"]
  API --> Contracts
  API --> Core["packages/core"]
  API --> DB["packages/database"]
  API --> MW["packages/middleware"]
  API --> Log["packages/logger"]
  MW --> Core
  DB --> Core
  DB --> Log
  Log --> Core
```

- `packages/domain`: every rule for contacts, without IO or a clock. Only devices use it, because the server cannot read contacts.
- `packages/client`: what a device does with a server ([ADR-002](./002-end-to-end-encryption.md)). Network and storage come in through a trait, so a browser and an installed app run the same code.
- `packages/wasm`: that client for the browser.
- `packages/contracts`: what a device and the server exchange.
- `packages/core`: the server's domain. Encrypted records and files, the revision rule, the service and the repository trait (port).
- `packages/database`: implements the trait with sqlx and owns the migrations.
- `packages/middleware`, `packages/logger`: cross-cutting adapters.
- `apps/api`: the HTTP adapter and composition root. RSAuth brings accounts and sign-in.

The server has no seed, since only a device can produce a readable contact.

Cargo lets a crate see only what its `Cargo.toml` lists, and `pnpm boundaries` checks that those lists cross no forbidden edge.

## Consequences

- The revision rule and the HTTP answers are tested without a database.
- Features that only move bytes need more files than a single module would.
