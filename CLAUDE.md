# CLAUDE.md

Before starting a substantial task, check the current [DotMCP development working agreement](https://github.com/atb00ker/dotmcp/blob/main/development/CLAUDE.md) and its linked rules and skills on the default branch. Follow the guidance relevant to the task alongside the user’s latest instructions and this repository’s instructions. If DotMCP is unavailable, use the owner’s reviewed brief and local guidance, and report the access limitation.

Start with the [DotMCP development working agreement](https://github.com/atb00ker/dotmcp/blob/main/development/CLAUDE.md). Follow its links for the current task, including planning, review and shipping. This file maps those steps to the workspace. When private DotMCP access is unavailable, use the owner's reviewed brief and the repository's own instructions.

Rolodex: self-hosted contact management for one owner. A Rust (axum) API stores encrypted records in Postgres; the trusted Python client holds the key and serves the React web app, which a Tauri 2 window can show. The roadmap is the [GitHub issues](https://github.com/host39/rolodex/issues).

## Workspace

| Area | Local guidance |
| --- | --- |
| Product and scope | [Idea](docs/product/idea.md), [requirements](docs/product/requirements.md) and [delivery](docs/product/delivery.md) |
| Vault API and storage | `apps/api`, `packages/database`, the [API description](README.md#vault-api) and [SQLx migrations](.claude/rules/migrations.md) |
| Trusted client | [Client guide](apps/client/README.md), [services](apps/client/SERVICES.md), [MCP](apps/client/MCP.md) and [phone sync](docs/phone.md) |
| Web and desktop | [Web app](apps/web/README.md) and [Linux window](apps/dap/README.md) |
| Logs | [Structured logging](.claude/rules/structured-logging.md) |
| Assets | [Brand kit](docs/brand/README.md) |
| Maintenance | [Dependency updates](docs/dependency-updates.md) |

Read applicable [path rules](.claude/rules/) for the files you touch. The API uses port 3000 and the client's web service port 8765.

## Local Checks

Select checks using [DotMCP's verification guidance](https://github.com/atb00ker/dotmcp/blob/main/development/skills/run-checks/SKILL.md) and the repository's [CI path selection](scripts/ci-scope.sh). Run commands from the workspace root. `make install` sets up pnpm, Cargo and the client's virtual environment in `.venv`.

| Change | Commands |
| --- | --- |
| Markdown, rules or skills | `pnpm check:markdown` and `pnpm exec markdownlint ".claude/**/*.md"` for hidden instructions. Verify changed links and examples. |
| Rust | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `bash scripts/lint-rust-imports.sh`, `cargo test --workspace` |
| Web | `pnpm check:all`, `pnpm type-check`, `pnpm --filter @rolodex/web build`, `pnpm test` (install the browser with `pnpm --filter @rolodex/web exec playwright install chromium`, or set `CHROMIUM_PATH`) |
| Trusted client | `.venv/bin/python -m unittest discover -s apps/client/tests` |
| Database, API or client behavior | `cargo build && python3 scripts/test_api.py`, and `python scripts/test_client_live.py` with the virtual environment active. Both start disposable Docker PostgreSQL containers. |
| Tauri app | `make native-check` (needs WebKitGTK, [apps/dap/README.md](apps/dap/README.md)) |
| Integrated workspace or dependency changes | `make check` formats files, runs lint and tests. After a dependency change, `make audit` checks advisories, licenses and sources against [`deny.toml`](deny.toml); the Security workflow runs it too. |

Use `make help` to discover all targets.

## Rolodex Rules

- The server only ever sees record ids, revisions and ciphertext. The vault key and every plaintext detail stay on the trusted client.
- The web service stays on loopback, and the desktop window opens only that origin.
- Writes carry the expected revision; never replace a record without it.
- The web app asks the client's web service for filters, links, duplicates and merges, and never repeats those rules in TypeScript.
- TypeScript uses the `@web` alias, never `./` or `../`.

## Local Safeguards

- [Claude permissions](.claude/settings.json) govern local commands. Server startup applies pending migrations to the configured database, and the Compose volume holds the vault. Keep configured database changes and resets under developer control.
- Husky runs [staged checks](.husky/pre-commit) and the [push guard](.husky/pre-push). Refresh the cached default after a branch change with `git remote set-head origin --auto`. The [local deletion helper](scripts/delete-merged-branch) requires verified ancestry. Follow [DotMCP shipping](https://github.com/atb00ker/dotmcp/blob/main/development/skills/ship-change/SKILL.md) for rebased changes.
