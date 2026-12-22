# ADR-001: Domain-Driven Design and Clean Architecture

## Status

Accepted

## Context

Rolodex shares its layering with the other projects built from RustInit, so engineers can move between them without learning again where logic lives. Business logic stays independent of axum and of Postgres.

## Decision

Dependencies point inward: adapters depend on the domain, never the reverse.

```mermaid
flowchart TB
  Web["apps/web (React)"] -->|loopback HTTP| Client["apps/client (Python)"]
  Client -->|HTTP, ciphertext only| API["apps/api (axum)"]
  API --> Core["packages/core"]
  API --> DB["packages/database"]
  API --> MW["packages/middleware"]
  API --> Log["packages/logger"]
  MW --> Core
  DB --> Core
  DB --> Log
  Log --> Core
```

- `packages/core`: the domain. Records, the revision rule, the service and the repository trait (port).
- `packages/database`: implements the trait with sqlx and owns the migrations.
- `packages/middleware`, `packages/logger`: cross-cutting adapters.
- `apps/api`: the HTTP adapter and composition root.
- `apps/client`: the trusted client, in Python. It holds the key, so everything that needs plaintext lives there.

There is no contracts crate: the Python client and the web app do not share types with the server. The error body lives in `packages/middleware`, its only user. The server has no seed or readonly role, since only the client can produce a readable record.

Cargo lets a crate see only what its `Cargo.toml` lists, and `pnpm boundaries` checks that those lists cross no forbidden edge.

## Consequences

- The revision rule and the HTTP answers are tested without a database.
- Features that only move bytes need more files than a single module would.
