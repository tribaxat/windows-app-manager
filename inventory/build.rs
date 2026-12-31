use std::{env, fs, path::PathBuf};
fn main() {
    let path = "../native/Microsoft.Management.Deployment.winmd";
    println!("cargo:rerun-if-changed={path}");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let generated = out.join("winget.rs");
    windows_bindgen::bindgen([
        "--in",
        "default",
        path,
        "--out",
        generated.to_str().unwrap(),
        "--filter",
        "Microsoft.Management.Deployment",
        "--reference",
        "windows",
        "--flat",
        "--no-allow",
    ])
    .unwrap();
    let bin = out
        .ancestors()
        .find(|p| p.file_name().is_some_and(|n| n == "build"))
        .unwrap()
        .parent()
        .unwrap();
    for name in [
        "Microsoft.Management.Deployment.dll",
        "WindowsPackageManager.dll",
    ] {
        println!("cargo:rerun-if-changed=../native/{name}");
        {
            let dest = bin.join(name);
            let src = PathBuf::from("../native").join(name);
            if fs::read(&dest).ok() != fs::read(&src).ok() {
                fs::copy(src, dest).unwrap();
            }
        }
    }
}
