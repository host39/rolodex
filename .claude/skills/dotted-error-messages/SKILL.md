---
name: dotted-error-messages
description: >-
  Enforces dotted-notation keys for tracing logs and infrastructure errors; forbids dotted keys as
  client-facing DomainError messages. Use when adding logs, config or database errors, or when
  reviewing error message style.
paths:
  - "apps/**"
  - "packages/**"
---

# Dotted Operational Keys (Not DomainError Messages)

Errors and logs use **two channels** (see the `structured-logging` rule):

| Channel | Message style | Examples |
| --- | --- | --- |
| `tracing` macros, `DomainError::Internal`, infrastructure error enums | Dotted keys | `middleware.error.internal`, `database.env.invalid DATABASE_URL` |
| Every other `DomainError` variant | Human-readable | `"The revision is stale."`, `"The record is too short."` |

Do **not** use dotted keys as client-facing `DomainError` messages, and do not put human prose in log keys.

## Log Keys

```text
<app-or-crate>.<area>.<outcome>
```

- Lowercase segments, kebab-case within a segment
- IDs, paths, and errors go in **fields**, not in the key

```rust
tracing::error!(status, code, reason, request_id, "middleware.error.internal");
tracing::info!(bind, "api.server.listening");
```

## Infrastructure Errors

```rust
// Repository adapters
DomainError::internal("database.records.insert.failed", error)

// Config parsing collects every invalid variable after the key
// "api.config.env.invalid ROLODEX_TOKEN, AUTO_MIGRATE"
```

The record routes answer `503` with a generic message and log the key, never the source. `HttpError` answers any other `Internal` with `500`. Keys never reach clients.

## Domain Errors (Human Messages)

```rust
DomainError::validation("The record is too short.")
```

Use `code`, `field`, and `with_context` for machines, not dotted prose in the message.

## Crate Prefix Hints

| Source path | Prefix |
| --- | --- |
| `apps/api/` | `api` |
| `packages/database/` | `database` |
| `packages/middleware/` | `middleware` |
| `packages/logger/` | `logger` |
| `scripts/` | `scripts` |

## Additional Resources

- Full rule: [`.claude/rules/structured-logging.md`](../../rules/structured-logging.md)
