# OpenBill mobile (Android and iOS)

The phone and tablet app runs the **same UI and business logic** as the
desktop app (`../ui`, `../core`). This crate only contains the platform entry
points and the packaging files.

| File | Purpose |
|------|---------|
| `src/lib.rs` | `android_main` (Android entry point) and `run()` shared by all platforms |
| `launcher/` | Package `OpenBill-mobile`: the iOS executable. On Windows, macOS or Linux it opens a phone-sized preview. Kept separate because the APK only holds the library |
| `src/android.rs`, `src/android/*.rs` | Android storage access, the biometric prompt, the system file picker and Google Drive sign-in (JNI) |
| `java/` | `BiometricBridge.java`, `FilePickerBridge.java` and `GoogleDriveBridge.java`, compiled into the APK and loaded through the activity's class loader (`src/android/dex.rs`) |
| `android/` | Gradle project that builds the APK: `app/build.gradle.kts` (runs cargo, Google Play services), `app/src/main/AndroidManifest.xml`, and the launcher icons in `res/` |
| `ios/` | XcodeGen project, `Info.plist` and app icon for iOS |

## How mobile differs from desktop

- **Files:**
  - **Android, system dialogs:** choosing a logo opens Android's own file
    picker (photos, Downloads, Drive and other apps), and saving an invoice
    PDF opens the system "Save as" screen, where the user picks the folder
    and can rename the file. Neither needs a storage permission.
    `java/FilePickerBridge.java` starts them; the app is a NativeActivity
    that ignores activity results, so the bridge adds a headless Fragment to
    receive them. A picked file is copied to the app's cache before use.
  - **Android, everything else:** CSV reports and template exports are saved
    to **Internal storage > Download**, and backups go to a folder chosen in
    the in-app browser. Importing a template or restoring a backup also uses
    the in-app browser of the whole internal storage (it starts in Download,
    with shortcuts to Pictures, Camera, Documents and the app folder). These
    need "All files access": the first time, the app opens that Android
    setting. Until it is allowed, files go to and come from the app folder
    only.
  - **iOS:** everything goes through the OpenBill folder below.

  | Platform | Database (private) | App folder (you can reach it) |
  |----------|--------------------|----------------------------------------|
  | Android  | `Android/data/com.OpenBill.app/files` | `Android/data/com.OpenBill.app/files/OpenBill` (open it with a USB connection or `adb pull`) |
  | iOS      | `Library/Application Support/OpenBill` | Files app → On My iPhone → OpenBill |

- **Navigation:** on phone-width screens a bottom tab bar replaces the
  sidebar. It has five tabs (Home, Orders, Invoices, Clients, More), and More
  opens a sheet with Templates, Reports, Backup & settings and Lock.
- **Android Back button:** Back closes the open sheet or dialog first, then
  steps back a page (an order goes back to Orders, other pages go back to
  Home). Only Back on Home or on the sign-in screen leaves the app.
- **Layout:** the UI keeps clear of the status bar, notch and gesture bar
  (safe-area insets), and the content shrinks while the on-screen keyboard is
  open so the focused field stays reachable.
- **Clipboard:** "Copy key" uses Slint's own clipboard, which works on
  Android and iOS as well.
- **Biometric unlock (Android 9+):** on by default once a PIN exists, on
  phones with a fingerprint or face set up (strong biometrics only). The
  sign-in screen opens the system prompt by itself, at start and after every
  lock, with "Use fingerprint or face" and the PIN pad as fallbacks. If
  Android closes the prompt because it opened too early, the app reopens it
  (up to 3 times). A biometric sign-in also clears a PIN lockout. Turn it off
  under Backup & settings, or with "Skip" during first-run setup. The UI is a
  NativeActivity, so `java/BiometricBridge.java` shows the system prompt and
  reports back to Rust. iOS (Face ID / Touch ID) is not implemented yet.
- **Google Drive (Android):** sign-in goes through the phone's Google
  account with Google Play services (`java/GoogleDriveBridge.java`, which
  uses `AuthorizationClient`). The first time, Google shows its account
  chooser and asks the user to allow access to "files created by OpenBill".
  After that, tokens come silently, so automatic backups upload without
  asking. The app stores no Google password or refresh token. Phones without
  Google Play services can still back up to a folder.

## Preview on a computer

```sh
cargo run -p OpenBill-mobile                   # phone-sized window, data in ./mobile-preview-data
OpenBill_DATA_DIR=./demo-data cargo run -p OpenBill-mobile
```

## Android

The APK is built by Gradle from `android/`. Gradle runs cargo to build the
Rust library (`libOpenBill.so`) with the NDK's compilers, compiles the Java
bridges in `java/`, and adds Google Play services for Google Drive sign-in.

One-time setup:

1. Install the Rust targets (the emulator one only if you use the emulator):

   ```sh
   rustup target add aarch64-linux-android     # phones
   rustup target add x86_64-linux-android      # emulator
   ```

2. Install the Android SDK (Android Studio, or `sdkmanager`) with
   `platforms;android-35`, build-tools, and `ndk;29.0.14206865`
   (Android Studio: SDK Manager > SDK Tools > NDK (Side by side)), plus a
   JDK 17 or newer (`JAVA_HOME` set). NDK 29 supports API levels up to 35, so
   the app targets API 35.

3. Tell Gradle where the SDK is: set `ANDROID_HOME`, or put
   `sdk.dir=/path/to/Android/Sdk` in `android/local.properties` (git ignores
   that file; Android Studio writes it when you open `mobile/android`).

   Linux / macOS (add to your shell profile):

   ```sh
   export ANDROID_HOME=$HOME/Android/Sdk
   ```

   Windows (PowerShell, persists for your user; then open a new terminal):

   ```powershell
   [Environment]::SetEnvironmentVariable("ANDROID_HOME", "$env:LOCALAPPDATA\Android\Sdk", "User")
   ```

   `cargo` must be on the `PATH` of whatever runs Gradle. A terminal has it;
   Android Studio started from a desktop shortcut may not.

Build and install (run these in `mobile/android`; on Windows use
`.\gradlew.bat` instead of `./gradlew`):

```sh
./gradlew installDebug                      # phone over USB (arm64)
./gradlew installDebug -PrustAbis=x86_64    # emulator
./gradlew assembleDebug                     # debug APK in app/build/outputs/apk/debug/
./gradlew assembleRelease                   # release APK in app/build/outputs/apk/release/
```

`install*` only installs; start the app from its icon or with
`adb shell am start -n com.OpenBill.app/android.app.NativeActivity`. The
first run downloads Gradle, the Android Gradle plugin and Google Play
services. `-PrustAbis` picks the ABIs (default `arm64-v8a`; for both,
`-PrustAbis=arm64-v8a,x86_64`). Each ABI is a complete Rust build. 32-bit
ARM (armeabi-v7a) isn't supported: Slint's Skia renderer has no prebuilt
binaries for it, and Google Play requires 64-bit builds anyway.

Google Drive backups need an Android OAuth client in Google Cloud for the key
that signs the APK; see [Google Drive setup](../README.md#google-drive-setup).
Everything else works without it.

### Run on the emulator

1. Create a virtual phone once: Android Studio > Device Manager > Create
   Virtual Device, with an x86_64 system image of Android 8 (API 26) or newer.
   For Google Drive, pick an image that includes Google Play and sign in to a
   Google account on it.

2. Start it. Pressing ▶ next to it in Device Manager works, or from a
   terminal (list the names first, then start one):

   Windows (PowerShell):

   ```powershell
   & "$env:LOCALAPPDATA\Android\Sdk\emulator\emulator.exe" -list-avds
   & "$env:LOCALAPPDATA\Android\Sdk\emulator\emulator.exe" -avd Medium_Phone_API_37.0
   ```

   Linux / macOS:

   ```sh
   $ANDROID_HOME/emulator/emulator -list-avds
   $ANDROID_HOME/emulator/emulator -avd Medium_Phone_API_37.0
   ```

   Leave that window open. In a second terminal, wait until the emulator
   is ready:

   ```sh
   adb wait-for-device
   adb devices          # lists emulator-5554   device
   ```

3. Build and install the app (in `mobile/android`), then start it from its
   icon:

   ```sh
   ./gradlew installDebug -PrustAbis=x86_64      # debug build
   ./gradlew installRelease -PrustAbis=x86_64    # release build, signed with your key
   ```

   `-PrustAbis=x86_64` is required: the emulator is x86_64, and a plain build
   is arm64 only. The first x86_64 build compiles everything for that
   architecture and takes several minutes; later runs only rebuild what
   changed.

If the install fails with `INSTALL_FAILED_UPDATE_INCOMPATIBLE`, the emulator
already has a build signed with another key (debug and release builds use
different keys, and builds made with cargo-apk before the move to Gradle may
differ too). Remove it first; this also deletes the app's data on the
emulator:

```sh
adb uninstall com.OpenBill.app
```

To try biometric unlock on the emulator: set a screen lock (`adb shell
locksettings set-pin 1111`), enrol a fingerprint in Settings > Security
while sending `adb emu finger touch 1` for each touch, then use the same
command when the app's prompt appears.

### Release signing key

Debug builds are signed with `~/.android/debug.keystore` automatically, but
release builds need your own key. Without one, `assembleRelease` makes an
unsigned APK (`app-release-unsigned.apk`) that Android won't install. Create
the key once, outside the repository, and pass it to Gradle through
environment variables, so no key path or password ends up in git. (The
variable names are the ones the earlier cargo-apk build used, so an existing
setup keeps working.)

1. Create the keystore (`keytool` comes with the JDK). It asks for a
   password.

   ```sh
   keytool -genkeypair -keystore ~/.android/OpenBill-release.keystore -storetype PKCS12 -alias OpenBill -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=OpenBill"
   ```

   ```powershell
   keytool -genkeypair -keystore "$env:USERPROFILE\.android\OpenBill-release.keystore" -storetype PKCS12 -alias OpenBill -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=OpenBill"
   ```

2. Set both variables.

   Linux / macOS (add to your shell profile):

   ```sh
   export CARGO_APK_RELEASE_KEYSTORE=$HOME/.android/OpenBill-release.keystore
   export CARGO_APK_RELEASE_KEYSTORE_PASSWORD=your-password
   ```

   Windows (PowerShell, persists for your user; then open a new terminal):

   ```powershell
   [Environment]::SetEnvironmentVariable("CARGO_APK_RELEASE_KEYSTORE", "$env:USERPROFILE\.android\OpenBill-release.keystore", "User")
   [Environment]::SetEnvironmentVariable("CARGO_APK_RELEASE_KEYSTORE_PASSWORD", "your-password", "User")
   ```

   A keystore with one key needs nothing else. If it holds several keys, set
   `OPENBILL_KEY_ALIAS` to the one to use (and `OPENBILL_KEY_PASSWORD` if the
   key's password differs from the keystore's).

3. Back up the keystore file and its password. Android installs an update
   over an existing install only if both are signed with the same key. With a
   new key, users have to uninstall first, which deletes the app's database.
   Google Drive is tied to the key too (step 4 of
   [Google Drive setup](../README.md#google-drive-setup)).

**Size and build time.** SIZE_NOTE The first build compiles every
dependency for Android and takes several minutes (more for release, which
uses LTO). After that only changed crates rebuild, so keep the workspace
`target/` folder between builds. Gradle strips debug sections from the
library when it packages the APK.

If the app closes on start, read
`adb shell cat /sdcard/Android/data/com.OpenBill.app/files/crash.log`.

## iOS (requires a Mac with Xcode)

Not built or tested yet, because this needs macOS.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
brew install xcodegen
cd mobile/ios && xcodegen generate && open OpenBill.xcodeproj
```

Select your team under *Signing & Capabilities*, then run on a simulator or a
device. A post-compile script builds `OpenBill-mobile` for the right Rust
target and uses it as the app executable.

## Next steps

- Use the system picker on Android for the remaining files too (reports,
  template import/export, backups), which would make "All files access"
  unnecessary; `FilePickerBridge` already supports any MIME type.
- Share sheet, and the iOS document picker (`UIDocumentPickerViewController`),
  so files can go straight to email, Drive or iCloud. This needs a small
  amount of Swift glue on iOS.
- Open PDFs in the system viewer from inside the app.
- Google Drive on iOS (Google Sign-In for iOS, or the browser flow the
  desktop app uses). Until then the Google Drive card says Drive isn't
  available there.
- Automatic backups while the app is closed (Android `WorkManager`). They
  run only while the app is open now.
