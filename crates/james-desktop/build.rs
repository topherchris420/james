//! Embeds Windows version information (product name, version, publisher) in
//! `james.exe`, so File Explorer's Details tab and code-signing services can
//! read what the binary is. Other targets need nothing from this script.
//!
//! MSVC builds compile a generated resource script with the Windows SDK's
//! `rc.exe` (or the one named by the `RC` environment variable) and link the
//! result. A missing resource compiler stops the build rather than producing
//! an executable without version information. GNU builds skip this step.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=RC");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" {
        return;
    }
    if target_env != "msvc" {
        println!("cargo:warning=Windows version information is embedded only in MSVC builds.");
        return;
    }

    let version = env::var("CARGO_PKG_VERSION").expect("Cargo sets CARGO_PKG_VERSION");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let script = out_dir.join("james-version.rc");
    let resource = out_dir.join("james-version.res");
    fs::write(&script, resource_script(&version)).expect("write the version resource script");

    let compiler = resource_compiler().unwrap_or_else(|| {
        panic!(
            "rc.exe was not found. Install the Windows SDK (part of the Visual Studio C++ \
             Build Tools) or set RC to the full path of rc.exe."
        )
    });
    let status = Command::new(&compiler)
        .arg("/nologo")
        .arg("/fo")
        .arg(&resource)
        .arg(&script)
        .status()
        .unwrap_or_else(|error| panic!("could not run {}: {error}", compiler.display()));
    assert!(
        status.success(),
        "rc.exe failed to compile the version resource"
    );
    println!("cargo:rustc-link-arg-bin=james={}", resource.display());
}

/// The numeric `major,minor,patch,0` form Windows requires, and the full
/// SemVer text (including any prerelease suffix) for display.
fn resource_script(version: &str) -> String {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut numbers: Vec<u16> = core
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    numbers.resize(4, 0);
    let numeric = numbers
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",");
    // VS_FF_PRERELEASE marks SemVer prereleases such as 0.4.0-preview.8.
    let flags = if version.contains('-') { "0x2" } else { "0x0" };
    let text = version.replace('"', "\"\"");
    // Numeric constants stand in for winver.h names, so no SDK include path is needed:
    // VOS_NT_WINDOWS32 = 0x40004, VFT_APP = 0x1, US English / Unicode = 0x409, 1200.
    format!(
        r#"1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEFLAGSMASK 0x3F
FILEFLAGS {flags}
FILEOS 0x40004
FILETYPE 0x1
FILESUBTYPE 0x0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "James contributors"
      VALUE "FileDescription", "James"
      VALUE "FileVersion", "{text}"
      VALUE "InternalName", "james"
      VALUE "LegalCopyright", "Copyright (c) 2026 James contributors. MIT License."
      VALUE "OriginalFilename", "james.exe"
      VALUE "ProductName", "James"
      VALUE "ProductVersion", "{text}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}

/// `RC` if set, then `rc.exe` on PATH (a developer prompt), then the newest
/// x64 resource compiler in the Windows 10/11 SDK.
fn resource_compiler() -> Option<PathBuf> {
    if let Some(path) = env::var_os("RC") {
        return Some(PathBuf::from(path));
    }
    let on_path = env::var_os("PATH").and_then(|paths| {
        env::split_paths(&paths)
            .map(|dir| dir.join("rc.exe"))
            .find(|candidate| candidate.is_file())
    });
    if on_path.is_some() {
        return on_path;
    }
    let program_files = env::var_os("ProgramFiles(x86)")?;
    let bin = Path::new(&program_files)
        .join("Windows Kits")
        .join("10")
        .join("bin");
    let mut versions: Vec<(Vec<u32>, PathBuf)> = fs::read_dir(bin)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let key = name
                .split('.')
                .map(|part| part.parse().ok())
                .collect::<Option<Vec<u32>>>()?;
            let compiler = entry.path().join("x64").join("rc.exe");
            compiler.is_file().then_some((key, compiler))
        })
        .collect();
    versions.sort();
    versions.pop().map(|(_, compiler)| compiler)
}
