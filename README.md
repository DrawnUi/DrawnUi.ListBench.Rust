# DrawnUi.ListBench.Rust

Benchmark app: a 10,000-row recycled list built with [DrawnUI for Rust](https://github.com/DrawnUi/DrawnUi.Rust) (the `drawnui` crate), for Android and the browser. For internal use and anyone interested in measuring lists on a phone.

One of three twin apps running the same benchmark:

| App | Built with | Repo |
|---|---|---|
| DrawnUI for Rust | `drawnui` crate, Skia, Vulkan | this repo |
| Flutter | Flutter 3.50 `ListView.builder` | [DrawnUi.ListBench.Flutter](https://github.com/DrawnUi/DrawnUi.ListBench.Flutter) |
| .NET MAUI | DrawnUI for .NET list and MAUI `CollectionView` in one app | [DrawnUi.ListBench](https://github.com/DrawnUi/DrawnUi.ListBench) |

All three use same data, same row design and size, same menu and header, same Roboto font (from the phone on Android, shipped with the page in the browser), and same measurements.

## What the app does

- **Data**: 10,000 contact cards from a seeded generator. It's a port of .NET's `Random(42)` and produces JSON byte for byte identical to the .NET bench (`cargo test --lib` checks it). Same four timed phases as the original: JSON, LINQ, Dates, Bind.
- **Row**: avatar with initials, name, email, two tag pills, score pill, department and status dot. Rows of different heights add a bio of 1 to 4 lines. Each row is cached as one picture (`CacheType::Image`, a GPU texture). In the browser, `?cache=operations|none|image` picks another cache type to compare.
- **Rows of same height**: `MeasuringStrategy::MeasureFirst`. **Rows of different heights**: `MeasureVisible`. Cells are recycled (`items(count, template, bind)`).
- **List test**: 1 cold and 14 warm loads, then one scroll of 20,000 points at constant speed over 5 seconds, moved once per frame from code.
- **Endless feed**: 50-row pages, next page asked 20 rows before the end, 800 ms of simulated network, 16 real flings over 12 s, sent through Android's input system.

## What is measured

Measured from outside the apps, the same way for every app: `dev/measure.sh` in [DrawnUi.ListBench](https://github.com/DrawnUi/DrawnUi.ListBench) reads the frames the phone actually showed from Android's compositor (`dumpsys SurfaceFlinger --latency`), and Chrome's own frame trace for the web builds.

- Late frame: a gap of more than 1.5 refreshes between two frames on screen.
- Rows on screen after reload: from binding the new items to the first frame the display showed with rows (median of the 14 warm reloads).
- Endless feed: scored only while the list moves; every app gets the same 16 flings through Android's input system.
- Rounds with the apps in a different order each round, Do Not Disturb on; runs where the phone had capped its CPU, was hot or low on battery are left out.

The app's own `LISTBENCH` lines are its marks for that script, plus its own diagnostics. Each check prints one `LISTBENCH` line to logcat (tag `listbench`):

- `frames`, `median`, `p95`, `p99`, `max`: gaps between drawn frames (wall clock at the start of each frame);
- `long`: late frames, over 1.5 times the median frame;
- `cpuP50`, `cpuP99`: CPU time per frame;
- `ws`: resident memory (`/proc/self/statm`);
- `rowBinds`: rows bound during the scroll;
- `reload`: from binding the new items to the first frame that shows rows;
- `atEndMs`: time spent at the end of the feed waiting for the next page.

App start can be read from a screen recording, frame by frame: from the tap on the icon to the first frame where the app's content starts to appear, from a stopped app that is not on its first run after install.

## Build and run

You need:

- Rust (stable) with `rustup target add aarch64-linux-android`
- [cargo-ndk](https://github.com/bbqsrc/cargo-ndk): `cargo install cargo-ndk`
- Android SDK with platform-tools and NDK 26 (`sdkmanager "ndk;26.3.11579264"`), `ANDROID_HOME` pointing at it
- JDK 17, `JAVA_HOME` pointing at it
- PowerShell 7 for the build script, a shell with `adb` for the run script

All dependencies come from crates.io. Skia is downloaded prebuilt with the `drawnui` crate. Two Android crates are patched from public forks ([android-activity](https://github.com/DrawnUi/android-activity), [winit](https://github.com/DrawnUi/winit)), the same ones DrawnUI for Rust builds with; `Cargo.toml` pins them.

```
pwsh dev/android.ps1                                   # builds the arm64 APK and installs it
adb shell setprop debug.listbench list,uneven          # which check runs at the next start
adb shell am start -n com.drawnui.listbench_rust/com.google.androidgamesdk.GameActivity
adb logcat -s listbench
```

- `debug.listbench`: `list,even`, `list,uneven`, `loadmore,even`, `loadmore,uneven`, or `off` for the menu.
- `dev/run-all.sh [rounds] [list|loadmore]` runs all four checks and prints the result lines.

## Build for the browser

The same app runs in a browser (WebAssembly, WebGL). Live builds: [listbench.drawnui.net](https://listbench.drawnui.net) (DrawnUI for Rust), [listbenchfl.drawnui.net](https://listbenchfl.drawnui.net) (Flutter, WebAssembly), [listbenchfljs.drawnui.net](https://listbenchfljs.drawnui.net) (Flutter, standard JavaScript build).

```
pwsh dev/web.ps1          # builds into dist\: the page, ListBenchRust.js / .wasm, Roboto, drawnui_host.js
```

Serve `dist` over http and open `index.html`. Needs [emsdk](https://emscripten.org/docs/getting_started/downloads.html) and `rustup target add wasm32-unknown-emscripten`; Skia comes prebuilt. The page keeps out of the browser's history, so it can be embedded in an `<iframe>`. The browser has no threads here, so the data is prepared on the main thread. Checks run from the page address: `?bench=list|loadmore|view&rows=even|uneven`, results in the browser console.

## Links

- DrawnUI for Rust: [repo](https://github.com/DrawnUi/DrawnUi.Rust), [crate](https://crates.io/crates/drawnui)
- DrawnUI for .NET: [drawnui.net](https://drawnui.net)
- Data generator and row design: "Virtual list (10k items)" page of the [HorusStudio Material Design Controls](https://github.com/HorusSoftwareUY/Maui.MaterialDesignControls) sample by Seba Cabrera
