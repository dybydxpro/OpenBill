# OpenBilling mobile (Android and iOS)

The phone and tablet app runs the **same UI and business logic** as the
desktop app (`../ui`, `../core`). This crate only contains the platform entry
points and the packaging files.

| File | Purpose |
|------|---------|
| `src/lib.rs` | `android_main` (Android entry point) and `run()` shared by all platforms |
| `launcher/` | Package `openbilling-mobile`: the iOS executable. On Windows, macOS or Linux it opens a phone-sized preview. Kept separate because cargo-apk can't package a binary |
| `src/android.rs`, `src/android/*.rs` | Android storage access, the biometric prompt and the system file picker (JNI) |
| `java/` | `BiometricBridge.java` and `FilePickerBridge.java`, compiled to a `.dex` by `build.rs` and loaded at runtime (`src/android/dex.rs`) |
| `android/res` | Android launcher icons |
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
  - **iOS:** everything goes through the OpenBilling folder below.

  | Platform | Database (private) | App folder (you can reach it) |
  |----------|--------------------|----------------------------------------|
  | Android  | `Android/data/com.openbilling.app/files` | `Android/data/com.openbilling.app/files/OpenBilling` (open it with a USB connection or `adb pull`) |
  | iOS      | `Library/Application Support/OpenBilling` | Files app → On My iPhone → OpenBilling |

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
  under Backup & settings, or with "Skip" during first-run setup. The app is a
  NativeActivity with no Java code, so `java/BiometricBridge.java` is compiled
  to a `.dex` at build time and loaded with `InMemoryDexClassLoader`. iOS
  (Face ID / Touch ID) is not implemented yet.

## Preview on a computer

```sh
cargo run -p openbilling-mobile                   # phone-sized window, data in ./mobile-preview-data
OPENBILLING_DATA_DIR=./demo-data cargo run -p openbilling-mobile
```

## Android

One-time setup:

1. Install the Rust targets and `cargo-apk`:

   ```sh
   rustup target add aarch64-linux-android x86_64-linux-android
   cargo install cargo-apk
   ```

2. Install the Android SDK (Android Studio, or `sdkmanager`) with
   `platforms;android-35`, build-tools, and `ndk;29.0.14206865`
   (Android Studio: SDK Manager > SDK Tools > NDK (Side by side)), plus a
   JDK 17 or newer (`JAVA_HOME` set, or `javac` on PATH). `build.rs` uses
   `javac` and the build-tools' d8 to compile the biometric bridge.

3. Set the environment variables. `cargo apk` fails with
   `Android NDK is not found` if `ANDROID_NDK_ROOT` is missing.

   Linux / macOS (add to your shell profile):

   ```sh
   export ANDROID_HOME=$HOME/Android/Sdk
   export ANDROID_NDK_ROOT=$ANDROID_HOME/ndk/29.0.14206865
   ```

   Windows (PowerShell, persists for your user):

   ```powershell
   $sdk = "$env:LOCALAPPDATA\Android\Sdk"
   [Environment]::SetEnvironmentVariable("ANDROID_HOME", $sdk, "User")
   [Environment]::SetEnvironmentVariable("ANDROID_NDK_ROOT", "$sdk\ndk\29.0.14206865", "User")
   ```

   Open a **new** terminal (restart VS Code if you use its terminal) so the
   variables take effect. Check with `echo $env:ANDROID_NDK_ROOT`.

NDK 29 supports API levels up to 35, so the app targets API 35. `cargo-apk`
ignores SDK platform folders it can't parse, such as `android-36.1`.

Build and install (run these in `mobile/`):

```sh
cargo apk run                                  # phone over USB (arm64)
cargo apk run --target x86_64-linux-android    # emulator
cargo apk build                                # debug APK in target/debug/apk/
cargo apk build --release                      # release APK in target/release/apk/
```

### Run on the emulator

1. Create a virtual phone once: Android Studio > Device Manager > Create
   Virtual Device, with an x86_64 system image of Android 8 (API 26) or newer.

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

3. Build, install and start the app (in `mobile/`):

   ```sh
   cargo apk run --target x86_64-linux-android            # debug build
   cargo apk run --release --target x86_64-linux-android  # release build, signed with your key
   ```

   The `--target` is required: the emulator is x86_64, and a plain build is
   arm64 only. The first x86_64 build compiles everything for that
   architecture and takes several minutes; later runs only rebuild what
   changed.

If the install fails with `INSTALL_FAILED_UPDATE_INCOMPATIBLE`, the emulator
already has a build signed with the other key (debug and release builds use
different keys). Remove it first; this also deletes the app's data on the
emulator:

```sh
adb uninstall com.openbilling.app
```

To try biometric unlock on the emulator: set a screen lock (`adb shell
locksettings set-pin 1111`), enrol a fingerprint in Settings > Security
while sending `adb emu finger touch 1` for each touch, then use the same
command when the app's prompt appears.

### Release signing key

Debug builds are signed automatically, but release builds need your own key.
Without one, `cargo apk build --release` compiles everything and then stops
with `Configure a release keystore via [package.metadata.android.signing.release]`.
Create the key once, outside the repository, and pass it to cargo-apk through
environment variables, so no key path or password ends up in git.

1. Create the keystore (`keytool` comes with the JDK). It asks for a
   password. Use **letters and digits only**: on Windows the password is
   passed through `apksigner.bat`, which mangles `%`, `^`, `&` and `!`.

   ```sh
   keytool -genkeypair -keystore ~/.android/openbilling-release.keystore -storetype PKCS12 -alias openbilling -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=OpenBilling"
   ```

   ```powershell
   keytool -genkeypair -keystore "$env:USERPROFILE\.android\openbilling-release.keystore" -storetype PKCS12 -alias openbilling -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=OpenBilling"
   ```

2. Set **both** variables (cargo-apk refuses a release keystore without its
   password).

   Linux / macOS (add to your shell profile):

   ```sh
   export CARGO_APK_RELEASE_KEYSTORE=$HOME/.android/openbilling-release.keystore
   export CARGO_APK_RELEASE_KEYSTORE_PASSWORD=your-password
   ```

   Windows (PowerShell, persists for your user; then open a new terminal):

   ```powershell
   [Environment]::SetEnvironmentVariable("CARGO_APK_RELEASE_KEYSTORE", "$env:USERPROFILE\.android\openbilling-release.keystore", "User")
   [Environment]::SetEnvironmentVariable("CARGO_APK_RELEASE_KEYSTORE_PASSWORD", "your-password", "User")
   ```

3. Back up the keystore file and its password. Android installs an update
   over an existing install only if both are signed with the same key. With a
   new key, users have to uninstall first, which deletes the app's database.

Then run `cargo apk build --release` again. Compiled code is cached, so
after a failed signing step only the packaging runs again.

`build_targets` in `Cargo.toml` is arm64 (`aarch64-linux-android`) only, which
covers phones. Each extra ABI is a complete second build and doubles the APK,
so x86_64 (emulator, some Chromebooks) is built only when you pass
`--target x86_64-linux-android`; add it to `build_targets` if a release
should include it. 32-bit ARM (armeabi-v7a) isn't supported: Slint's Skia
renderer has no prebuilt binaries for it, and Google Play requires 64-bit
builds anyway.

**Size and build time.** A debug APK is about 130 MB: the code is
unoptimised, although dependencies carry no debug info and the library is
stripped of debug sections (`strip = "strip"` above). A release APK is about
20 MB; use `--release` for anything you install for real or share. The first
build compiles every dependency for Android and takes several minutes (more
for `--release`, which uses LTO). After that only changed crates rebuild, so
keep the `target/` folder between builds. Debug builds are signed with
`~/.android/debug.keystore`.

If the app closes on start, read
`adb shell cat /sdcard/Android/data/com.openbilling.app/files/crash.log`.

## iOS (requires a Mac with Xcode)

Not built or tested yet, because this needs macOS.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
brew install xcodegen
cd mobile/ios && xcodegen generate && open OpenBilling.xcodeproj
```

Select your team under *Signing & Capabilities*, then run on a simulator or a
device. A post-compile script builds `openbilling-mobile` for the right Rust
target and uses it as the app executable.

## Next steps

- Use the system picker on Android for the remaining files too (reports,
  template import/export, backups), which would make "All files access"
  unnecessary; `FilePickerBridge` already supports any MIME type.
- Share sheet, and the iOS document picker (`UIDocumentPickerViewController`),
  so files can go straight to email, Drive or iCloud. This needs a small
  amount of Swift glue on iOS.
- Open PDFs in the system viewer from inside the app.
