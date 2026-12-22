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
docker compose up -d --build
curl --fail http://127.0.0.1:3000/ready
```

Keep the database port private. For access from another machine, expose the API through a TLS reverse proxy and retain the loopback binding if the proxy runs on the host. The proxy must bound request time and parallel connections. Protect and back up the PostgreSQL volume. The trusted client key needs a separate private backup to recover the contacts.

`AUTO_MIGRATE` defaults to `true`. Set it to `false` to check migration history at startup without applying pending changes. Run `docker compose run --rm api migrate` against the intended database to apply them explicitly. Back up the database before applying upgrades.

Use the [trusted client](apps/client/README.md) to create, edit, link, search, archive, restore and delete contacts.
For the browser interface on your trusted machine, see [Rolodex Web](apps/web/README.md).
The [Linux desktop window](apps/dap/README.md) uses that same local service.

## Vault API

Send `Authorization: Bearer <ROLODEX_TOKEN>` on every `/v1/records` request. This deployment serves a single owner. The server stores the record ID, revision, and ciphertext. It can observe sizes and access patterns.

| Request | Result |
| --- | --- |
| `GET /health` | Process liveness |
| `GET /ready` | Database and required columns available |
| `GET /v1/records?after=<uuid>` | Up to 100 record IDs in ascending order. Omit the cursor on the first request. Repeat using the last ID until the response is empty. |
| `GET /v1/records/<uuid>` | Binary envelope with a quoted decimal revision in `ETag`, or 404 |
| `PUT /v1/records/<uuid>` | Binary envelope of 28 bytes to 16 MiB. Send the quoted expected revision in `If-Match`, or `"0"` to create. A successful write returns 204 and the new `ETag`. |
| `DELETE /v1/records/<uuid>` | Removes the record for good. Send the quoted current revision in `If-Match`. Returns 204, or 412 when the revision is stale or the record is gone. |

Missing or incorrect credentials return 401. Invalid input returns 400, oversized input 413, a missing precondition 428 and a stale precondition 412. Retry 429 and 503 after a delay. After a write timeout, fetch the current revision before deciding whether to retry.

## Development

```sh
make install
make check
cargo build --locked
python3 scripts/test_api.py
```

`make help` lists the targets. The API test starts and stops its own Docker PostgreSQL instance. `cargo update` in `make update` has no release cooldown; see [dependency updates](docs/dependency-updates.md). The RustInit adaptations cover the Cargo workspace, API and database split, reversible SQLx migration, formatting, branch guard, Compose, tooling and CI. The single-owner vault uses a bearer secret and has no account system. RustInit's account examples, sample pages and release tooling are left out. `make install` turns on the Git hooks in `.husky/`.
