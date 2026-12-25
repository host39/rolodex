# Environment Variables

`make setup` copies `apps/api/.env.sample` to `apps/api/.env.local` and adds fresh secrets. A real server reads `deploy/.env` ([container deployment](deployment-container.md)).

Rust binaries read the process environment only. `scripts/with-env.sh <file> <command>` loads a file first (variables already set in the shell win), which is how `make dev`, `make migrate` and the [database tests](../CLAUDE.md#local-checks) use `apps/api/.env.local`. Blank values count as unset.

Invalid or missing variables stop the process with a dotted key and every offending name, for example `api.config.env.invalid PORT`.

## Server

| Variable | Default | Description |
| --- | --- | --- |
| `ENVIRONMENT` | none, `production` in Compose | `local` writes readable log lines and turns off TLS to the database, every other environment writes JSON |
| `HOST`, `PORT` | `127.0.0.1`, `3000` | Where the server listens. The image listens on `0.0.0.0` inside its container |
| `LOG_LEVEL` | `info` | `debug`, `info`, `warn` or `error` |
| `WEB_DIR` | none, set in the image | Folder with the built web app. Without it the server only has its API |
| `ACCOUNT_STORAGE_MB` | `2048` | Most that one account can store, photos and files included |
| `CORS_ALLOWED_ORIGINS` | none | Exact origins of web apps on other hosts, separated by commas |
| `AUTO_MIGRATE` | `true` | Apply pending migrations before listening. `false` requires [manually applied migrations](deployment-container.md#migrations) and only verifies their history |

## Database

| Variable | Default | Description |
| --- | --- | --- |
| `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`, `DB_PASSWORD` | set by Compose except the password | The PostgreSQL database |
| `DB_SSL`, `DB_SSL_ROOT_CERT` | on outside `local` | Encrypts the connection to the database and checks its certificate |

`server migrate` and `make migrate` need these only.

## Sign-In

RSAuth describes [every `AUTH_` setting](https://github.com/atb00ker/rsauth/blob/main/docs/integration.md#4-configure). These matter for Rolodex.

| Variable | Default | Description |
| --- | --- | --- |
| `AUTH_PUBLIC_URL` | none, required | The address that people open and enter in the apps, without a path. It needs `https`, except for this computer (`http://localhost:3000`). A sign-in is made for this address, and nobody can sign in at another one |
| `AUTH_OPAQUE_SETUP`, `AUTH_ENCRYPTION_KEY` | none | Written by `server secrets`, once. With another setup nobody can sign in with a password anymore |
| `AUTH_SETUP_TOKEN` | none | Needed for the first account, which becomes the administrator. The sample's value is refused outside `local` |
| `AUTH_METHODS` | `password` | The web app signs in with a password and needs `password` here |
| `AUTH_REGISTRATION` | `off` | Who may create further accounts: `off`, `pending` (an administrator approves) or `open` |
| `AUTH_TRUSTED_PROXIES` | none | The address of the reverse proxy, so that limits for failed sign-ins count each client |

The server does not start with an `AUTH_` setting that does nothing, for example one of a sign-in method that is off.

The key vault (`AUTH_VAULT`) is always on, because every account is encrypted.
