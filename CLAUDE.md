# CLAUDE.md

Before starting a substantial task, check the current [DotMCP development working agreement](https://github.com/atb00ker/dotmcp/blob/main/development/CLAUDE.md) and its linked rules and skills on the default branch. Follow the guidance relevant to the task alongside the user’s latest instructions and this repository’s instructions. If DotMCP is unavailable, use the owner’s reviewed brief and local guidance, and report the access limitation.

Start with the [DotMCP development working agreement](https://github.com/atb00ker/dotmcp/blob/main/development/CLAUDE.md). Follow its links for the current task, including planning, review and shipping. This file maps those steps to the workspace. When private DotMCP access is unavailable, use the owner's reviewed brief and the repository's own instructions.

Rolodex: self-hosted contact management, end-to-end encrypted. A Rust (axum) API stores the encrypted contacts of accounts in Postgres and delivers the React web app. Contact rules and encryption are Rust crates that every device runs, in the browser as WebAssembly. The roadmap is the [GitHub issues](https://github.com/host39/rolodex/issues).

## Workspace

| Area | Local guidance |
| --- | --- |
| Product and scope | [Idea](docs/product/idea.md), [requirements](docs/product/requirements.md) and [delivery](docs/product/delivery.md) |
| Layers and dependencies | [Architecture](.claude/skills/architecture/SKILL.md), [ADR-001](docs/adr/001-domain-driven-design.md) and [boundary checks](boundaries.config.mjs) |
| Domain features | [Add a domain](.claude/skills/add-domain/SKILL.md) on the server in `packages/core`, implement ports in `packages/database` and wire services in `apps/api` |
| Encryption and sync | [How it works](docs/sync.md), [ADR-002](docs/adr/002-end-to-end-encryption.md) and the [RSAuth integration guide](https://github.com/atb00ker/rsauth/blob/main/docs/integration.md) |
| Database and runtime | [SQLx migrations](.claude/rules/migrations.md), [container deployment](docs/deployment-container.md) and [environment variables](docs/env.md) |
| Logs and errors | [Structured logging](.claude/rules/structured-logging.md) and [error messages](.claude/skills/dotted-error-messages/SKILL.md) |
| Installed apps | [Android](apps/apk/README.md), [Linux](apps/dca/README.md) and [what they share](packages/native/README.md) |
| Web | [Web app](apps/web/README.md) and [brand assets](.claude/skills/brand-kit/SKILL.md) |
| Install and offline use | [Progressive web app](docs/pwa.md): list every path the server answers in `serverPaths` |
| Maintenance | [Version files and migration hook](.claude/skills/version-bump/SKILL.md), [dependency updates](docs/dependency-updates.md) and [template conventions](https://github.com/atb00ker/template-rust-init/blob/main/docs/template/README.md) |

The [package map](README.md#package-map) describes the checkout. Read applicable [path rules](.claude/rules/) for the files you touch. The API uses port 3000 and the web dev server 4000.

## Local Checks

Select checks using [DotMCP's verification guidance](https://github.com/atb00ker/dotmcp/blob/main/development/skills/run-checks/SKILL.md) and the repository's [CI path selection](scripts/ci-scope.sh). Run commands from the workspace root. Run `make tools` once.

| Change | Commands |
| --- | --- |
| Markdown, rules or skills | `pnpm check:markdown` and `pnpm exec markdownlint ".claude/**/*.md"` for hidden instructions. Verify changed links and examples. |
| Rust | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `bash scripts/lint-rust-imports.sh`, `cargo test --workspace`, `pnpm boundaries` |
| Web | `make wasm`, `pnpm check:all`, `pnpm type-check`, `make test-web` (needs Postgres and `psql`; install the browser with `pnpm --filter @rolodex/web exec playwright install chromium`, or set `CHROMIUM_PATH`) |
| Database, API or client behavior | `make test-server`. It includes whole devices against the real server (`apps/api/src/routes/device_tests.rs`) |
| Installed apps | `make native-check`, and `make apk` with the Android SDK. The Installed apps workflow uses both apps, Android on an emulator, and keeps screenshots: look at them after a change to the interface |
| Image or deployment | `bash scripts/test-deployment.sh` builds, starts, backs up and restores (needs Docker) |
| Integrated workspace or dependency changes | `make check` formats files, runs lint, type checks, tests and boundaries. After a dependency change, `make audit` checks advisories, licenses and sources against [`deny.toml`](deny.toml); the Security workflow runs it too. |

Use `make help` to discover all targets.

## Rolodex Rules

- Rules for contacts live in `packages/domain` and nowhere else. The web app asks for filters, links, duplicates and merges, and never repeats those rules in TypeScript.
- Nothing readable about a contact leaves the device, and nothing readable is stored on it. Everything in `packages/client` that goes to `Device` is encrypted, except for ids, revisions and sizes. File names and types are part of the encrypted contact.
- Cryptography comes from RSAuth and is never written here. Encryption has no switch, and the server refuses what the current key of the account did not encrypt.
- The server does not depend on `packages/domain` or `packages/client` outside of tests. A query always names the account.
- Writes carry the revision that they replace. Never replace a record without it, and never decide by a clock.
- What a device and the server exchange lives in `packages/contracts`, with [sync](docs/sync.md) in step.
- The browser keeps the key only in memory, and an installed app only in the secret store of the system.
- `packages/native` never sees a readable contact.
- An assistant gets only the contacts and fields that the person chose, by the rules in `packages/domain`, never notes, relationships, photos or files, and it never saves. Only the unlocked page answers.
- Log with `tracing` macros and dotted keys; no `println!` / `eprintln!` / `dbg!` (Clippy denies them) and no `console.*` (Biome denies it).
- TypeScript uses the `@web` alias, never `./` or `../`; Rust uses `crate::` paths (no `super::` outside test modules).

## Local Safeguards

- [Claude permissions](.claude/settings.json) govern local commands. `make setup`, `make dev` and `make dev-api` start infrastructure. Setup also migrates. Starting the server can apply migrations. Keep configured database changes and resets under developer control. `make clean` deletes the development database volume; the volume of `deploy/compose.yml` holds the contacts of a real server.
- Husky runs [staged checks](.husky/pre-commit) and the [push guard](.husky/pre-push). Refresh the cached default after a branch change with `git remote set-head origin --auto`. The [local deletion helper](scripts/delete-merged-branch) requires verified ancestry. Follow [DotMCP shipping](https://github.com/atb00ker/dotmcp/blob/main/development/skills/ship-change/SKILL.md) for rebased changes.
