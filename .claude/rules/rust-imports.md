---
paths:
  - "**/*.rs"
---

# Rust Imports

One absolute way to name every item.

- **Within a crate**: absolute `crate::` paths in `use` and `pub use`.
- **Never `super::`** or bare relative module paths. The one exception is `use super::*;` as the first line of a colocated `#[cfg(test)] mod tests`. `scripts/lint-rust-imports.sh` (part of `make check`) enforces the `super::` part.
- **Cross-crate**: the crate name (`use rolodex_database as database;`), declared in the crate's `Cargo.toml` as `rolodex-database = { path = "../../packages/database" }`.
- **Barrels**: re-export each crate's public API from `lib.rs`, and each module's from its `mod.rs`. Import from the crate root when a re-export exists.
- **No glob imports** (`use some::module::*;`) outside test modules.
- **Grouping**: `std`, then external and workspace crates, then `crate::`, with one blank line between groups. rustfmt sorts within each group.

```rust
// BAD
use super::database;

// GOOD
use crate::database;
```

New crates: add them under `apps/` or `packages/` and set `[lints] workspace = true`.
