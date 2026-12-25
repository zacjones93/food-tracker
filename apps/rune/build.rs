use std::{env, path::PathBuf, process::Command};

fn main() {
    let (sdk, triple) = match env::var("TARGET").as_deref() {
        Ok("aarch64-apple-ios") => ("iphoneos", "arm64-apple-ios15.0"),
        Ok("aarch64-apple-ios-sim") => ("iphonesimulator", "arm64-apple-ios15.0-simulator"),
        _ => return,
    };
    let sources = [
        "ios/Widget/DinnerWidgetSnapshot.swift",
        "ios/Widget/RecipeTimer.swift",
        "ios/Widget/Refresh.swift",
        "ios/Widget/Timer.swift",
    ];
    for path in sources {
        println!("cargo:rerun-if-changed={path}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let swiftc = Command::new("xcrun")
        .args(["--sdk", sdk, "--find", "swiftc"])
        .output()
        .unwrap();
    let compiler = PathBuf::from(String::from_utf8(swiftc.stdout).unwrap().trim());
    let swift = compiler
        .ancestors()
        .nth(2)
        .unwrap()
        .join("lib/swift")
        .join(sdk);
    let status = Command::new("xcrun")
        .args([
            "--sdk",
            sdk,
            "swiftc",
            "-target",
            triple,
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
    assert!(status.success(), "Could not compile the Swift bridge");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-search=native={}", swift.display());
    println!("cargo:rustc-link-lib=static=DinnerRefresh");
    println!("cargo:rustc-link-lib=framework=WidgetKit");
    // AlarmKit is absent before iOS 26, where the app must still launch.
    println!("cargo:rustc-link-arg=-Wl,-weak_framework,AlarmKit");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}
