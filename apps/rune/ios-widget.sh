#!/bin/bash
# Embed the WidgetKit extension before signing the enclosing Rune application.
set -euo pipefail
app="$1"
stage="$2"
widget="$app/PlugIns/FoodTrackerWidget.appex"
mkdir -p "$widget"
cp "$LADLE_WIDGET_PROFILE" "$widget/embedded.mobileprovision"
python3 - "$app" "$widget" "$stage" <<'PY'
import datetime, pathlib, plistlib, subprocess, sys
app, widget, stage = map(pathlib.Path,sys.argv[1:])
def profile(directory):
    return plistlib.loads(subprocess.check_output(["security","cms","-D","-i",str(directory/"embedded.mobileprovision")]))
host, extension = profile(app), profile(widget)
allowed = extension["Entitlements"]
info = plistlib.loads((app/"Info.plist").read_bytes())
bundle = info["CFBundleIdentifier"]+".widget"
sign = plistlib.loads(pathlib.Path("ios/Widget/FoodTrackerWidget.entitlements").read_bytes())
team = host["Entitlements"]["com.apple.developer.team-identifier"]
if (allowed["application-identifier"] != team+"."+bundle or
    not set(sign["com.apple.security.application-groups"]).issubset(allowed.get("com.apple.security.application-groups",[])) or
    extension["ExpirationDate"] <= datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None)):
    sys.exit("Widget profile must be current and cover the same team, widget and app group")
for key in ("application-identifier","com.apple.developer.team-identifier"):
    sign[key] = allowed[key]
(stage/"Widget.entitlements").write_bytes(plistlib.dumps(sign))
meta = plistlib.loads(pathlib.Path("ios/Widget/Info.plist").read_bytes())
for key in ("CFBundleShortVersionString","CFBundleVersion","CFBundleSupportedPlatforms","UIDeviceFamily",
            "UIRequiredDeviceCapabilities"):
    if key in info: meta[key]=info[key]
meta.update({key: value for key, value in info.items() if key.startswith("DT") or key == "BuildMachineOSBuild"})
meta.update(CFBundleName="FoodTrackerWidget", CFBundleDisplayName="Tonight’s Dinner",
    CFBundleIdentifier=bundle, CFBundlePackageType="XPC!",CFBundleExecutable="FoodTrackerWidget",
    CFBundleInfoDictionaryVersion="6.0", MinimumOSVersion="18.0")
(widget/"Info.plist").write_bytes(plistlib.dumps(meta))
PY
# Without the extension entry point the executable exits before WidgetKit
# can fetch descriptors, even though the signed bundle installs successfully.
xcrun --sdk iphoneos swiftc -target arm64-apple-ios18.0 -O -application-extension -parse-as-library \
  -Xlinker -e -Xlinker _NSExtensionMain ios/Widget/{DinnerWidgetSnapshot,RecipeTimer,RecipeTimerActivity,TonightsDinnerWidget}.swift \
  -o "$widget/FoodTrackerWidget"
if ! xcrun nm -u "$widget/FoodTrackerWidget" | grep -E '(^|[[:space:]])_NSExtensionMain$' >/dev/null; then
  echo "Missing WidgetKit extension entry point" >&2
  exit 1
fi
codesign --force --sign "$LADLE_SIGN_IDENTITY" --entitlements "$stage/Widget.entitlements" "$widget"
codesign --verify --strict "$widget"
