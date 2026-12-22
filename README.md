<!-- markdownlint-disable MD033 MD041 -->

<div align="center">

<img src="docs/brand/logo/svg/rolodex-icon.svg" width="88" height="88" alt="" />

# Rolodex

[![Status](https://img.shields.io/badge/status-planning-lightgrey)](https://github.com/host39/rolodex/issues)

</div>

Contact management you own. Self-hosted, on a server you run.

## Run the Vault

Install Docker and Compose. Create a private `.env` in this directory with two independently generated random secrets.

```sh
(umask 077
  set -C
  {
    printf 'POSTGRES_PASSWORD=%s\n' "$(openssl rand -hex 32)"
    printf 'ROLODEX_TOKEN=%s\n' "$(openssl rand -hex 32)"
  } > .env
)
docker compose -f deploy/compose.yml --env-file .env up -d --build
curl --fail http://127.0.0.1:3000/ready
```

Keep the database port private. For access from another machine, expose the API through a TLS reverse proxy and retain the loopback binding if the proxy runs on the host. The proxy must bound request time and parallel connections. Protect and back up the PostgreSQL volume. The trusted client key needs a separate private backup to recover the contacts. [Container deployment](docs/deployment-container.md) covers migrations and health checks, and [environment variables](docs/env.md) lists every setting.

Use the [trusted client](apps/client/README.md) to create, edit, link, search, archive, restore and delete contacts.
For the browser interface on your trusted machine, see [Rolodex Web](apps/web/README.md).
The [Linux desktop window](apps/dap/README.md) uses that same local service.
The [Android app](apps/apk/README.md) holds the key itself and opens with a fingerprint.

## Vault API

Send `Authorization: Bearer <ROLODEX_TOKEN>` on every `/v1/records` request. This deployment serves a single owner. The server stores the record ID, revision, and ciphertext. It can observe sizes and access patterns.

| Request | Result |
| --- | --- |
| `GET /health` | Process liveness |
| `GET /ready` | Database and required columns available |
| `GET /v1/records?after=<uuid>` | Up to 100 records as `{"records":[{"id","revision"}]}`, in ascending order of ID. Omit the cursor on the first request. Repeat using the last ID until the response is empty. |
| `GET /v1/records/<uuid>` | Binary envelope with a quoted decimal revision in `ETag`, or 404 |
| `PUT /v1/records/<uuid>` | Binary envelope of 28 bytes to 16 MiB. Send the quoted expected revision in `If-Match`, or `"0"` to create. A successful write returns 204 and the new `ETag`. |
| `DELETE /v1/records/<uuid>` | Removes the record for good. Send the quoted current revision in `If-Match`. Returns 204, or 412 when the revision is stale or the record is gone. |

Failures carry a JSON body with `error`, `code` and `requestId`; clients act on the status. Missing or incorrect credentials return 401. Invalid input returns 400, a wrong method 405, oversized input 413, a missing precondition 428 and a stale precondition 412. Retry 429 and 503 after a delay. After a write timeout, fetch the current revision before deciding whether to retry.

## Development

```sh
make setup          # install, copy the env file, start Postgres, migrate
make dev            # Postgres, API on :3000 + web on :4000
make check
```

Set `ROLODEX_TOKEN` in `apps/api/.env.local` before `make dev`. `python3 scripts/test_api.py` exercises a built server (`cargo build`) against its own Docker PostgreSQL instance. See [local checks](CLAUDE.md#local-checks).

## Make Commands

| Command | Description |
| --- | --- |
| `make install` | Install pnpm, Cargo and Python client dependencies |
| `make update` | Update dependencies within semver ranges |
| `make update-latest` | Update pnpm dependencies to latest stable; bump Cargo versions in `Cargo.toml` by hand |
| `make setup` | Install, copy env, start Postgres, migrate |
| `make dev` | Start Postgres, then run API + web in parallel |
| `make dev-api` | Start Postgres, then run the API only |
| `make dev-web` | Run the web dev server only |
| `make migrate` | Apply migrations |
| `make migrations` | Scaffold a migration pair (`name=add_column`) |
| `pnpm db:stop` / `pnpm db:reset` | Stop or reset the development Postgres |
| `make test` | Rust, Python client and browser tests |
| `make check` | Format, lint, type-check, test and check dependency boundaries |
| `make audit` | Dependency advisories, licenses and sources by `deny.toml`, plus `pnpm audit --prod` |
| `make build` | Release API binary + production web bundle |
| `make native-check` | rustfmt, Clippy and tests of the desktop app |
| `make android` | Lint and build the Android app |
| `make clean` | Wipe build output, dependencies and the development database volume |

`make update` has no release cooldown for Cargo; see [dependency updates](docs/dependency-updates.md).

## Package Map

| Path | Package | Responsibility |
| --- | --- | --- |
| `apps/api` | `rolodex-api` | axum HTTP server, composition root, routes, migration and probe commands |
| `apps/client` | `rolodex-client` | Trusted Python client: encryption, CLI, local web service, MCP, phone sync |
| `apps/web` | `@rolodex/web` | React web app the client serves |
| `apps/dap` | `rolodex-dap` | Tauri window for Linux (own Cargo workspace) |
| `apps/apk` | `rolodex-android` | Android app: the trusted client and the web app on the phone |
| `packages/core` | `rolodex-core` | Records, the revision rule, the repository port, shared errors and types |
| `packages/database` | `rolodex-database` | Postgres pool, env, migrations, sqlx repository |
| `packages/middleware` | `rolodex-middleware` | Bearer auth, error handler, request id, request logger, security headers, deadline |
| `packages/logger` | `rolodex-logger` | tracing subscriber (readable locally, JSON elsewhere) |

The project follows [RustInit](https://github.com/atb00ker/template-rust-init). The single-owner vault uses a bearer token and has no account system, and `make install` turns on the Git hooks in `.husky/`.

## License

[PolyForm Noncommercial License 1.0.0](./LICENSE). Noncommercial use, changes, and redistribution are allowed as long as the license terms and the `Required Notice` line travel with the code. Commercial use needs a separate license from the copyright holder.
