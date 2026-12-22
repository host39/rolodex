---
name: add-domain
description: Add a new domain end-to-end in this workspace (entity, repository port, service, migration, sqlx repository, API route). Use when adding features or new business domains to the vault server.
argument-hint: "<DomainName>"
---

# Add Domain

The server only holds what it cannot read, so most features belong in `apps/client`. Follow the [layering decision](../../../docs/adr/001-domain-driven-design.md) for `$ARGUMENTS`; `packages/core/src/domains/records` is the example.

1. Entities in `packages/core/src/domains/<name>/entities/`, without `axum`, `sqlx` or wire formats.
2. The repository trait in `repositories/` and the service in `services/`. Services return `DomainResult<T>` with human-readable messages.
3. A `mod.rs` barrel, re-exported from `packages/core/src/lib.rs`.
4. Schema changes by the [SQLx migration rule](../../rules/migrations.md).
5. The sqlx repository in `packages/database/src/repositories/<name>/`, with `DomainError::internal("database.<name>.<operation>.failed", error)`.
6. The route in `apps/api/src/routes/`, merged in `routes/mod.rs`, with the service built in the composition root and stored in `AppState`.
7. Colocated tests, `scripts/test_api.py` coverage and the applicable [local checks](../../../CLAUDE.md#local-checks). Keep the [API description](../../../README.md#vault-api) current.
