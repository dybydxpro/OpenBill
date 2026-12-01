//! Android only: compiles `java/` (the biometric prompt and file picker
//! bridges) into `$OUT_DIR/classes.dex`, which `src/android/dex.rs` embeds and
//! loads at runtime.
//!
//! Needs a JDK (`JAVA_HOME`, or `javac`/`java` on PATH) and the Android SDK
//! (`ANDROID_HOME`) with an `android-35` platform and build-tools (for d8).

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const JAVA_DIR: &str = "java";
const PLATFORM: &str = "android-35";
const MIN_API: &str = "26";

fn main() {
    println!("cargo:rerun-if-changed=java");
    println!("cargo:rerun-if-env-changed=ANDROID_HOME");
    println!("cargo:rerun-if-env-changed=ANDROID_SDK_ROOT");
    println!("cargo:rerun-if-env-changed=JAVA_HOME");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let sdk = android_sdk();
    let android_jar = sdk.join("platforms").join(PLATFORM).join("android.jar");
    if !android_jar.exists() {
        fail(&format!(
            "{} not found. Install the \"Android SDK Platform 35\" package.",
            android_jar.display()
        ));
    }
    let d8_jar = latest_build_tools(&sdk).join("lib").join("d8.jar");

    let classes = out.join("classes");
    let _ = std::fs::remove_dir_all(&classes);
    std::fs::create_dir_all(&classes).unwrap();

    let mut sources = Vec::new();
    collect_files(Path::new(JAVA_DIR), "java", &mut sources);
    run(
        Command::new(jdk_tool("javac"))
            .args(["--release", "8", "-Xlint:-options", "-encoding", "UTF-8", "-cp"])
            .arg(&android_jar)
            .arg("-d")
            .arg(&classes)
            .args(&sources),
        "javac",
    );

    let mut class_files = Vec::new();
    collect_files(&classes, "class", &mut class_files);
    run(
        Command::new(jdk_tool("java"))
            .arg("-cp")
            .arg(&d8_jar)
            .arg("com.android.tools.r8.D8")
            .args(["--release", "--min-api", MIN_API, "--lib"])
            .arg(&android_jar)
            .arg("--output")
            .arg(&out)
            .args(&class_files),
        "d8",
    );
    if !out.join("classes.dex").exists() {
        fail("d8 did not produce classes.dex");
    }
}

fn android_sdk() -> PathBuf {
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Ok(p) = env::var(var)
            && !p.is_empty()
        {
            return PathBuf::from(p);
        }
    }
    if let Ok(local) = env::var("LOCALAPPDATA") {
        let p = Path::new(&local).join("Android").join("Sdk");
        if p.exists() {
            return p;
        }
    }
    fail("Android SDK not found. Set ANDROID_HOME (see mobile/README.md).");
}

/// Newest `build-tools/<version>` folder that contains d8.
fn latest_build_tools(sdk: &Path) -> PathBuf {
    let mut versions: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(sdk.join("build-tools"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("lib").join("d8.jar").exists())
        .map(|e| {
            let key = e
                .file_name()
                .to_string_lossy()
                .split(['.', '-'])
                .map(|p| p.parse().unwrap_or(0))
                .collect();
            (key, e.path())
        })
        .collect();
    versions.sort();
    versions
        .pop()
        .map(|(_, p)| p)
        .unwrap_or_else(|| fail("Android build-tools (with d8) not found in the SDK."))
}

fn jdk_tool(name: &str) -> PathBuf {
    let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    match env::var("JAVA_HOME") {
        Ok(home) if !home.is_empty() => Path::new(&home).join("bin").join(exe),
        _ => PathBuf::from(exe),
    }
}

/// Every file below `dir` with this extension.
fn collect_files(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, extension, out);
        } else if path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
}

fn run(cmd: &mut Command, what: &str) {
    match cmd.status() {
        Ok(s) if s.success() => {}
        Ok(s) => fail(&format!("{what} failed ({s})")),
        Err(e) => fail(&format!(
            "could not run {what}: {e}. Install a JDK (17+) and set JAVA_HOME."
        )),
    }
}

fn fail(msg: &str) -> ! {
    panic!("Android Java bridges: {msg}");
}
