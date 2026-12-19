use std::{env, path::PathBuf, process::Command};

fn main() {
    if env::var("TARGET").as_deref() != Ok("aarch64-apple-ios") {
        return;
    }
    let sources = [
        "ios/Widget/DinnerWidgetSnapshot.swift",
        "ios/Widget/Refresh.swift",
    ];
    for path in sources {
        println!("cargo:rerun-if-changed={path}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let swiftc = Command::new("xcrun")
        .args(["--sdk", "iphoneos", "--find", "swiftc"])
        .output()
        .unwrap();
    let compiler = PathBuf::from(String::from_utf8(swiftc.stdout).unwrap().trim());
    let swift = compiler
        .ancestors()
        .nth(2)
        .unwrap()
        .join("lib/swift/iphoneos");
    let status = Command::new("xcrun")
        .args([
            "--sdk",
            "iphoneos",
            "swiftc",
            "-target",
            "arm64-apple-ios15.0",
            "-O",
            "-emit-library",
            "-static",
            "-parse-as-library",
        ])
        .args(sources)
        .arg("-o")
        .arg(out.join("libDinnerRefresh.a"))
        .status()
        .unwrap();
    assert!(status.success(), "Could not compile widget refresh bridge");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-search=native={}", swift.display());
    println!("cargo:rustc-link-lib=static=DinnerRefresh");
    println!("cargo:rustc-link-lib=framework=WidgetKit");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}
