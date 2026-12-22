# Container Deployment

The [API image](../apps/api/Dockerfile) runs a static Rust server as UID and GID `10001`. The `scratch` image contains only `/server` and a CA bundle. [`deploy/compose.yml`](../deploy/compose.yml) runs it with its own PostgreSQL, published on loopback.

## Build and Run

Create a private `.env` in the repository root with two independently generated secrets, as the [README](../README.md#run-the-vault) shows, then start from the root.

```bash
docker compose -f deploy/compose.yml --env-file .env up -d --build
curl --fail http://127.0.0.1:3000/ready
```

Keep the database port private. For access from another machine, put a TLS reverse proxy in front and retain the loopback binding if the proxy runs on the host.

The server closes a connection that has not sent its request headers within 10 seconds, holds at most 1,024 connections at once, and answers `408` when a request, including reading its body, takes longer than 30 seconds. It serves at most 8 record requests at once and answers `429` beyond that.

On `SIGTERM` it stops accepting connections, gives open requests 8 seconds to finish, drops the rest and closes the database pool. `docker stop` kills a container after 10 seconds, so raise its `--time` together with `Limits::shutdown` in `apps/api/src/helpers/serve.rs`.

The `rolodex_vault` volume holds the vault. Back it up, and back up the client key separately.

## Migrations

By default (`AUTO_MIGRATE=true`), startup applies pending migrations under a PostgreSQL advisory lock before binding the HTTP port. Back up the database before upgrading. To apply them as a separate step, run:

```bash
docker compose -f deploy/compose.yml --env-file .env run --rm api migrate
```

Set `AUTO_MIGRATE=false` for the API to only check at startup that the applied migrations match the embedded versions and checksums. Missing history, a mismatch or a database failure stops startup.

## Health Checks

| Probe | Path |
| --- | --- |
| Liveness | `GET /health` |
| Readiness | `GET /ready` returns `503` while PostgreSQL or a required column is unavailable |

The image has no shell or HTTP client, so the Compose health check runs `/server probe`, which asks `/ready`.
