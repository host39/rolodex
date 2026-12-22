---
paths:
  - "apps/**/*.rs"
  - "packages/**/*.rs"
---

# Structured Logging Keys

Operational logs use stable dot-notation keys so operators can filter on the message.

## Keys

Use `service.area.outcome` as the message:

- Lowercase segments separated by **dots**
- Multi-word segments use **kebab-case** (`api.database.request-failed`)
- No underscores in keys
- IDs, paths, status codes, and errors go in **fields**, never in the key

## Rust

Log through the `tracing` macros. The message string is the key; context is structured fields with `snake_case` names. Use `%value` for `Display` and `?value` for `Debug`.

```rust
// GOOD
tracing::error!("api.database.request-failed");

// BAD
tracing::error!("Database request failed");
```

`println!`, `eprintln!`, and `dbg!` are denied workspace-wide by Clippy.

## Privacy

The server stores ciphertext for one owner. Never log record bodies, record IDs from requests, the bearer token or the database URL.

## Out of Scope

- Test-only panics and assertion messages
- Programming invariant panics (`expect("...")` explaining why a value must exist)
