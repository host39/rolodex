---
paths:
  - "packages/database/migrations/**"
  - "packages/database/src/**"
---

# SQLx Migrations

Use [DotMCP compatibility](https://github.com/atb00ker/dotmcp/blob/main/development/rules/COMPATIBILITY.md) to determine whether a baseline may change. Check the actual deployment state. For a disposable pre-1.0 schema, keep the reversible baseline consistent. For a persistent installation or a released 1.0+ schema, preserve applied checksums and append a migration.

1. Add a forward and rollback SQL pair in `packages/database/migrations/`. Review both. Follow [column alignment](postgres-column-alignment.md).
2. Implement queries in `packages/database/src/lib.rs` and keep `ready` checking the columns the API needs.
3. Verify the affected path on an isolated PostgreSQL instance; `scripts/test_api.py` starts one. A changed baseline checksum requires recreating a disposable fixture. Leave any configured database reset to the developer.
4. Server startup applies pending migrations unless `AUTO_MIGRATE=false`. Use an isolated environment for integration checks.
