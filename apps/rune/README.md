# List To Ladle for Rune

The mobile client is written in Rust with Rune. Its icons, logo and privacy manifest live under `ios/Resources`. The planner highlights tonight’s dinner, today's meals and unfinished prep for the next seven days. Groceries remembers your shopping week and cart visibility per household. Tap to check off an item, undo the last change, or use Edit list to manage the week's groceries.

## Run locally

From the repository root, install dependencies, migrate the local D1 database, and start the web app.

```sh
pnpm install --frozen-lockfile
pnpm --dir apps/web db:migrate:local
pnpm --dir apps/web dev -p 8788
```

In another terminal, change to `apps/rune`. The default API origin is `http://localhost:8788`. Supply `LADLE_ORIGIN` at **build time** to change it. Only loopback development URLs can use HTTP. The origin must have no path, query, credentials or fragment.

From this directory, install rustup and run the following on a Mac. The pinned toolchain includes Apple Silicon simulator and device targets. Cargo fetches the pinned Rune revision. iOS builds require Xcode and its command-line tools.

```sh
cargo run --locked
```

For iOS, boot an Apple Silicon iPhone simulator, then run

```sh
./ios-simulator.sh
xcrun simctl install booted target/simulator/Ladle.app
xcrun simctl launch --terminate-running-process booted com.listtoladle.rune.dev
```

Use a specific simulator UUID in place of `booted` if more than one is active. The ad-hoc simulator identity uses its own Keychain group. A different local port can be selected with `LADLE_ORIGIN=http://localhost:3179 ./ios-simulator.sh` when the application serves the same endpoints there.

## Try the hosted staging planner

Use a synthetic email and unique test password to register in the app, then sign into the [staging web planner](https://list-to-ladle-staging.zacjones93.workers.dev/sign-in) with the same account. The one-click web demo uses a random password and stays in that browser. Staging has a separate simulator bundle, data directory and Keychain group.

```sh
./ios-simulator.sh --staging
xcrun simctl install booted target/staging/Ladle.app
xcrun simctl launch booted com.listtoladle.rune.staging
```

## Verify

```sh
cargo fmt --check
cargo test --locked
cargo check --locked --target aarch64-apple-ios
cargo run --locked -- --scene week --snap /tmp/ladle-week.png
SIMCTL_CHILD_LADLE_PREVIEW=week-menu xcrun simctl launch --terminate-running-process booted com.listtoladle.rune.dev
```

Debug scenes include `plan`, `week`, `week-menu`, `shopping`, `groceries`, `recipes`, `recipe`, `sections`, `picker`, `new-week` and `calendar`. They use test data and skip workspace sync. Relaunch without the preview variable to return to the regular sign-in flow. The simulator preview variable is ignored by device and release builds.

With a disposable local database running, `cargo test --locked local_d1_round_trip -- --ignored` registers a new test household, loads the workspace, syncs a week and a dependent grocery item, and signs out. This test requires a localhost origin. It leaves the test household in the local database. Run `cargo test --locked -- --include-ignored --test-threads=1` with that same local server to also test creating households, role changes, accepting an invitation and changing preferences across two synthetic accounts.

[Tear](https://github.com/anomalyco/tear) runs as a pinned Rust development dependency through `cargo test --locked`. Its generated cases cover multi-word search, exact tag and season combinations, distinct scheduled weeks, grocery template imports, the automatic grocery preference, and Dial link validation. It saves minimized inputs under `.tear-failures/` and replays them on the next run. To reproduce a reported case on another machine, use the printed `PBT_REPLAY` command.

Run `pnpm --dir apps/web test` from the repository root for the server integration tests, including cross-team recipe visibility, scheduling and conversation deletion.

The interaction tests drive Rune pointer events, including dragging a meal onto an empty day, adding a recipe to a specific day, opening its detail view, and selecting calendar dates. Unit tests exercise account and team isolation, encrypted storage, queue remapping, conflict recovery, read-only public recipes, and streamed assistant approval events.

## Web and native behavior

The cookbook searches names and tags together. Its frequency filters count distinct scheduled weeks, including archived weeks. The Made label counts completed meals separately. Public recipes from other households are read-only and can be remixed. Household settings control cookbook visibility, the default sharing level for new recipes, and automatic grocery additions. Remixes start private. The recipe editor groups ingredients into sections that can be named, reordered and removed. Sections without ingredients are not saved.

Use **More → Manage household** for membership, invitations, roles, default household, creation, recipe settings, automatic groceries and assistant limits. Switch households in More to manage a different membership. **More → Integrations** shows personal and household Dial connections. Paste a connection link from Dial to review the requested scopes, approve, then return to Dial. Both screens require the web worker’s `/api/mobile/household` endpoint. If that endpoint is unavailable, the app offers a web fallback. These operations require a connection and never enter the offline queue. Assistant usage uses the same analytics endpoint as the web dashboard. On iOS, Subscription shows server-reported access without billing links, because App Review treats the app as a free companion. Households without assistant access do not see the Assistant tab. Native purchases and restores are unavailable.

## Tonight’s Dinner

The device build includes a small and medium Home Screen widget for iOS 18 and newer. Open Rune after installing to populate the shared snapshot. If the widget was removed, add Tonight’s Dinner from the Home Screen widget gallery.

Rust selects dinners from the projected workspace for today and the following seven days. Only day keys, dish names, emoji, completion flags and server recipe IDs enter the shared snapshot. The widget uses local midnights for offline updates. Sign-out clears the snapshot. Swift is confined to the WidgetKit extension and the bridges in `ios/Widget`.

## Recipe timers

A line such as `— set 20 minute timer —` in the instructions becomes a button that starts a system timer through AlarmKit. It rings through Silent mode and Focus, and keeps running when the app is closed. Tap the button again to cancel. Hours, minutes and seconds work, up to 24 hours, and both dashes are required. The recipe editor inserts the line after the one being edited. On the web it stays plain text.

Timers require iOS 26. Earlier versions show a message. The countdown Live Activity lives in the widget extension, and `ios-timers.sh` adds the Info.plist keys for both device and simulator builds. Parsing and state stay in Rust. Swift only calls AlarmKit.

## Signed devices

Set `LADLE_ORIGIN` to the reachable HTTPS deployment, `LADLE_PROFILE` to the absolute path of an Apple provisioning profile for `com.wodsmith.listtoladle`, and `LADLE_SIGN_IDENTITY` to the matching signing identity. The app profile must allow Push Notifications and Associated Domains. Set `LADLE_WIDGET_PROFILE` to the absolute path of the profile for `com.wodsmith.listtoladle.widget`. Both profiles must include the shared app group `group.com.wodsmith.listtoladle`. Set `LADLE_VERSION` and `LADLE_BUILD_NUMBER` for the intended release. Run `./ios-device.sh` to build and sign a local IPA under `target/device`. It never uploads or installs the result. The script derives the APNs environment from the profile. The associated domain is `listtoladle.com`.

## App Store

Set the variables above with development profiles, plus `ASC_KEY_PATH`, `ASC_KEY_ID` and `ASC_ISSUER_ID` for an App Store Connect API key with the Admin role. Run `./ios-app-store.sh`. It builds the production app, then has Xcode re-sign the archive for distribution and writes the IPA to `target/app-store`. `LADLE_BUILD_NUMBER` must be higher than the last upload. Follow the [launch runbook](../../docs/app-store-launch-runbook.md) before uploading.

## Data and recovery

The platform credential store holds a random encryption key per origin. The session pointer, installation ID, notification preference and per-user, per-team snapshots are encrypted with XChaCha20-Poly1305. Pending edits are written before sending, replayed on startup, and retried on reconnect. Each request includes the expected team. Conflicts pause sync until the user chooses which version to keep. Signing out removes the active session but retains encrypted pending edits for that account. Deleting the account removes all its local workspaces.

## Verification limits

The simulator has a separate bundle ID. APNs delivery and associated-domain handoff need a provisioned installation and the corresponding Apple and server configuration. Live assistant responses require the configured assistant service. Rune uses its own navigation, date grid, text and drag rendering. All menus use scrollable Rune lists. The app refreshes on launch, foreground, connectivity changes, remote notifications, manual refresh and mutation acknowledgement. It does not run a background sync service while suspended.
