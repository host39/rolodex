<!-- markdownlint-disable MD033 MD041 -->

<div align="center">

<img src="docs/brand/logo/svg/rolodex-icon.svg" width="88" height="88" alt="" />

# Rolodex

[![Status](https://img.shields.io/badge/status-in%20development-lightgrey)](https://github.com/host39/rolodex/issues)

</div>

Contact management you own. On a server you run, and encrypted so that not even the server can read it.

- **Remember people.** Numbers, work, where you met, dates, interests, notes, photos, files, your own fields, and how people are related.
- **From any browser.** Sign in at the address of your server.
- **On your phone.** The [Android app](apps/apk/README.md) opens with your fingerprint and works without a connection.
- **On your computer.** The [Linux app](apps/dca/README.md) works without a connection too, and lets an assistant read the few contacts that you choose.
- **End-to-end encrypted.** Contacts, photos and files are encrypted on your device. [What the server still sees](docs/sync.md#who-can-read-what) is short, and [every stored field](docs/server-data.md) is listed.
- **For your household.** Everyone has an account of their own, and nobody sees the contacts of another.

## Run It

[Your own server](docs/deployment-container.md) has the steps for Docker Compose, HTTPS and backups. [Environment variables](docs/env.md) lists every setting.

## Development

```sh
make tools          # once: the wasm32 target and wasm-bindgen
make setup          # install, create the env file, start Postgres, migrate
make dev            # Postgres, API on :3000 + web on :4000
make check
```

Open `http://localhost:4000` and create the first account with the `AUTH_SETUP_TOKEN` from `apps/api/.env.local`. See [local checks](CLAUDE.md#local-checks).

## Make Commands

| Command | Description |
| --- | --- |
| `make install` | Install pnpm and Cargo dependencies |
| `make tools` | Install the wasm32 target and the `wasm-bindgen` command once |
| `make wasm` | Build the encryption and the contact rules for the web app |
| `make update` | Update dependencies within semver ranges |
| `make update-latest` | Update pnpm dependencies to latest stable; bump Cargo versions in `Cargo.toml` by hand |
| `make setup` | Install, create the env file with secrets, start Postgres, migrate |
| `make dev` | Start Postgres, then run API + web in parallel |
| `make dev-api` | Start Postgres, then run the API only |
| `make dev-web` | Run the web dev server only |
| `make migrate` | Apply migrations |
| `make migrations` | Scaffold a migration pair (`name=add_column`) |
| `pnpm db:stop` / `pnpm db:reset` | Stop or reset the development Postgres |
| `make test` | Rust tests without a database |
| `make test-server` | Rust tests that need Postgres |
| `make test-web` | Browser tests against a real server |
| `make check` | Format, lint, type-check, build the web app, run `make test` and check boundaries |
| `make native-check` | Format, lint and test the installed apps |
| `make apk` | Build the [Android app](apps/apk/README.md#build-and-test) |
| `make deb` | Build the [Linux app](apps/dca/README.md#build-and-test) |
| `make audit` | Dependency advisories, licenses and sources by `deny.toml`, plus `pnpm audit --prod` |
| `make build` | Release server + production web bundle |
| `make clean` | Wipe build output, dependencies and the development database volume |

New versions do not wait before `1.0.0`; see [dependency updates](docs/dependency-updates.md).

## Package Map

| Path | Package | Responsibility |
| --- | --- | --- |
| `apps/api` | `rolodex-api` | axum HTTP server, composition root, routes, web app delivery, `migrate`, `secrets` and `probe` commands |
| `apps/web` | `@rolodex/web` | React web app |
| `apps/apk` | `rolodex-apk` | Android app around the web app |
| `apps/dca` | `rolodex-dca` | Linux app around the web app, with an MCP server for an assistant |
| `packages/domain` | `rolodex-domain` | Every rule for contacts, without IO |
| `packages/client` | `rolodex-client` | What a device does: sign in, unlock, encrypt, sync |
| `packages/wasm` | `rolodex-wasm` | That client for the browser |
| `packages/native` | `rolodex-native` | What an installed app gives the page: network, secret store, files |
| `packages/contracts` | `rolodex-contracts` | What a device and the server exchange |
| `packages/core` | `rolodex-core` | The server's domain: encrypted records and files, the repository port, shared errors |
| `packages/database` | `rolodex-database` | Postgres pool, env, migrations, sqlx repository |
| `packages/middleware` | `rolodex-middleware` | Signed-in caller, CORS, error handler, request id, request logger, security headers, deadline |
| `packages/logger` | `rolodex-logger` | tracing subscriber (readable locally, JSON elsewhere) |

The project follows [RustInit](https://github.com/atb00ker/template-rust-init), and accounts come from [RSAuth](https://github.com/atb00ker/rsauth). `make install` turns on the Git hooks in `.husky/`.

## License

[PolyForm Noncommercial License 1.0.0](./LICENSE). Noncommercial use, changes, and redistribution are allowed as long as the license terms and the `Required Notice` line travel with the code. Commercial use needs a separate license from the copyright holder.

The Rolodex logo™ is a trademark of this project and is not covered by the license. See [TRADEMARKS.md](TRADEMARKS.md) before using it anywhere else.
