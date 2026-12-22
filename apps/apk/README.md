# Rolodex for Android

The Android app holds the whole trusted client. The [Python client](../client/README.md) runs inside the app and serves the [web app](../web/README.md) to a WebView on loopback, so filters, links, duplicates and revision checks work as they do on a computer. The app needs Android 13 or later and talks only to your vault.

## Connect a Phone

1. Set a screen lock on the phone.
2. Install the APK. Android asks once whether the source may install apps.
3. Copy the vault key file (`~/.config/rolodex/key` on your computer) to the phone, by cable or another private way.
4. Open Rolodex. Enter the server address and the token, choose the key file and connect.
5. Delete the copied key file from the phone.

The server needs an `https` address with a certificate from a public authority. The app does not read the certificates you add to Android yourself.

After that, a fingerprint or the screen lock opens Rolodex. Contacts are read from the server, so the app needs a connection.

## What Stays on the Phone

| File | Contents | Protection |
| --- | --- | --- |
| `vault` | Server address, token and vault key | A key in the phone's secure hardware that needs a fingerprint or the screen lock each time |
| `summaries` | Contacts without photos and attachments, plus small thumbnails | The vault key |

- The client holds the vault key in memory while Rolodex is unlocked. Lock Rolodex drops it, and so does closing the app.
- Removing the screen lock ends the connection. Connect again with the key file.
- Android backups leave both files out, and the recent apps screen shows no contacts.
- Other apps can reach the loopback port. Every request for contacts needs a session that starts with a random code, and only the app's own page gets that code.
- **Settings > Privacy and Assistant > Disconnect** removes both files.

The app does not write to the phone's contacts. For caller names, use [phone sync](../../docs/phone.md).

## Parts

| Path | Role |
| --- | --- |
| `MainActivity.kt` | WebView, file picker, saving files, links to other apps, back button |
| `Bridge.kt` | Answers the page's requests (`apps/web/src/phone.ts`) and asks for the fingerprint |
| `VaultStore.kt` | Seals the connection with the Android Keystore |
| `Engine.kt`, `rolodex_phone.py` | Runs the Python client through [Chaquopy](https://chaquo.com/chaquopy/) |
| `rolodex/sealing.py`, `rolodex/images.py`, `Photos.kt` | Android's cipher and photo decoder in place of `cryptography` and Pillow, which have no Android builds |

## Build and Test

Install Java 21, Python 3.12 and the Android SDK (`ANDROID_HOME`), then run `make android` from the repository root. The APK lands in `apps/apk/app/build/outputs/apk/release/`. It carries your machine's debug key, so an APK from another machine replaces it only after an uninstall. The Android workflow keeps an APK for every pull request.

The emulator test connects, opens a contact, saves its file, adds a contact, locks, unlocks and disconnects through the screen. It needs KVM, and the client's packages from `make install`.

```sh
pnpm --filter @rolodex/web build
(cd apps/apk && ./gradlew -Pabi=x86_64 :app:assembleRelease)
bash scripts/android-emulator.sh
ROLODEX_APK=apps/apk/app/build/outputs/apk/release/app-release.apk .venv/bin/python apps/apk/test/test_phone.py
```
