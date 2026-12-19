// Give the executable ordinary Windows version details (MinGW builds).
use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu")
        || env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
    {
        return;
    }
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    // A beta such as 0.42.0-beta.1 still needs plain numbers here.
    let commas = version.split('-').next().unwrap().replace('.', ",");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc = out.join("version.rc");
    fs::write(&rc, format!(r#"1 VERSIONINFO
FILEVERSION {commas},0
PRODUCTVERSION {commas},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "CompanyName", "N3rdmade"
   VALUE "FileDescription", "RustyFences desktop organizer"
   VALUE "FileVersion", "{version}"
   VALUE "ProductName", "RustyFences"
   VALUE "ProductVersion", "{version}"
   VALUE "OriginalFilename", "RustyFences.exe"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#)).unwrap();
    let obj = out.join("version.o");
    let tool = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    match Command::new(tool).arg(&rc).arg(&obj).status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", obj.display()),
        _ => println!("cargo:warning=windres unavailable; building without version details"),
    }
}
