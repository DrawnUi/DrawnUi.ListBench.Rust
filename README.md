# DrawnUi.ListBench.Rust

10,000-row recycled list on Android, built with [DrawnUI for Rust](https://github.com/DrawnUi/DrawnUi.Rust) (the `drawnui` crate). It's one of three twin apps that run the same benchmark:

| App | Built with | Repo |
|---|---|---|
| DrawnUI for Rust | `drawnui` crate, Skia, Vulkan | this repo |
| Flutter | Flutter 3.50 `ListView.builder` | [DrawnUi.ListBench.Flutter](https://github.com/taublast/DrawnUi.ListBench.Flutter) |
| .NET MAUI | DrawnUI for .NET list and MAUI `CollectionView` in one app | [DrawnUi.ListBench](https://github.com/taublast/DrawnUi.ListBench) |

All three use same data, same row design and size, same menu and header, same Roboto font (from the phone on Android, shipped with the page in the browser), and same measurements.

## Results: DrawnUI for Rust vs Flutter

Blackview BV8800 (90 Hz screen), Android, Release builds, 3 runs each.

| | DrawnUI for Rust | Flutter |
|---|---|---|
| **General** | | |
| App start: tap on icon to first content<br><sub>median of 40 starts</sub> | 0.21 s (0.18–0.26) | 0.27 s (0.23–0.35) |
| Frames drawn while scrolling<br><sub>smoothness: a new picture on every screen refresh, 90 times a second</sub> | every frame | every frame |
| Endless feed: late frames in 12 s of flings | 0 | 0–2 |
| Endless feed: waiting at list end<br><sub>time at the end of the feed before the next page shows</sub> | 0–0.2 s | 0–0.4 s |
| **Rows of same height** | | |
| Late frames per scroll<br><sub>stutters: moments the picture froze for at least one refresh</sub> | 0 | 5–6 |
| Slowest 1% of frames<br><sub>worst hitches: 11 ms looks smooth, 100 ms is a freeze you see</sub> | 11.8–12.1 ms | 17.1–20.8 ms |
| Rows on screen after reload<br><sub>from new data to rows on screen</sub> | 11 ms | 22–24 ms |
| Memory | 224 MB | 226 MB |
| **Rows of different heights** | | |
| Late frames per scroll | 1 | 2–5 |
| Slowest 1% of frames | 12.0–12.4 ms | 13.8–17.3 ms |
| Rows on screen after reload | 10–11 ms | 16–19 ms |
| Memory | 290 MB | 225 MB |

All four lists side by side (with DrawnUI for .NET and CollectionView): [DrawnUi.ListBench](https://github.com/taublast/DrawnUi.ListBench).

## Results in the browser

The web builds are live: [listbench.drawnui.net](https://listbench.drawnui.net) (DrawnUI for Rust), [listbenchfl.drawnui.net](https://listbenchfl.drawnui.net) (Flutter, WebAssembly) and [listbenchfljs.drawnui.net](https://listbenchfljs.drawnui.net) (Flutter, standard JavaScript build). Add `?bench=view&rows=uneven` to open a list directly.

Chrome on the same BV8800, 3 runs each, DrawnUI for Rust 1.4.3:

| | DrawnUI for Rust | Flutter, WebAssembly | Flutter, standard |
|---|---|---|---|
| App start, first visit with download<br><sub>median of 10, from a frame-by-frame recording of the page</sub> | 2.11 s | 2.58 s | 3.20 s |
| App start, return visit | 1.18 s | 1.70 s | 1.32 s |
| Download, compressed | 2.8 MB | 2.3 MB | 2.7 MB |
| Rows of same height: late frames / slowest 1% | 8–12 / 18–20 ms | 11–12 / 26–35 ms | 10–16 / 24–27 ms |
| Rows of different heights: late frames / slowest 1% | 6–15 / 17–22 ms | 13–15 / 22–27 ms | 9–24 / 20–29 ms |
| Endless feed, same height: late frames / waiting at list end | 7–14 / 0.8 s | 26–31 / 2.0–2.3 s | 60–64 / 2.3 s |
| Endless feed, different heights: late frames / waiting | 21–30 / 0 s | 31–59 / 0.3 s | 60–76 / 0.3–0.4 s |

On a desktop PC all three draw every frame; app start there was 0.22 s, 0.35 s and 0.48 s.
## What the app does

- **Data**: 10,000 contact cards from a seeded generator. It's a port of .NET's `Random(42)` and produces JSON byte for byte identical to the .NET bench (`cargo test --lib` checks it). Same four timed phases as the original: JSON, LINQ, Dates, Bind.
- **Row**: avatar with initials, name, email, two tag pills, score pill, department and status dot. Rows of different heights add a bio of 1 to 4 lines. Each row is cached as one picture (`CacheType::Image`, a GPU texture). In the browser, `?cache=operations|none|image` picks another cache type to compare.
- **Rows of same height**: `MeasuringStrategy::MeasureFirst`. **Rows of different heights**: `MeasureVisible`. Cells are recycled (`items(count, template, bind)`).
- **List test**: 1 cold and 14 warm loads, then one scroll of 20,000 points at constant speed over 5 seconds, moved once per frame from code.
- **Endless feed**: 50-row pages, next page asked 20 rows before the end, 800 ms of simulated network, 12 s of real flings sent by adb.

## What is measured

Each check prints one `LISTBENCH` line to logcat (tag `listbench`):

- `frames`, `median`, `p95`, `p99`, `max`: gaps between drawn frames (wall clock at the start of each frame);
- `long`: late frames, over 1.5 times the median frame;
- `cpuP50`, `cpuP99`: CPU time per frame;
- `ws`: resident memory (`/proc/self/statm`);
- `rowBinds`: rows bound during the scroll;
- `reload`: from binding the new items to the first frame that shows rows;
- `atEndMs`: time spent at the end of the feed waiting for the next page.

App start is read from screen recordings, frame by frame: from the tap on the icon to the first frame with content. The app was not on its first run after install. Both apps were started 40 times each, alternating, from a stopped app; DrawnUI for Rust showed its content first in 39 of 40 rounds. The first frame with content is found by a script on the recording's own frame timestamps: the first frame where the app's content starts to appear, by the same rule for both apps.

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

The same app runs in a browser (WebAssembly, WebGL):

```
pwsh dev/web.ps1          # builds into dist\: the page, ListBenchRust.js / .wasm, Roboto, drawnui_host.js
```

Serve `dist` over http and open `index.html`. Needs [emsdk](https://emscripten.org/docs/getting_started/downloads.html) and `rustup target add wasm32-unknown-emscripten`; Skia comes prebuilt. The page keeps out of the browser's history, so it can be embedded in an `<iframe>`. The browser has no threads here, so the data is prepared on the main thread. Checks run from the page address: `?bench=list|loadmore|view&rows=even|uneven`, results in the browser console.

## Links

- DrawnUI for Rust: [repo](https://github.com/DrawnUi/DrawnUi.Rust), [crate](https://crates.io/crates/drawnui), [demo in your browser](https://hellorust.drawnui.net)
- DrawnUI for .NET: [drawnui.net](https://drawnui.net)
- Data generator and row design: "Virtual list (10k items)" page of the [HorusStudio Material Design Controls](https://github.com/HorusSoftwareUY/Maui.MaterialDesignControls) sample by Seba Cabrera
