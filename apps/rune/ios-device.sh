#!/bin/bash
# Archive locally. Upload and installation are separate operations.
set -euo pipefail
cd "$(dirname "$0")"
: "${LADLE_ORIGIN:?Set the public HTTPS origin}"
: "${LADLE_PROFILE:?Set the path to the provisioning profile}"
: "${LADLE_WIDGET_PROFILE:?Set the widget provisioning profile}"
: "${LADLE_SIGN_IDENTITY:?Set the Apple signing identity}"
[[ "$LADLE_ORIGIN" == https://* ]] || { echo "A device build requires HTTPS." >&2; exit 1; }
export CARGO_TARGET_DIR="$PWD/target"
mkdir -p "$CARGO_TARGET_DIR/device"
entitlements="$CARGO_TARGET_DIR/device/Ladle.entitlements"
security cms -D -i "$LADLE_PROFILE" | python3 -c '
import plistlib,sys
profile=plistlib.loads(sys.stdin.buffer.read())
allowed=profile["Entitlements"]
identifier=allowed["application-identifier"]
if not identifier.endswith(".com.wodsmith.listtoladle"):
    sys.exit("The provisioning profile does not cover List to Ladle.")
domain="applinks:listtoladle.com"
if not set(allowed.get("com.apple.developer.associated-domains",[])).intersection({"*",domain}):
    sys.exit("The provisioning profile needs Associated Domains.")
if allowed.get("aps-environment") not in ("development","production"):
    sys.exit("The provisioning profile needs Push Notifications.")
sign={k:allowed[k] for k in ("application-identifier","com.apple.developer.team-identifier","aps-environment")}
sign.update({"com.apple.developer.associated-domains":[domain],"keychain-access-groups":[identifier]})
group="group.com.wodsmith.listtoladle"
if group not in allowed.get("com.apple.security.application-groups",[]): sys.exit("Missing shared widget group")
sign["com.apple.security.application-groups"]=[group]
with open(sys.argv[1],"wb") as file: plistlib.dump(sign,file)
' "$entitlements"
# App Store export re-signs a development build, so it sets production itself.
export LADLE_APNS_ENV="${LADLE_APNS_ENV:-sandbox}"
if [[ "$(plutil -extract aps-environment raw "$entitlements")" == production ]]; then export LADLE_APNS_ENV=production; fi
runtime="$(xcrun --sdk iphoneos clang -print-resource-dir)/lib/darwin/libclang_rt.ios.a"
cargo rustc --locked --release --target aarch64-apple-ios --bin list-to-ladle -- -C "link-arg=$runtime"
rune_root=$(cargo metadata --locked --format-version 1 --filter-platform aarch64-apple-ios | python3 -c '
import json, pathlib, sys
print(next(pathlib.Path(p["manifest_path"]).parents[2] for p in json.load(sys.stdin)["packages"] if p["name"]=="rune"))')
bash "$rune_root/scripts/ios-app" --manifest-path "$PWD/Cargo.toml" -p list-to-ladle \
  --binary "$PWD/target/aarch64-apple-ios/release/list-to-ladle" \
  --name Ladle --display-name "List to Ladle" --bundle-id com.wodsmith.listtoladle \
  --version "${LADLE_VERSION:-0.1.0}" --build-number "${LADLE_BUILD_NUMBER:-1}" --target device --release \
  --privacy-manifest "$PWD/ios/Resources/PrivacyInfo.xcprivacy" \
  --provisioning-profile "$LADLE_PROFILE" --no-sign --out "$CARGO_TARGET_DIR/device"

output="$CARGO_TARGET_DIR/device"
app="$output/Ladle.app"
# The app is iPhone only. The bundler declares iPad support by default.
plutil -replace UIDeviceFamily -json '[1]' "$app/Info.plist"
./ios-timers.sh "$app/Info.plist"
# Xcode records these for its own builds. Export and App Store checks need them.
python3 - "$app/Info.plist" <<'PY'
import pathlib, plistlib, subprocess, sys
def run(*command): return subprocess.check_output(command, text=True).strip()
def sdk(key): return run("xcrun", "--sdk", "iphoneos", "--show-sdk-"+key)
path = pathlib.Path(sys.argv[1])
info = plistlib.loads(path.read_bytes())
xcode, build = (line.split()[-1] for line in run("xcodebuild", "-version").splitlines())
major, minor, patch = (xcode.split(".")+["0", "0"])[:3]
info.update(CFBundleSupportedPlatforms=["iPhoneOS"], DTPlatformName="iphoneos",
    DTPlatformVersion=sdk("version"), DTPlatformBuild=sdk("build-version"),
    DTSDKName="iphoneos"+sdk("version"), DTSDKBuild=sdk("build-version"),
    DTXcode=f"{int(major):02}{minor}{patch}", DTXcodeBuild=build,
    DTCompiler="com.apple.compilers.llvm.clang.1_0", BuildMachineOSBuild=run("sw_vers", "-buildVersion"))
path.write_bytes(plistlib.dumps(info))
PY
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
xcrun actool "$PWD/ios/Resources/Assets.xcassets" \
  --compile "$app" --platform iphoneos --app-icon AppIcon \
  --minimum-deployment-target "$(plutil -extract MinimumOSVersion raw "$app/Info.plist")" \
  --output-partial-info-plist "$stage/icons.plist"
/usr/libexec/PlistBuddy -c "Merge '$stage/icons.plist'" "$app/Info.plist"
plutil -extract CFBundleIcons.CFBundlePrimaryIcon.CFBundleIconName raw -expect string "$app/Info.plist" | grep -qx AppIcon
./ios-widget.sh "$app" "$stage"
codesign --force --sign "$LADLE_SIGN_IDENTITY" --entitlements "$entitlements" "$app"
codesign --verify --deep --strict "$app"
mkdir "$stage/Payload"
ditto "$app" "$stage/Payload/Ladle.app"
ditto -c -k --keepParent "$stage/Payload" "$stage/Ladle.ipa"
mv "$stage/Ladle.ipa" "$output/Ladle.ipa"
