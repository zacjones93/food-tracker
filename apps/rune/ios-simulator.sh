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
  --icon "$PWD/../mobile/FoodTracker/Resources/Assets.xcassets/AppIcon.appiconset/AppIcon.png" \
  --privacy-manifest "$PWD/../mobile/FoodTracker/Resources/PrivacyInfo.xcprivacy" \
  --out "$output"
