//! Build tool. Usage:
//!
//! ```text
//! cargo xtask build   # build wasm + assemble dist/ (load it as "unpacked" in Chrome)
//! cargo xtask dist    # build + zip into target/monoaud-<version>.zip
//! cargo xtask clean   # remove dist/
//! ```
//!
//! Requires: `wasm32-unknown-unknown` target and `wasm-bindgen-cli` whose
//! version matches the `wasm-bindgen` crate in Cargo.lock.
//! Optional: `wasm-opt` (binaryen) on PATH for smaller output.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{exit, Command},
};

const TARGET: &str = "wasm32-unknown-unknown";

fn main() {
    let task = env::args().nth(1).unwrap_or_default();
    let result = match task.as_str() {
        "build" => build(),
        "dist" => build().and_then(|_| dist()),
        "clean" => clean(),
        _ => {
            eprintln!("usage: cargo xtask <build|dist|clean>");
            exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("xtask error: {e}");
        exit(1);
    }
}

type Result<T = ()> = std::result::Result<T, String>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn dist_dir() -> PathBuf {
    root().join("dist")
}

fn run(cmd: &mut Command) -> Result {
    println!("> {cmd:?}");
    let status = cmd.status().map_err(|e| format!("failed to spawn {cmd:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("command failed: {cmd:?}"))
    }
}

fn build() -> Result {
    let root = root();
    let dist = dist_dir();
    let pkg = dist.join("pkg");
    let wasm_out = root.join("target").join(TARGET).join("release");

    // 1. Compile both wasm crates.
    run(Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(&root)
        .args(["build", "--release", "--target", TARGET, "-p", "mono-ext", "-p", "mono-worklet"]))?;

    // 2. Fresh dist/ with static extension files.
    let _ = fs::remove_dir_all(&dist);
    copy_dir(&root.join("extension"), &dist)?;
    fs::create_dir_all(&pkg).map_err(|e| e.to_string())?;

    // 3. wasm-bindgen for the extension logic.
    run(Command::new("wasm-bindgen")
        .arg(wasm_out.join("mono_ext.wasm"))
        .args(["--target", "web", "--no-typescript", "--out-dir"])
        .arg(&pkg))?;

    // 4. Raw worklet wasm (no bindgen).
    fs::copy(wasm_out.join("mono_worklet.wasm"), pkg.join("mono_worklet.wasm"))
        .map_err(|e| format!("copy mono_worklet.wasm: {e}"))?;

    // 5. Optional size/speed optimization.
    let has_wasm_opt = Command::new("wasm-opt").arg("--version").output().is_ok();
    if has_wasm_opt {
        for (wasm, opt_flag) in [("mono_ext_bg.wasm", "-Os"), ("mono_worklet.wasm", "-O3")] {
            let path = pkg.join(wasm);
            run(Command::new("wasm-opt").args([opt_flag, "-o"]).arg(&path).arg(&path))?;
        }
    }

    println!(
        "\nBuilt: {}\nLoad it in chrome://extensions -> Developer mode -> Load unpacked",
        dist.display()
    );
    Ok(())
}

fn validate_version(ver: &str) -> Result<String> {
    let parts: Vec<&str> = ver.split('.').collect();
    if !(1..=4).contains(&parts.len())
        || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(format!("invalid manifest version: {ver:?}"));
    }
    Ok(ver.to_string())
}

fn manifest_version(manifest_path: &Path) -> Result<String> {
    let text = fs::read_to_string(manifest_path)
        .map_err(|e| format!("read {}: {e}", manifest_path.display()))?;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("\"version\"") {
            if let Some((_, val)) = rest.split_once(':') {
                let ver = val.trim().trim_end_matches(',').trim().trim_matches('"');
                if !ver.is_empty() {
                    return validate_version(ver);
                }
            }
        }
    }
    Err(format!("missing \"version\" in {}", manifest_path.display()))
}

fn dist() -> Result {
    let version = manifest_version(&root().join("extension").join("manifest.json"))?;
    let zip = root().join("target").join(format!("monoaud-{version}.zip"));
    let _ = fs::remove_file(&zip);
    let dist = dist_dir();

    if cfg!(windows) {
        run(Command::new("powershell")
            .env("XTASK_DIST", &dist)
            .env("XTASK_ZIP", &zip)
            .args([
                "-NoProfile",
                "-Command",
                "Get-ChildItem -LiteralPath $env:XTASK_DIST | Compress-Archive -DestinationPath $env:XTASK_ZIP",
            ]))?;
    } else {
        run(Command::new("zip").current_dir(&dist).args(["-r", "-q"]).arg(&zip).arg("."))?;
    }
    println!("Packaged: {}", zip.display());
    Ok(())
}

fn clean() -> Result {
    let _ = fs::remove_dir_all(dist_dir());
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let dest = to.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_dir(&entry.path(), &dest)?;
        } else if entry.file_name() != "README.md" {
            fs::copy(entry.path(), &dest).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        env, fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::{copy_dir, manifest_version, root, validate_version};

    fn unique_temp_path(label: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        env::temp_dir().join(format!("monoaud_xtask_{label}_{}_{nanos}", std::process::id()))
    }

    #[test]
    fn valid_manifest_versions() {
        assert_eq!(validate_version("0.1.0").unwrap(), "0.1.0");
        assert_eq!(validate_version("1.2.3.4").unwrap(), "1.2.3.4");
        assert_eq!(validate_version("1").unwrap(), "1");
    }

    #[test]
    fn rejects_invalid_and_malicious_versions() {
        assert!(validate_version("").is_err());
        assert!(validate_version("1.2.3.4.5").is_err());
        assert!(validate_version("../../evil").is_err());
        assert!(validate_version("0.1.0'; calc; '").is_err());
        assert!(validate_version("0..1").is_err());
    }

    #[test]
    fn manifest_version_parses_workspace_and_rejects_missing_or_invalid() {
        let ws_manifest = root().join("extension").join("manifest.json");
        let ver = manifest_version(&ws_manifest).unwrap();
        assert!(validate_version(&ver).is_ok());

        let base = unique_temp_path("manifest");
        fs::create_dir_all(&base).unwrap();

        let missing_path = base.join("missing_version.json");
        fs::write(&missing_path, r#"{"name": "MonoAud"}"#).unwrap();
        assert!(manifest_version(&missing_path).is_err());

        let invalid_path = base.join("invalid_version.json");
        fs::write(&invalid_path, r#"{"version": "1.2.bad"}"#).unwrap();
        assert!(manifest_version(&invalid_path).is_err());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn copy_dir_copies_nested_files_and_skips_readme() {
        let base = unique_temp_path("copydir");
        let src = base.join("src");
        let dst = base.join("dst");
        fs::create_dir_all(src.join("nested")).unwrap();
        fs::write(src.join("keep.txt"), b"ok").unwrap();
        fs::write(src.join("README.md"), b"skip").unwrap();
        fs::write(src.join("nested").join("inner.js"), b"export {}").unwrap();
        fs::write(src.join("nested").join("README.md"), b"skip nested").unwrap();

        copy_dir(&src, &dst).unwrap();

        assert_eq!(fs::read(dst.join("keep.txt")).unwrap(), b"ok");
        assert!(!dst.join("README.md").exists());
        assert_eq!(fs::read(dst.join("nested").join("inner.js")).unwrap(), b"export {}");
        assert!(!dst.join("nested").join("README.md").exists());

        let _ = fs::remove_dir_all(&base);
    }
}
