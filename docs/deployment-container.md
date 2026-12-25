# Your Own Server

The [image](../apps/api/Dockerfile) runs a static Rust server with the web app inside, as UID and GID `10001`. [`deploy/compose.yml`](../deploy/compose.yml) runs it with its own PostgreSQL, published on loopback.

## Install

You need Docker with Compose, and a checkout of this repository.

```bash
cd deploy
cp .env.sample .env
```

Fill in `DB_PASSWORD`, `AUTH_SETUP_TOKEN` and `AUTH_PUBLIC_URL` in `.env`. `openssl rand -hex 24` makes a good password and token. Then build the server, let it add its secrets, and start it.

```bash
docker compose build
docker compose run --rm --no-deps -T server secrets >> .env
docker compose up --detach
curl --fail http://127.0.0.1:3000/ready
```

Run `secrets` only once. It writes `AUTH_OPAQUE_SETUP` for passwords and `AUTH_ENCRYPTION_KEY` for the names of accounts.

## HTTPS

Browsers only encrypt on pages that came over HTTPS or from `localhost`, so put a reverse proxy with a certificate in front. With [Caddy](https://caddyserver.com) on the same machine this is all.

```caddyfile
rolodex.example.com {
  reverse_proxy 127.0.0.1:3000
}
```

- Give Rolodex a host name of its own. Security keys and passkeys belong to that name and do not work with an IP address.
- Set `AUTH_PUBLIC_URL` in `.env` to this address, such as `https://rolodex.example.com`. A sign-in is made for one address, so a dishonest server cannot pass yours on, and nobody can sign in at another one. Enter the same address in the apps.
- Set `AUTH_TRUSTED_PROXIES` in `.env` to the address that the proxy has inside the network of the containers, usually its gateway (`docker network inspect rolodex_default`). Without it all clients share one limit for failed sign-ins.
- A proxy with a limit for bodies has to allow 26 MB.

A server that only your home network or VPN can reach is safer still.

## Accounts

Open the address in a browser. The first person creates the first account with the `AUTH_SETUP_TOKEN` and becomes the administrator. Further accounts need an invitation from Settings, People, or `AUTH_REGISTRATION`.

Every account is end-to-end encrypted, so an administrator cannot read or recover the contacts of anybody. **Keep the recovery key** that Rolodex shows once. [Encryption and sync](sync.md) says what the server still sees.

## Backups

Back up the database and `.env` together, and keep them apart from the server. The backup holds photos and files too, all encrypted.

```bash
docker compose exec -T postgres pg_dump --username rolodex --format custom rolodex > rolodex.backup
```

To restore, start with an empty database volume and the old `.env`.

```bash
docker compose up --detach --wait postgres
docker compose exec -T postgres pg_restore --username rolodex --dbname rolodex --exit-on-error < rolodex.backup
docker compose exec -T postgres psql --username rolodex --dbname rolodex \
  --command "UPDATE histories SET id = gen_random_uuid()"
docker compose up --detach
```

The `UPDATE` makes every device read all contacts again, so that it shows what the backup has. What changed after the backup is gone. `scripts/test-deployment.sh` runs these steps with made-up data in CI.

### Recheck access after a restore

Keep the restored server behind a private connection or a maintenance page until access is reviewed.
A backup can bring back signed-out sessions, revoked personal access tokens, older password
credentials, and accounts or permissions removed after the backup.

1. With an authorized administrator on the private endpoint, compare the account list and roles
   with the intended current list. Use the RSAuth administrator endpoint
   (`PATCH /api/admin/users/{id}`) to disable accounts that should no longer have access and
   reapply role changes. Disable restored pending or invited accounts that are no longer approved.
   Keep registration closed during recovery.
2. Reset any password that was replaced after the backup or may no longer be trusted. Use
   **Settings > People** for administrator enrollment and have the owner set a fresh password.
   The administrator can change their own password from their account settings. Keep vault
   recovery keys available so affected people can still unlock their contacts.
3. For each retained account, sign in through the private endpoint, revoke all other sessions
   from the Devices list. Where RSAuth personal access tokens are enabled, use
   `GET /api/auth/tokens` and `DELETE /api/auth/tokens/{id}` to revoke every restored token.
   Session revocation alone leaves personal access tokens valid. Sign out to revoke the
   session used for recovery too.
4. Sign in again with an intended account and check that its vault opens. From a separate
   client, verify that an old session and any old service tokens you can safely test are
   denied. Check that removed accounts cannot sign in and that intended roles and invitations
   match the recovery checklist before reopening the reverse proxy. Issue fresh service tokens
   only where needed.

## Migrations

By default (`AUTO_MIGRATE=true`), startup applies pending migrations under a PostgreSQL advisory lock before listening. Back up the database before upgrading. To apply them as a separate step, run this.

```bash
docker compose run --rm server migrate
```

With `AUTO_MIGRATE=false` the server only checks at startup that the applied migrations match its own. Missing history, a mismatch or a database failure stops startup.

## Operation

| Probe | Path |
| --- | --- |
| Liveness | `GET /health` |
| Readiness | `GET /ready` returns `503` while PostgreSQL or a required column is unavailable |

The image has no shell or HTTP client, so the health check of Compose runs `/server probe`, which asks `/ready`.

The server closes a connection that has not sent its request headers within 10 seconds, and holds at most 1,024 connections at once. It answers `408` when a request takes longer than 30 seconds, or 10 minutes for contacts and files.

On `SIGTERM` it stops accepting connections, gives open requests 8 seconds to finish, drops the rest and closes the database pool. `docker stop` kills a container after 10 seconds, so raise its `--time` together with `Limits::shutdown` in `apps/api/src/helpers/serve.rs`.

The logs have the method, route, status, time taken, request id, account id and how much was stored. They never have a record, a password or a token.
