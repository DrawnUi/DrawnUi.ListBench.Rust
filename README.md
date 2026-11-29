# ListBench Rust

DrawnUI for Rust twin of [DrawnUi.ListBench](../DrawnUi.ListBench) and [ListBench.Flutter](../ListBench.Flutter): the same 10,000-row list, the same data, the same row and the same measurements, on the same phone.

## Same as the other two

- **Data**: the bench's seeded generator (`.NET Random(42)` ported, byte-identical JSON, checked by `cargo test --lib`), the same four timed phases, logged as `LISTBENCH result`.
- **Row**: avatar with initials, name, email, two tag pills, score pill, department, status dot; same sizes, paddings and colors (dark theme, as the phone runs). Uneven rows add the 1 to 4 line bio. One cached bitmap per row (`CacheType::Image`, as the bench runs).
- **Even rows**: `MeasuringStrategy::MeasureFirst`. **Uneven rows**: `MeasureVisible`. Recycled cells (`items(count, template, bind)`).
- **List protocol**: 1 cold + 14 warm runs, then one scroll of 20,000 points at constant speed over 5 seconds, moved once per frame.
- **Load more**: 50-row pages, next page asked 20 rows before the end, 800 ms simulated network, 12 s of real flings sent by adb.

DrawnUI for Rust: crates.io `drawnui = "=1.3.1"`, Android drawn with Vulkan (the default).

## What is measured

`LISTBENCH scroll kind=rust`: `frames / median / p95 / p99 / max / long` = gaps between drawn frames (wall clock at the start of each frame), `long` = over 1.5x the median; `cpuP50 / cpuP99` = CPU time per frame; `ws` = resident memory; `rowBinds` = rows bound during the scroll; `reload` = bind to the first frame with rows.

## Run

```
pwsh dev/android.ps1
adb shell setprop debug.listbench list,uneven
adb shell am start -n com.drawnui.listbench_rust/com.google.androidgamesdk.GameActivity
adb logcat -s listbench
```

- `debug.listbench`: `list,even`, `list,uneven`, `loadmore,even`, `loadmore,uneven`
- `dev/run-all.sh [rounds]` runs all four checks.
