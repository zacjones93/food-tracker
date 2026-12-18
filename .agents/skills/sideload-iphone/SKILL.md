---
name: sideload-iphone
description: Install or refresh List to Ladle on a paired iPhone over Wi-Fi with Apple development signing, including replacing a TestFlight copy in place.
---

# Sideload List to Ladle

Use this workflow when the user requests an install. Keep the existing bundle ID `com.wodsmith.listtoladle`. Never uninstall to resolve a signing error. A direct install can replace a TestFlight copy. Avoid uploads, public links and backend changes.

## Identify the phone and build

Run `xcrun devicectl list devices`. Set `device` to the requested paired iPhone's identifier. Resolve ambiguity before installing. Check `xcrun devicectl device info details --device "$device"` for the hardware UDID and Developer Mode. Check the existing version with `xcrun devicectl device info apps --device "$device"`. If unavailable, check Wi-Fi, pairing and unlock state.

For a Rune request, locate `apps/rune/ios-device.sh` via `git worktree list`. Check uncommitted changes in the Rune worktree. The Swift FoodTracker archive uses the same bundle ID and is a different client. Check for existing local work before switching clients or environments.

Read `apps/rune/README.md` and `apps/effect/README.md` in that worktree. Verify the intended HTTPS origin. While production cutover is blocked, use the documented Rune staging origin for test installs and explain the synthetic-data requirement. Resolve any request for production access before proceeding.

From `apps/rune`, export `LADLE_ORIGIN`, `LADLE_PROFILE` (absolute development profile path) and `LADLE_SIGN_IDENTITY` (matching SHA-1 from `security find-identity -v -p codesigning`). Compare the certificate with DeveloperCertificates in the decoded profile. Require Push Notifications and Associated Domains. Run `./ios-device.sh`. If Python reports a non-seekable pipe or the Swift bridge fails to link `___chkstk_darwin`, use the following fallback from `apps/rune`. It reads the profile into memory and links the device Clang runtime into the final binary. Check that both substitutions match the current script before running it.

```sh
export RT="$(xcrun --sdk iphoneos clang -print-resource-dir)/lib/darwin/libclang_rt.ios.a"
sed -e 's/^cargo build --locked --release --target aarch64-apple-ios$/cargo rustc --locked --release --target aarch64-apple-ios --bin list-to-ladle -- -C link-arg="$RT"/' -e 's/plistlib.load(sys.stdin.buffer)/plistlib.loads(sys.stdin.buffer.read())/' ios-device.sh | bash
```

Verify `target/device/Ladle.app`, its compiled origin, sandbox APNs and `applinks:listtoladle.com`. Use the device app directly.

## Check the signed app

Set `app` to the absolute path of the device .app. Keep profile contents local. Check the app ID, team, version, entitlements and physical device support. Decode the profile with `security cms -D -i "$app/embedded.mobileprovision"`. Require the phone's hardware UDID in ProvisionedDevices and a valid development profile and signing certificate. Check any embedded extensions too. Stop on mismatches or an unintended downgrade.

```sh
tmp=$(mktemp -d)
plutil -p "$app/Info.plist"
codesign --verify --deep --strict "$app"
codesign -d --entitlements - "$app"
codesign -d --extract-certificates="$tmp/cert" "$app"
openssl x509 -inform der -in "$tmp/cert0" -noout -enddate
```

## Install and verify

Run each command only after the previous step succeeds.

```sh
xcrun devicectl device install app --device "$device" "$app"
xcrun devicectl device info apps --device "$device" | grep -F 'com.wodsmith.listtoladle'
xcrun devicectl device process launch --device "$device" com.wodsmith.listtoladle
xcrun devicectl device info processes --device "$device"
```

Match the running executable to the returned installation URL. Report the installed version, build, launch result and earliest profile or certificate expiry. A launch alone proves neither sign-in nor sync. If locked, ask for an unlock and retry the blocked step.
