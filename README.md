# DrawnUi.ListBench.Rust

10,000-row recycled list on Android, built with [DrawnUI for Rust](https://github.com/DrawnUi/DrawnUi.Rust) (the `drawnui` crate). It's one of three twin apps that run the same benchmark:

| App | Built with | Repo |
|---|---|---|
| DrawnUI for Rust | `drawnui` crate, Skia, Vulkan | this repo |
| Flutter | Flutter 3.50 `ListView.builder` | [DrawnUi.ListBench.Flutter](https://github.com/DrawnUi/DrawnUi.ListBench.Flutter) |
| .NET MAUI | DrawnUI for .NET list and MAUI `CollectionView` in one app | [DrawnUi.ListBench](https://github.com/DrawnUi/DrawnUi.ListBench) |

All three use same data, same row design and size, same menu and header, same Roboto font (from the phone on Android, shipped with the page in the browser), and same measurements.

## Results: DrawnUI for Rust vs Flutter

Blackview BV8800 (90 Hz screen), Android, Release builds. Median of 5 runs (range in brackets), lower is better except frames drawn.

| | DrawnUI for Rust | Flutter |
|---|---|---|
| **General** | | |
| App start: tap on icon to first content<br><sub>median of 40 starts</sub> | 0.21 s (0.18–0.26) | 0.27 s (0.23–0.35) |
| **Endless feed, 16 flings** | | |
| Rows of same height: late frames<br><sub>stutters: moments the picture froze for at least one refresh</sub> | 0 (0–0) | 4 (2–6) |
| Rows of same height: waiting at list end<br><sub>time at the end of the feed before the next page shows</sub> | 0.33 s | 2.06 s |
| Rows of different heights: late frames | 0 (0–0) | 6 (4–7) |
| Rows of different heights: waiting at list end | 0 s | 0.18 s |
| **Rows of same height, scroll at constant speed** | | |
| Frames drawn (450 = every refresh)<br><sub>smoothness: a new picture on every screen refresh, 90 times a second</sub> | every frame | every frame |
| Late frames per scroll | 2 (1–3) | 5 (2–5) |
| Slowest 1% of frames<br><sub>worst hitches: 11 ms looks smooth, 100 ms is a freeze you see</sub> | 11 ms | 22 ms |
| Rows on screen after reload<br><sub>from new data to the first frame the display shows with rows</sub> | 37 ms | 50 ms |
| Memory (PSS) | 101 MB | 104 MB |
| **Rows of different heights, scroll at constant speed** | | |
| Frames drawn | every frame | every frame |
| Late frames per scroll | 1 (1–2) | 4 (1–5) |
| Slowest 1% of frames | 11 ms | 11 ms |
| Rows on screen after reload | 39 ms | 49 ms |
| Memory (PSS) | 167 MB | 104 MB |

All four lists side by side (with DrawnUI for .NET and CollectionView): [DrawnUi.ListBench](https://github.com/DrawnUi/DrawnUi.ListBench).

## Results in the browser

The web builds are live: [listbench.drawnui.net](https://listbench.drawnui.net) (DrawnUI for Rust), [listbenchfl.drawnui.net](https://listbenchfl.drawnui.net) (Flutter, WebAssembly) and [listbenchfljs.drawnui.net](https://listbenchfljs.drawnui.net) (Flutter, standard JavaScript build). Add `?bench=view&rows=uneven` to open a list directly.

Chrome on the same BV8800, median of 5 runs (range in brackets); app start and download from earlier runs:

| | DrawnUI for Rust | Flutter, WebAssembly | Flutter, standard |
|---|---|---|---|
| App start, first visit with download<br><sub>median of 10, from a frame-by-frame recording of the page</sub> | 2.11 s | 2.58 s | 3.20 s |
| App start, return visit | 1.18 s | 1.70 s | 1.32 s |
| Download, compressed | 2.8 MB | 2.3 MB | 2.7 MB |
| Rows of same height: late frames / slowest 1% | 3 (1–7) / 11 ms | 61 (52–73) / 33 ms | 11 (8–15) / 22 ms |
| Rows of different heights: late frames / slowest 1% | 14 (12–24) / 22 ms | 62 (50–90) / 33 ms | 7 (6–44) / 22 ms |
| Rows on screen after reload, same height | 59 ms | 66 ms | 76 ms |
| Endless feed, same height: late frames / waiting at list end | 3 (0–6) / 0.35 s | 108 (106–118) / 2.25 s | 26 (19–31) / 2.34 s |
| Endless feed, different heights: late frames / waiting | 9 (5–11) / 0 s | 114 (106–127) / 0.24 s | 26 (23–38) / 0.30 s |

On a desktop PC all three draw every frame; app start there was 0.22 s, 0.35 s and 0.48 s.
## What the app does

- **Data**: 10,000 contact cards from a seeded generator. It's a port of .NET's `Random(42)` and produces JSON byte for byte identical to the .NET bench (`cargo test --lib` checks it). Same four timed phases as the original: JSON, LINQ, Dates, Bind.
- **Row**: avatar with initials, name, email, two tag pills, score pill, department and status dot. Rows of different heights add a bio of 1 to 4 lines. Each row is cached as one picture (`CacheType::Image`, a GPU texture). In the browser, `?cache=operations|none|image` picks another cache type to compare.
- **Rows of same height**: `MeasuringStrategy::MeasureFirst`. **Rows of different heights**: `MeasureVisible`. Cells are recycled (`items(count, template, bind)`).
- **List test**: 1 cold and 14 warm loads, then one scroll of 20,000 points at constant speed over 5 seconds, moved once per frame from code.
- **Endless feed**: 50-row pages, next page asked 20 rows before the end, 800 ms of simulated network, 16 real flings over 12 s, sent through Android's input system.

## What is measured

How the numbers above are taken: from outside the apps, the same way for every app. `dev/measure.sh` in [DrawnUi.ListBench](https://github.com/DrawnUi/DrawnUi.ListBench) reads the frames the phone actually showed from Android's compositor (`dumpsys SurfaceFlinger --latency`), and Chrome's own frame trace for the web builds.

- A late frame is a gap of more than 1.5 refreshes (16.7 ms at 90 Hz) between two frames on screen.
- Rows on screen after reload: from binding the new items to the first frame the display showed with rows (median of the 14 warm reloads).
- Endless feed: scored only while the list moves; every app gets the same 16 flings through Android's input system.
- 5 rounds, the apps in a different order each round, Do Not Disturb on; runs where the phone had capped its CPU, was hot or low on battery are left out.

The app's own `LISTBENCH` lines are its marks for that script, plus its own diagnostics:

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
