# OpenBilling mobile (Android and iOS)

The phone and tablet app runs the **same UI and business logic** as the
desktop app (`../ui`, `../core`). This crate only contains the platform entry
points and the packaging files.

| File | Purpose |
|------|---------|
| `src/lib.rs` | `android_main` (Android entry point) and `run()` shared by all platforms |
| `launcher/` | Package `openbilling-mobile`: the iOS executable. On Windows, macOS or Linux it opens a phone-sized preview. Kept separate because cargo-apk can't package a binary |
| `src/android.rs`, `src/android/biometric.rs` | Android storage access and the biometric prompt (JNI) |
| `java/` | `BiometricBridge.java`, compiled to a `.dex` by `build.rs` and loaded at runtime |
| `android/res` | Android launcher icons |
| `ios/` | XcodeGen project, `Info.plist` and app icon for iOS |

## How mobile differs from desktop

- **Files:** phones have no save/open dialogs that a Rust app can use without
  Java or Swift glue code. Instead, invoices, CSV reports, template exports and
  backups are written to an **OpenBilling folder**. Importing a template or
  restoring a backup shows an in-app list of the matching files in that folder.

  | Platform | Database (private) | OpenBilling folder (you can reach it) |
  |----------|--------------------|----------------------------------------|
  | Android  | app internal storage | `Android/data/com.openbilling.app/files/OpenBilling` (open it with a USB connection or `adb pull`) |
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
- **Biometric unlock (Android 9+):** after the PIN and recovery key are set
  up, the app offers fingerprint / face unlock (strong biometrics only). The
  sign-in screen then opens the system prompt on start, with "Use fingerprint
  or face" and the PIN pad as fallbacks. A biometric sign-in also clears a PIN
  lockout. Turn it on or off under Backup & settings. The app is a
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

To try biometric unlock on the emulator: set a screen lock (`adb shell
locksettings set-pin 1111`), enrol a fingerprint in Settings > Security
while sending `adb emu finger touch 1` for each touch, then use the same
command when the app's prompt appears.

If the app closes on start, read
`adb shell run-as com.openbilling.app cat files/crash.log`.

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

- Share sheet and system file picker (Android Storage Access Framework,
  `UIDocumentPickerViewController`) so files can go straight to email, Drive
  or iCloud. This needs a small amount of Java or Swift glue.
- Open PDFs in the system viewer from inside the app.
