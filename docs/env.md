# Environment Variables

`make setup` copies `apps/api/.env.sample` to `apps/api/.env.local`. Set `ROLODEX_TOKEN` there before `make dev`.

Rust binaries read the process environment only. `scripts/with-env.sh <file> <command>` loads a file first (variables already set in the shell win), which is how `make dev`, `make migrate` and the [Postgres tests](../CLAUDE.md#local-checks) use `apps/api/.env.local`. Blank values count as unset.

Invalid or missing variables stop the process with a dotted key and every offending name, for example `api.config.env.invalid ROLODEX_TOKEN`.

## API

| Variable | Required | Default | Description |
| --- | --- | --- | --- |
| `ROLODEX_TOKEN` | Yes, to serve | none | The bearer token: at least 32 printable ASCII characters without spaces |
| `DATABASE_URL` | Yes | none | Postgres connection URL. `sslmode` controls TLS |
| `BIND` | No | `127.0.0.1:3000` | Listen address (`0.0.0.0:3000` in the image). `server probe` connects to it |
| `AUTO_MIGRATE` | No | `true` | Apply pending migrations before listening. `false` requires [manually applied migrations](./deployment-container.md#migrations) and only verifies their history |
| `ENVIRONMENT` | No | `production` | `local` writes readable log lines, every other value JSON |
| `LOG_LEVEL` | No | `warn` | `debug`, `info`, `warn` or `error` |

`server migrate` and `make migrate` need `DATABASE_URL` only.

## Trusted Client

See the [client guide](../apps/client/README.md).
