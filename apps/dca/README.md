# Rolodex for Linux

The [web app](../web/README.md) in a window of its own. It brings the page with it, so nobody who controls the server can change what runs on your computer. It talks only to the server that you enter.

## Start

1. Install the package with `sudo apt install ./Rolodex_*.deb`.
2. Open Rolodex, enter the address of your server, and sign in.

The server needs an `https` address, or runs on the same computer.

The list, search and contacts work without a connection, and [changes wait](../../docs/sync.md#without-a-connection). Photos and files load when they are opened.

## What Stays on the Computer

| Where | Contents | Protection |
| --- | --- | --- |
| Storage of the page, in `~/.local/share/com.host39.rolodex` | The same encrypted copy as in a browser, and the address of the server | The account's key |
| Password store, such as GNOME Keyring or KWallet | The session and the account's key | Your desktop's sign-in |

- While Rolodex stays unlocked, closing and opening it asks for nothing. Every program that you run can ask the open password store for the key.
- **Locking forgets the key**, also when it happens after some minutes without input. Change the minutes, or turn **Stay Unlocked on This Computer** off, under **Settings > Account and Encryption**.
- Without a password store, each start needs a sign-in.
- Signing out deletes both.

Security keys do not work in this window, so unlock with another way when you sign in.

## Assistant

An assistant on your computer can look up contacts over MCP and suggest changes. Choose the contacts, 25 at most, and the fields under **Settings > Assistant**. Then add this command to your assistant as an MCP server.

```json
{
  "mcpServers": {
    "rolodex": { "command": "rolodex", "args": ["mcp"] }
  }
}
```

| Tool | Answer |
| --- | --- |
| `search` | Id, revision and name of the shared contacts whose shared fields hold the words |
| `lookup` | The shared fields of one contact |
| `propose` | A checked suggestion. Nothing is saved before you open it in **Review** and use it |

For GitHub Copilot in VS Code, run **MCP: Open User Configuration** from the
Command Palette and add Rolodex under `servers` in the user `mcp.json`.

```json
{
  "servers": {
    "rolodex": { "type": "stdio", "command": "rolodex", "args": ["mcp"] }
  }
}
```

Run VS Code and Rolodex on the same Linux computer, and use the absolute path
to the installed executable if VS Code cannot find it. In Copilot Chat, enable
Rolodex's tools and ask for a contact you shared. If you have a candidate value
for a missing field, ask Copilot to propose it, then compare it under **Review**
before using it. For a photo from your gallery, save the image locally and use
the contact's **Choose Photo** dialog.

- **The company behind the assistant can read and keep what is shared.** Choose as little as you need.
- Notes, relationships, photos and files are never shared.
- It works while Rolodex is open and unlocked. `rolodex mcp` has neither the key nor a contact. It asks the window through a socket in `$XDG_RUNTIME_DIR/rolodex` that only your own programs reach.
- The choice stays on this computer, and signing out forgets it.

## Parts

| Path | Role |
| --- | --- |
| [`packages/native`](../../packages/native/README.md) | Requests to the server, password store, saving files, links |
| `src/assistant.rs` | The socket. The page answers, by the [rules](../../packages/domain/src/assistant.rs) for what is shared |
| `src/mcp.rs` | The tools of `rolodex mcp` |

## Build and Test

Install `libwebkit2gtk-4.1-dev` on Debian or Ubuntu, then run `make deb` from the repository root. The package lands in `packages/native/target/release/bundle/deb/`. The [workflow](../../.github/workflows/apps.yml) keeps one for every pull request.

The test uses the real window on a small desktop of its own, next to a browser, both with a real server. It needs Postgres and the packages `webkit2gtk-driver`, `xvfb`, `dbus`, `gnome-keyring` and `xdotool`.

```sh
make wasm && pnpm --filter @rolodex/web build
cargo build --manifest-path packages/native/Cargo.toml -p rolodex-dca --features custom-protocol
bash scripts/linux-desktop.sh pnpm --filter @rolodex/web test:linux
bash scripts/linux-desktop.sh cargo test --manifest-path packages/native/Cargo.toml -p rolodex-native -- --ignored
```
