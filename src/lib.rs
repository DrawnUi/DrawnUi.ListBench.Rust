//! DrawnUI for Rust twin of DrawnUi.ListBench: the same 10k rich-row list, the same runs and the same LISTBENCH log
//! lines, so its numbers sit next to the Flutter, DrawnUI .NET and CollectionView ones from the same phone.
//!
//! Hands-free runs: `adb shell setprop debug.listbench list,even` (or `list,uneven`, `loadmore,even`,
//! `loadmore,uneven`), then start the app. Desktop: the `LISTBENCH` environment variable, same values.

mod data;
mod probe;

use std::any::Any;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Instant;

use drawnui::FrameTick;
use drawnui::prelude::*;

use data::{Item, Phases};

const fn hex(rgb: u32) -> Color {
    Color::new(0xFF00_0000 | rgb)
}

// The bench's dark theme colors (the BV8800 runs in night mode; Android reports no system theme to the app).
const PAGE: Color = hex(0x141218);
const HEADER: Color = hex(0x2B2930);
const SURFACE: Color = hex(0x36343B);
const PILL: Color = hex(0x4A4458);
const ON_PILL: Color = hex(0xE8DEF8);
const TEXT: Color = Color::WHITE;

const SCROLL_DISTANCE: f64 = 20_000.0; // points, about 250 rich rows
const SCROLL_MS: f64 = 5_000.0;
const WARM_RUNS: u32 = 14;
const HUMAN_PAUSE_MS: f64 = 1_200.0;
const PAGE_SIZE: usize = 50;
const ROWS_AHEAD: usize = 20;
const NETWORK_WAIT_MS: f32 = 800.0;
const WATCH_MS: f64 = 12_000.0;

/// Rows bound so far (a cell made or rebound to an item).
static BINDS: AtomicUsize = AtomicUsize::new(0);


#[derive(Clone, Copy, PartialEq)]
enum Mode {
    List,
    LoadMore,
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Runs,
    Ready,
    Scroll,
    Watch,
    Done,
}

pub struct App {
    mode: Mode,
    uneven: bool,
    autorun: bool,
    root: Handle<SkiaLayout>,
    scroll: Handle<SkiaScroll>,
    list: Handle<SkiaLayout>,
    items: Vec<Item>,
    all: Vec<Item>,
    json: Option<Arc<String>>,
    rx: Option<mpsc::Receiver<(Arc<String>, Phases)>>,
    total_text: String,
    run_label: String,
    throughput: String,
    phases: String,
    runs: u32,
    loading: bool,
    reveal: Option<(f64, u128)>,
    idle_since: f64,
    bind_at: Option<Instant>,
    last_rows_ms: f64,
    step: Step,
    step_at: f64,
    ready_logged: bool,
    first_frame_at: Option<f64>,
    startup_logged: bool,
    clock: probe::Clock,
    pages: u32,
    page_busy: bool,
}

impl App {
    fn new(mode: Mode, uneven: bool, autorun: bool) -> Self {
        Self {
            mode,
            uneven,
            autorun,
            root: Handle::default(),
            scroll: Handle::default(),
            list: Handle::default(),
            items: Vec::new(),
            all: Vec::new(),
            json: None,
            rx: None,
            total_text: "—".into(),
            run_label: String::new(),
            throughput: "tap Run benchmark".into(),
            phases: "JSON — · LINQ — · Dates — · Bind —".into(),
            runs: 0,
            loading: false,
            reveal: None,
            idle_since: 0.0,
            bind_at: None,
            last_rows_ms: 0.0,
            step: Step::Runs,
            step_at: 0.0,
            ready_logged: false,
            first_frame_at: None,
            startup_logged: false,
            clock: probe::Clock::default(),
            pages: 0,
            page_busy: false,
        }
    }

    /// One run of the benchmark: empty the list (it blinks, as in the bench), phases 1-3 on a thread.
    fn load_items(&mut self, cx: &mut Cx) {
        if self.loading || self.reveal.is_some() {
            return;
        }
        self.loading = true;
        self.phases = "JSON … · LINQ … · Dates … · Bind …".into();
        self.total_text = "…".into();
        self.throughput = "running".into();
        if self.mode == Mode::List {
            self.items.clear();
            cx.items_reset(self.list);
        }
        let (tx, rx) = mpsc::channel();
        let json = self.json.clone();
        std::thread::spawn(move || {
            let json = json.unwrap_or_else(|| Arc::new(data::build_json(data::ITEM_COUNT)));
            let phases = data::run_phases(&json);
            let _ = tx.send((json, phases));
        });
        self.rx = Some(rx);
    }

    /// Phase 4: bind on the UI thread.
    fn arrived(&mut self, json: Arc<String>, r: Phases, now_ms: f64, cx: &mut Cx) {
        self.json = Some(json);
        let sw = Instant::now();
        if self.mode == Mode::List {
            self.items = r.items;
            cx.items_reset(self.list);
            self.bind_at = Some(sw);
        } else {
            self.all = r.items;
            self.items = self.all.drain(..PAGE_SIZE).collect();
            cx.items_reset(self.list);
        }
        let bind = sw.elapsed().as_millis();
        let total = r.total + bind;
        self.runs += 1;
        self.run_label = if self.runs == 1 { "cold".into() } else { format!("warm #{}", self.runs) };
        self.phases = format!("JSON {} ms · LINQ {} ms · Dates {} ms · Bind {bind} ms", r.json, r.linq, r.dates);
        let per_second = if total > 0 { data::ITEM_COUNT as u128 * 1000 / total } else { 0 };
        self.throughput = format!("10,000 items · {per_second} items/s");
        probe::log(&format!(
            "result run={} label={} total={total} json={} linq={} dates={} bind={bind}",
            self.runs,
            self.run_label.replace(' ', "_"),
            r.json,
            r.linq,
            r.dates
        ));
        self.loading = false;
        self.reveal = Some((now_ms, total));
    }

    /// Everything the page does per frame: results arriving, the reveal, the hands-free protocol, the clocks.
    fn tick(&mut self, now_ms: f64, cx: &mut Cx) -> bool {
        let mut touched = false;
        // startup: process start to the end of the first frame (its start plus the CPU time it took, read on the next one)
        if !self.startup_logged {
            match self.first_frame_at {
                None => self.first_frame_at = probe::since_start_ms(),
                Some(at) => {
                    self.startup_logged = true;
                    probe::log(&format!("startup kind=rust firstFrameMs={:.0}", at + cx.frame_stats().frame_time_ms as f64));
                }
            }
        }
        if let Some((json, r)) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.rx = None;
            self.arrived(json, r, now_ms, cx);
            touched = true;
        }
        // bind to the first frame with rows: this tick starts the frame after the one that drew them
        if let Some(at) = self.bind_at
            && cx.find::<SkiaLayout>(self.list).and_then(|l| l.visible_items()).is_some()
        {
            self.bind_at = None;
            self.last_rows_ms = at.elapsed().as_secs_f64() * 1000.0;
            probe::log(&format!("rows kind=rust run={} ms={:.1} {}", self.runs, self.last_rows_ms, probe::memory()));
        }
        if let Some((start, total)) = self.reveal {
            let t = (now_ms - start) / 420.0;
            if t < 1.0 {
                let eased = 1.0 - (1.0 - t).powi(3);
                self.total_text = format!("{} ms", (total as f64 * eased).round());
            } else {
                self.total_text = format!("{total} ms");
                self.reveal = None;
                self.idle_since = now_ms;
            }
            touched = true;
        }
        // the next page is asked for 20 rows before the end of what is on screen (CollectionView
        // RemainingItemsThreshold); not from bind: MeasureVisible binds rows ahead to measure them
        if self.mode == Mode::LoadMore
            && cx.find::<SkiaLayout>(self.list).and_then(|l| l.visible_items()).is_some_and(|(_, last)| last + ROWS_AHEAD >= self.items.len())
        {
            self.load_page(cx);
        }
        if self.autorun {
            self.autorun_step(now_ms, cx);
        }
        touched
    }

    fn idle(&self) -> bool {
        !self.loading && self.reveal.is_none() && self.rx.is_none()
    }

    fn autorun_step(&mut self, now_ms: f64, cx: &mut Cx) {
        match self.step {
            Step::Runs if self.mode == Mode::List => {
                if self.idle() && self.runs > 0 && now_ms - self.idle_since >= HUMAN_PAUSE_MS {
                    if self.runs <= WARM_RUNS {
                        self.load_items(cx);
                    } else {
                        self.step = Step::Ready;
                        self.step_at = now_ms;
                    }
                }
            }
            Step::Runs => {
                // the feed: one run builds the data, then 3 s before the host's flings
                if self.idle() && self.runs > 0 && now_ms - self.idle_since >= 3000.0 {
                    probe::log("scroll ready kind=rust");
                    self.clock.start(BINDS.load(Ordering::Relaxed));
                    self.step = Step::Watch;
                    self.step_at = now_ms;
                }
            }
            Step::Ready => {
                // as the bench: 2 s, the "ready" line (the host may reset its frame stats there), 2 s, the scroll
                let waited = now_ms - self.step_at;
                if waited >= 2000.0 && !std::mem::replace(&mut self.ready_logged, true) {
                    probe::log("scroll ready kind=rust");
                }
                if waited >= 4000.0 {
                    self.clock.start(BINDS.load(Ordering::Relaxed));
                    self.step = Step::Scroll;
                }
            }
            Step::Scroll => {
                let elapsed = self.clock.sample(cx);
                let progress = (elapsed / SCROLL_MS).min(1.0);
                cx.set_viewport_offset_y(self.scroll, -(progress * SCROLL_DISTANCE) as f32);
                if progress >= 1.0 {
                    let line = self.clock.summary(BINDS.load(Ordering::Relaxed), None);
                    probe::log(&format!("scroll kind=rust {line} reload={:.1}", self.last_rows_ms));
                    probe::log("autorun done");
                    self.step = Step::Done;
                }
            }
            Step::Watch => {
                // the list sits at its end while the next page is on its way
                let at_end = self.page_busy
                    && cx
                        .find::<SkiaLayout>(self.list)
                        .and_then(|l| l.visible_items())
                        .is_some_and(|(_, last)| last + 1 >= self.items.len());
                let elapsed = self.clock.sample_at_end(cx, at_end);
                if elapsed >= WATCH_MS {
                    let line = self.clock.summary(BINDS.load(Ordering::Relaxed), Some(()));
                    probe::log(&format!("loadmore kind=rust {line} rows={} pages={}", self.items.len(), self.pages));
                    probe::log("autorun done");
                    self.step = Step::Done;
                }
            }
            Step::Done => {}
        }
    }

    /// The next page of the feed, after the simulated network wait.
    fn load_page(&mut self, cx: &mut Cx) {
        if self.page_busy || self.all.is_empty() {
            return;
        }
        self.page_busy = true;
        probe::log(&format!("loadmore asked rows={}", self.items.len()));
        cx.after(self.root, NETWORK_WAIT_MS, |app: &mut App, cx| {
            let n = PAGE_SIZE.min(app.all.len());
            let at = app.items.len();
            app.items.extend(app.all.drain(..n));
            cx.items_inserted(app.list, at, n);
            app.pages += 1;
            app.total_text = format!("{} rows, {} pages loaded", app.items.len(), app.pages);
            app.page_busy = false;
        });
    }
}

/// The page's frame function: runs once per drawn frame for the whole session, as the platform frame callback the
/// bench uses (Choreographer).
fn tick(_control: ControlId, time_ms: f64, state: &mut dyn Any, cx: &mut Cx) -> FrameTick {
    let app = state.downcast_mut::<App>().expect("app state");
    let touched = app.tick(time_ms, cx);
    FrameTick { keep: true, state_touched: touched }
}

fn build(app: &mut App) -> Build<SkiaLayout> {
    let uneven = app.uneven;
    let title = match (app.mode, uneven) {
        (Mode::List, false) => "DrawnUI Rust, even rows",
        (Mode::List, true) => "DrawnUI Rust, uneven rows",
        (Mode::LoadMore, false) => "DrawnUI Rust, load more",
        (Mode::LoadMore, true) => "DrawnUI Rust, load more, uneven",
    };
    let list_mode = app.mode == Mode::List;
    SkiaGrid::new()
        .fill()
        .background_color(PAGE)
        .row_definitions("Auto,Auto,*")
        .row_spacing(0)
        .assign(&mut app.root)
        .children((
            // the app bar of the Flutter twin (56 points)
            SkiaLabel::new(title).font_size(22).text_color(TEXT).height_request(56).padding((16, 14)).fill_x().row(0),
            stats_header(list_mode).row(1),
            SkiaScroll::new().fill().assign(&mut app.scroll).row(2).content(
                SkiaStack::new()
                    .spacing(0)
                    .recycling_template(RecyclingTemplate::Enabled)
                    // even rows: every row has the height of the first one; uneven rows are measured as they come
                    .measure_items_strategy(if uneven { MeasuringStrategy::MeasureVisible } else { MeasuringStrategy::MeasureFirst })
                    .assign(&mut app.list)
                    .items(|app: &App| app.items.len(), move || row_cell(uneven), bind_row),
            ),
        ))
}

/// Result of the last run and the run button, as the bench's StatsHeader (one fixed height in every run and in the
/// other apps: the list gets the same room whatever the numbers say); the feed has a one-line status there instead.
fn stats_header(list_mode: bool) -> Build<SkiaLayout> {
    SkiaLayout::new().fill_x().children((
        SkiaShape::new()
            .corner_radius(16)
            .background_color(HEADER)
            .margin((16, 8))
            .padding((16, 12))
            .height_request(166)
            .fill_x()
            .is_visible(list_mode)
            .children(SkiaStack::new().spacing(4).fill_x().children((
                SkiaRow::new().spacing(8).children((
                    SkiaLabel::new("")
                        .font_size(28)
                        .font_attributes(FontAttributes::Bold)
                        .text_color(TEXT)
                        .max_lines(1)
                        .observe(|me, app: &App| me.set_text(app.total_text.as_str())),
                    SkiaLabel::new("")
                        .font_size(12)
                        .text_color(TEXT)
                        .vertical_options(LayoutOptions::End)
                        .observe(|me, app: &App| me.set_text(app.run_label.as_str())),
                )),
                SkiaLabel::new("").font_size(12).text_color(TEXT).max_lines(1).observe(|me, app: &App| me.set_text(app.throughput.as_str())),
                SkiaLabel::new("").font_size(12).text_color(TEXT).opacity(0.8).max_lines(1).observe(|me, app: &App| me.set_text(app.phases.as_str())),
                SkiaButton::new("Run benchmark").fill_x().margin((0, 8, 0, 0)).on_tapped(|_me, app: &mut App, cx| app.load_items(cx)),
            ))),
        // the feed's status line, as LoadMorePage.cs: 13 points, one line, 20 points tall
        SkiaLabel::new("")
            .font_size(13)
            .text_color(TEXT)
            .margin((16, 8))
            .height_request(20)
            .max_lines(1)
            .vertical_text_alignment(TextAlignment::Center)
            .is_visible(!list_mode)
            .observe(|me, app: &App| me.set_text(app.total_text.as_str())),
    ))
}

/// The controls of one row that a bind writes.
#[derive(Default)]
struct RowHandles {
    avatar: Handle<SkiaShape>,
    initials: Handle<SkiaLabel>,
    title: Handle<SkiaLabel>,
    email: Handle<SkiaLabel>,
    bio: Handle<SkiaLabel>,
    tag1: Handle<SkiaLabel>,
    tag2: Handle<SkiaLabel>,
    score_pill: Handle<SkiaShape>,
    score: Handle<SkiaLabel>,
    department: Handle<SkiaLabel>,
    dot: Handle<SkiaShape>,
    status: Handle<SkiaLabel>,
}

/// RichRowCell.cs of the bench: avatar with initials, name, email, optional bio, two tag pills, score pill,
/// department, status dot. Same sizes and paddings; the row is one cached bitmap (UseCache Image, as the bench runs).
fn row_cell(with_bio: bool) -> (Build<SkiaLayout>, RowHandles) {
    let mut h = RowHandles::default();
    let pill = |out: &mut Handle<SkiaLabel>| {
        SkiaShape::new()
            .corner_radius(9)
            .padding((7, 2))
            .background_color(PILL)
            .children(SkiaLabel::new("").font_size(10).text_color(ON_PILL).assign(out))
    };
    let tags = SkiaRow::new().spacing(4).children((pill(&mut h.tag1), pill(&mut h.tag2)));
    let cell = SkiaLayout::new().fill_x().padding((16, 4)).use_cache(CacheType::Image).children(
        SkiaShape::new().corner_radius(14).background_color(SURFACE).fill_x().padding((12, 10)).children(
            SkiaGrid::new().column_spacing(12).column_definitions("Auto,*,Auto").row_definitions("Auto").fill_x().children((
                SkiaShape::new()
                    .shape_type(ShapeType::Circle)
                    .width_request(44)
                    .height_request(44)
                    .vertical_options(LayoutOptions::Center)
                    .assign(&mut h.avatar)
                    .column(0)
                    .children(
                        SkiaLabel::new("")
                            .font_size(15)
                            .font_attributes(FontAttributes::Bold)
                            .text_color(Color::WHITE)
                            .center()
                            .assign(&mut h.initials),
                    ),
                SkiaStack::new().spacing(3).vertical_options(LayoutOptions::Center).column(1).children((
                    SkiaLabel::new("").font_size(15).font_attributes(FontAttributes::Bold).text_color(TEXT).max_lines(1).assign(&mut h.title),
                    SkiaLabel::new("").font_size(11).text_color(TEXT).opacity(0.7).max_lines(1).assign(&mut h.email),
                    SkiaLabel::new("").font_size(12).text_color(TEXT).opacity(0.85).fill_x().is_visible(with_bio).assign(&mut h.bio),
                    tags,
                )),
                SkiaStack::new()
                    .spacing(4)
                    .vertical_options(LayoutOptions::Center)
                    .horizontal_options(LayoutOptions::End)
                    .column(2)
                    .children((
                        SkiaShape::new()
                            .corner_radius(10)
                            .padding((9, 3))
                            .horizontal_options(LayoutOptions::End)
                            .assign(&mut h.score_pill)
                            .children(
                                SkiaLabel::new("")
                                    .font_size(12)
                                    .font_attributes(FontAttributes::Bold)
                                    .text_color(Color::WHITE)
                                    .assign(&mut h.score),
                            ),
                        SkiaLabel::new("")
                            .font_size(10)
                            .text_color(TEXT)
                            .opacity(0.75)
                            .horizontal_options(LayoutOptions::End)
                            .assign(&mut h.department),
                        SkiaRow::new().spacing(5).horizontal_options(LayoutOptions::End).children((
                            SkiaShape::new()
                                .shape_type(ShapeType::Circle)
                                .width_request(8)
                                .height_request(8)
                                .vertical_options(LayoutOptions::Center)
                                .assign(&mut h.dot),
                            SkiaLabel::new("")
                                .font_size(10)
                                .text_color(TEXT)
                                .vertical_options(LayoutOptions::Center)
                                .assign(&mut h.status),
                        )),
                    )),
            )),
        ),
    );
    (cell, h)
}

fn set_text(cx: &mut Cx, label: Handle<SkiaLabel>, text: &str) {
    if let Some(mut label) = cx.get_mut(label) {
        label.set_text(text.to_owned());
    }
}

fn set_fill(cx: &mut Cx, shape: Handle<SkiaShape>, color: Color) {
    if let Some(mut shape) = cx.get_mut(shape) {
        shape.set_background_color(color);
    }
}

fn bind_row(h: &RowHandles, app: &App, index: usize, cx: &mut Cx) {
    BINDS.fetch_add(1, Ordering::Relaxed);
    let item = &app.items[index];
    set_fill(cx, h.avatar, item.avatar_color);
    set_text(cx, h.initials, &item.initials);
    set_text(cx, h.title, &item.title);
    set_text(cx, h.email, &item.email);
    if app.uneven {
        set_text(cx, h.bio, item.bio());
    }
    set_text(cx, h.tag1, &item.tag1);
    set_text(cx, h.tag2, &item.tag2);
    set_fill(cx, h.score_pill, item.score_color);
    set_text(cx, h.score, &item.score_text);
    set_text(cx, h.department, &item.department);
    set_fill(cx, h.dot, item.status_color);
    set_text(cx, h.status, item.status_label);

}

pub fn run() {
    let setting = probe::setting().unwrap_or_default();
    let mut parts = setting.split([',', ' ']);
    let (mode, autorun) = match parts.next() {
        Some("list") => (Mode::List, true),
        Some("loadmore") => (Mode::LoadMore, true),
        // a list with one cold run and no protocol, to look at it (screenshots)
        Some("view") => (Mode::List, false),
        _ => (Mode::List, false),
    };
    let uneven = parts.next() == Some("uneven");
    let _ = MODE.set((mode, uneven, autorun));
    drawnui::run_sized("ListBench Rust", 412.0, 900.0, || {
        let (mode, uneven, autorun) = *MODE.get().expect("mode");
        let mut started = false;
        Box::new(Ui::new(App::new(mode, uneven, autorun), build).on_canvas_resized(move |app: &mut App, _size, cx| {
            if !std::mem::replace(&mut started, true) {
                // arrive with data: the first (cold) run starts with the page
                app.load_items(cx);
                cx.start_frame_loop(app.root, tick);
            }
        }))
    });
}

// run_sized takes a plain fn, so the launch setting reaches it through a static.
static MODE: std::sync::OnceLock<(Mode, bool, bool)> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: drawnui::AndroidApp) {
    drawnui::set_android_app(app);
    run();
}
