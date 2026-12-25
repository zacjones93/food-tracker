#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="$PWD/target"
bundle_id=com.listtoladle.rune.dev
display_name="List to Ladle"
entitlements="$PWD/simulator.entitlements"
output="$PWD/target/simulator"
if [[ "${1:-}" == "--staging" ]]; then
  export LADLE_ORIGIN="https://list-to-ladle-staging.zacjones93.workers.dev"
  bundle_id=com.listtoladle.rune.staging
  display_name="Ladle Staging"
  output="$PWD/target/staging"
  mkdir -p "$output"
  entitlements="$output/staging.entitlements"
  sed "s/com[.]listtoladle[.]rune[.]dev/$bundle_id/g" simulator.entitlements > "$entitlements"
fi
cargo rustc --locked --target aarch64-apple-ios-sim -- -C "link-arg=-Wl,-sectcreate,__TEXT,__entitlements,$entitlements"
# Locate the bundler in the same checkout Cargo used for this binary.
rune_root=$(cargo metadata --locked --format-version 1 --filter-platform aarch64-apple-ios-sim | python3 -c '
import json, pathlib, sys
print(next(pathlib.Path(p["manifest_path"]).parents[2] for p in json.load(sys.stdin)["packages"] if p["name"]=="rune"))')
bash "$rune_root/scripts/ios-app" --manifest-path "$PWD/Cargo.toml" -p list-to-ladle \
  --binary "$PWD/target/aarch64-apple-ios-sim/debug/list-to-ladle" \
  --name Ladle --display-name "$display_name" --bundle-id "$bundle_id" --target sim \
  --icon "$PWD/ios/Resources/Assets.xcassets/AppIcon.appiconset/AppIcon.png" \
  --privacy-manifest "$PWD/ios/Resources/PrivacyInfo.xcprivacy" \
  --out "$output"

# AlarmKit may drop countdowns unless the app embeds their Live Activity.
app="$output/Ladle.app"
widget="$app/PlugIns/FoodTrackerWidget.appex"
mkdir -p "$widget"
./ios-timers.sh "$app/Info.plist"
python3 - "$app" "$widget" <<'PY'
import pathlib, plistlib, sys
app, widget = map(pathlib.Path, sys.argv[1:])
info = plistlib.loads((app/"Info.plist").read_bytes())
meta = plistlib.loads(pathlib.Path("ios/Widget/Info.plist").read_bytes())
meta.update({key: info[key] for key in ("CFBundleShortVersionString", "CFBundleVersion")},
    CFBundleName="FoodTrackerWidget", CFBundleDisplayName="List to Ladle",
    CFBundleIdentifier=info["CFBundleIdentifier"]+".widget", CFBundlePackageType="XPC!",
    CFBundleExecutable="FoodTrackerWidget", CFBundleInfoDictionaryVersion="6.0", MinimumOSVersion="18.0")
(widget/"Info.plist").write_bytes(plistlib.dumps(meta))
PY
xcrun --sdk iphonesimulator swiftc -target arm64-apple-ios18.0-simulator -application-extension -parse-as-library \
  -Xlinker -e -Xlinker _NSExtensionMain \
  ios/Widget/{DinnerWidgetSnapshot,RecipeTimer,RecipeTimerActivity,TonightsDinnerWidget}.swift \
  -o "$widget/FoodTrackerWidget"
codesign --force --sign - "$widget"
codesign --force --sign - "$app"
