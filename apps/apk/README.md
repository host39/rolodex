# Rolodex for Android

The [web app](../web/README.md) in an app of its own, for Android 13 or later. It brings the page with it, so nobody who controls the server can change what runs on the phone. It talks only to the server that you enter.

## Start

1. Set a screen lock on the phone.
2. Install the APK. Android asks once whether the source may install apps.
3. Open Rolodex, enter the address of your server, and sign in.
4. Approve with your fingerprint or the screen lock. From then on, that opens Rolodex.

The server needs an `https` address. Certificates count that the phone trusts, those that you added to Android included.

The list, search and contacts work without a connection, and [changes wait](../../docs/sync.md#without-a-connection). Photos and files load when they are opened.

## What Stays on the Phone

| Where | Contents | Protection |
| --- | --- | --- |
| Storage of the page | The same encrypted copy as in a browser, and the address of the server | The account's key |
| `secret` | The session and the account's key | A key in the phone's secure hardware that needs a fingerprint or the screen lock each time |

- The app holds the key in memory while it is unlocked. Locking or closing Rolodex drops it.
- Without a screen lock, or after **Settings > Account and Encryption > Unlock With Fingerprint or Screen Lock** is turned off, `secret` is not written, and each start needs a sign-in. Removing the screen lock makes it unreadable.
- Android backups leave everything out, and the recent apps screen shows no contacts.
- Signing out deletes both.

The WebView of Android has no security keys, so unlock with another way when you sign in.

## Parts

| Path | Role |
| --- | --- |
| [`packages/native`](../../packages/native/README.md) | Requests to the server |
| `gen/android/…/ShellPlugin.kt` | The secret, saving files, links to other apps, and the certificates of the phone |
| `gen/android/…/SecretStore.kt` | Seals the secret with the Android Keystore |
| `gen/android/…/MainActivity.kt` | Bars, back button, recent apps |

The rest of `gen/android` comes from `tauri android init`.

## Build and Test

Install Java 21, the Android SDK (`ANDROID_HOME`) and its NDK (`NDK_HOME`), and the Rust target `aarch64-linux-android`. Then run `make apk` from the repository root. The APK lands in `gen/android/app/build/outputs/apk/universal/release/`. It carries your machine's debug key, so an APK from another machine replaces it only after an uninstall. The [workflow](../../.github/workflows/apps.yml) keeps an APK for every pull request.

The test uses the app on an emulator next to a browser, both with a real server. It signs in, saves a file, edits without a connection, unlocks and signs out. It needs KVM and Postgres, and the Rust target `x86_64-linux-android`.

```sh
make wasm && pnpm --filter @rolodex/web build
pnpm --filter @rolodex/apk tauri android build --apk --target x86_64 --features testing
bash scripts/android-emulator.sh
ROLODEX_APK="$PWD/apps/apk/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk" \
  pnpm --filter @rolodex/web test:android
```
