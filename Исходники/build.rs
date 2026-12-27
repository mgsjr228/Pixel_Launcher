use std::{env, path::PathBuf, process::Command};
fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = sdk
        .read_dir()
        .unwrap()
        .flatten()
        .map(|d| d.path().join("x64/rc.exe"))
        .filter(|r| r.is_file())
        .max()
        .expect("Install Windows SDK");
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.replace('.', ",");
    let code = format!(
        r#"
1 ICON "assets/Flower.ico"
2 ICON "files/assets/PixelFiles.ico"
1 24 "assets/app.manifest"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
 BLOCK "040904b0"
 BEGIN
 VALUE "FileDescription", "Pixel Launcher\0"
 VALUE "ProductName", "Pixel Launcher\0"
 VALUE "FileVersion", "{version}\0"
 VALUE "ProductVersion", "{version}\0"
 VALUE "OriginalFilename", "Pixel Launcher.exe\0"
 END
 END
 BLOCK "VarFileInfo"
 BEGIN
 VALUE "Translation", 0x0409, 1200
 END
END
"#
    );
    let script = out.join("desktop.rc");
    std::fs::write(&script, code).unwrap();
    let res = out.join("desktop.res");
    assert!(Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(&script)
        .status()
        .unwrap()
        .success());
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=files/assets");
    println!("cargo:rustc-link-arg-bins={}", res.display());
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
}
