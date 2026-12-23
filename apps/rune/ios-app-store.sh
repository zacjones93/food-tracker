#!/bin/bash
# Export an App Store IPA. Upload and submission are separate operations.
# ios-device.sh signs with development profiles first. Xcode then re-signs the
# archive with the team's cloud-managed distribution certificate.
set -euo pipefail
cd "$(dirname "$0")"
: "${LADLE_VERSION:?Set the App Store version}"
: "${LADLE_BUILD_NUMBER:?Set a build number higher than the last upload}"
: "${ASC_KEY_PATH:?Set the absolute path of the App Store Connect API key}"
: "${ASC_KEY_ID:?Set the App Store Connect key ID}"
: "${ASC_ISSUER_ID:?Set the App Store Connect issuer ID}"
export LADLE_ORIGIN="${LADLE_ORIGIN:-https://listtoladle.com}"
export LADLE_APNS_ENV=production
export IPHONEOS_DEPLOYMENT_TARGET=18.0
./ios-device.sh

output="$PWD/target/app-store"
archive="$output/Ladle.xcarchive"
rm -rf "$output"
mkdir -p "$archive/Products/Applications"
ditto target/device/Ladle.app "$archive/Products/Applications/Ladle.app"
python3 - "$archive" "$output/ExportOptions.plist" <<'PY'
import datetime, os, pathlib, plistlib, subprocess, sys
archive = pathlib.Path(sys.argv[1])
app = archive/"Products/Applications/Ladle.app"
info = plistlib.loads((app/"Info.plist").read_bytes())
profile = plistlib.loads(subprocess.check_output(["security","cms","-D","-i",str(app/"embedded.mobileprovision")]))
team = profile["TeamIdentifier"][0]
(archive/"Info.plist").write_bytes(plistlib.dumps({
    "ApplicationProperties": {
        "ApplicationPath": "Applications/Ladle.app", "Architectures": ["arm64"],
        "CFBundleIdentifier": info["CFBundleIdentifier"],
        "CFBundleShortVersionString": info["CFBundleShortVersionString"],
        "CFBundleVersion": info["CFBundleVersion"],
        "SigningIdentity": os.environ["LADLE_SIGN_IDENTITY"], "Team": team},
    "ArchiveVersion": 2, "CreationDate": datetime.datetime.now(datetime.timezone.utc).replace(tzinfo=None),
    "Name": "Ladle", "SchemeName": "Ladle"}))
pathlib.Path(sys.argv[2]).write_bytes(plistlib.dumps({
    "method": "app-store-connect", "destination": "export", "signingStyle": "automatic",
    "teamID": team, "manageAppVersionAndBuildNumber": False}))
PY
xcodebuild -exportArchive -archivePath "$archive" -exportOptionsPlist "$output/ExportOptions.plist" \
  -exportPath "$output" -allowProvisioningUpdates -authenticationKeyPath "$ASC_KEY_PATH" \
  -authenticationKeyID "$ASC_KEY_ID" -authenticationKeyIssuerID "$ASC_ISSUER_ID"
ls "$output"/*.ipa
