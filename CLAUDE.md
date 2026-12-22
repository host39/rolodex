# CLAUDE.md

Before starting a substantial task, check the current [DotMCP development working agreement](https://github.com/atb00ker/dotmcp/blob/main/development/CLAUDE.md) and its linked rules and skills on the default branch. Follow the guidance relevant to the task alongside the user’s latest instructions and this repository’s instructions. If DotMCP is unavailable, use the owner’s reviewed brief and local guidance, and report the access limitation.

Start with the [DotMCP development working agreement](https://github.com/atb00ker/dotmcp/blob/main/development/CLAUDE.md). Follow its links for the current task, including planning, review and shipping. This file maps those steps to the workspace. When private DotMCP access is unavailable, use the owner's reviewed brief and the repository's own instructions.

Rolodex: self-hosted contact management for one owner. A Rust (axum) API stores encrypted records in Postgres; the trusted Python client holds the key and serves the React web app, which a Tauri 2 window can show. The Android app runs that client and web app on the phone. The roadmap is the [GitHub issues](https://github.com/host39/rolodex/issues).

## Workspace

| Area | Local guidance |
| --- | --- |
| Product and scope | [Idea](docs/product/idea.md), [requirements](docs/product/requirements.md) and [delivery](docs/product/delivery.md) |
| Layers and dependencies | [Architecture](.claude/skills/architecture/SKILL.md), [ADR-001](docs/adr/001-domain-driven-design.md) and [boundary checks](boundaries.config.mjs) |
| Domain features | [Add a domain](.claude/skills/add-domain/SKILL.md) in `packages/core`, implement ports in `packages/database` and wire services in `apps/api` |
| Vault API | The [API description](README.md#vault-api), which the trusted client relies on |
| Database and runtime | [SQLx migrations](.claude/rules/migrations.md), [container deployment](docs/deployment-container.md) and [environment variables](docs/env.md) |
| Logs and errors | [Structured logging](.claude/rules/structured-logging.md) and [error messages](.claude/skills/dotted-error-messages/SKILL.md) |
| Trusted client | [Client guide](apps/client/README.md), [services](apps/client/SERVICES.md), [MCP](apps/client/MCP.md) and [phone sync](docs/phone.md) |
| Web, desktop and Android | [Web app](apps/web/README.md), [Linux window](apps/dap/README.md), [Android app](apps/apk/README.md) and [brand assets](.claude/skills/brand-kit/SKILL.md) |
| Maintenance | [Version files and migration hook](.claude/skills/version-bump/SKILL.md), [dependency updates](docs/dependency-updates.md) and [template conventions](https://github.com/atb00ker/template-rust-init/blob/main/docs/template/README.md) |

The [package map](README.md#package-map) describes the checkout. Read applicable [path rules](.claude/rules/) for the files you touch. The API uses port 3000, the client's web service 8765 and the web dev server 4000.

## Local Checks

Select checks using [DotMCP's verification guidance](https://github.com/atb00ker/dotmcp/blob/main/development/skills/run-checks/SKILL.md) and the repository's [CI path selection](scripts/ci-scope.sh). Run commands from the workspace root. `make install` sets up pnpm, Cargo and the client's virtual environment in `.venv`, which `make test` uses.

| Change | Commands |
| --- | --- |
| Markdown, rules or skills | `pnpm check:markdown` and `pnpm exec markdownlint ".claude/**/*.md"` for hidden instructions. Verify changed links and examples. |
| Rust | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `bash scripts/lint-rust-imports.sh`, `cargo test --workspace`, `pnpm boundaries` |
| Web | `pnpm check:all`, `pnpm type-check`, `pnpm --filter @rolodex/web build`, `pnpm test` (install the browser with `pnpm --filter @rolodex/web exec playwright install chromium`, or set `CHROMIUM_PATH`) |
| Trusted client | `.venv/bin/python -m unittest discover -s apps/client/tests` |
| Database, API or client behavior | `bash scripts/with-env.sh apps/api/.env.local cargo test --workspace -- --ignored` runs PostgreSQL tests. `cargo build && python3 scripts/test_api.py`, and `python scripts/test_client_live.py` with the virtual environment active. Both start disposable Docker PostgreSQL containers. |
| Tauri app | `make native-check` (needs WebKitGTK, [apps/dap/README.md](apps/dap/README.md)) |
| Android app | `make android` (needs the Android SDK and Java 21, [apps/apk/README.md](apps/apk/README.md)). The Android workflow also uses the app on an emulator. |
| Integrated workspace or dependency changes | `make check` formats files, runs lint, type checks, tests and boundaries. After a dependency change, `make audit` checks advisories, licenses and sources against [`deny.toml`](deny.toml); the Security workflow runs it too. |

Use `make help` to discover all targets.

## Rolodex Rules

- The vault API's routes, status codes, headers and body limits are what the trusted client relies on. Change both together.
- The server only ever sees record ids, revisions and ciphertext. The vault key and every plaintext detail stay on the trusted client.
- The Android app replaces only `rolodex/sealing.py` and `rolodex/images.py`. Keep other client modules free of packages without an Android build, and change both versions of those two together.
- The web service stays on loopback, and the desktop window opens only that origin.
- Writes carry the expected revision; never replace a record without it.
- The web app asks the client's web service for filters, links, duplicates and merges, and never repeats those rules in TypeScript.
- Log with `tracing` macros and dotted keys; no `println!` / `eprintln!` / `dbg!` (Clippy denies them) and no `console.*` (Biome denies it).
- TypeScript uses the `@web` alias, never `./` or `../`; Rust uses `crate::` paths (no `super::` outside test modules).

## Local Safeguards

- [Claude permissions](.claude/settings.json) govern local commands. `make setup`, `make dev` and `make dev-api` start infrastructure. Setup also migrates. Starting the server can apply migrations. Keep configured database changes and resets under developer control. `make clean` deletes the development database volume; the volume of `deploy/compose.yml` holds the vault.
- Husky runs [staged checks](.husky/pre-commit) and the [push guard](.husky/pre-push). Refresh the cached default after a branch change with `git remote set-head origin --auto`. The [local deletion helper](scripts/delete-merged-branch) requires verified ancestry. Follow [DotMCP shipping](https://github.com/atb00ker/dotmcp/blob/main/development/skills/ship-change/SKILL.md) for rebased changes.
