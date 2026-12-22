# Rolodex Native

What the installed apps give the web app that a browser does not have. Each app is a Tauri 2 shell around the same page, and the page asks through the plugin `shell` ([`shell.ts`](../../apps/web/src/shell.ts)).

| Command | Answer |
| --- | --- |
| `send` | A request to the API of the person's server, over TLS that prefers a post-quantum key exchange. Plain HTTP only works on the machine itself |
| `keep`, `recall`, `forget` | One secret in the secret store of the system, the session with the key |
| `save` | Puts a file where the person wants it |
| `visit` | Opens a link in another app |
| `paint` | Gives the bars of the phone the color of the page |
| `allowed`, `allow`, `names`, `name`, `unname`, `clear` | The [caller names](../../apps/apk/README.md#caller-names) among the phone's own contacts, only on Android |

Encryption, contacts and storage stay in the page, where they run like in a browser ([`packages/client`](../client/src/lib.rs)). This package sees contacts only encrypted. Caller names go straight to the Kotlin part of the Android app.

`Cargo.toml` is also the root of the apps' own Cargo workspace, because they need WebKitGTK or the Android NDK and the server does not. `make native-check` formats, lints and tests it. On Debian and Ubuntu it needs `libwebkit2gtk-4.1-dev`.
