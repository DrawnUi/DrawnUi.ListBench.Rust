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
// BenchFlutter's Material 3 dark colors (seed #6750A4): the app bar title, the filled button and its disabled look
const ON_SURFACE: Color = hex(0xE6E0E9);
const PRIMARY: Color = hex(0xD0BCFF);
const ON_PRIMARY: Color = hex(0x381E72);
const DISABLED_FILL: Color = Color::new(0x1FE6E0E9); // on-surface at 12 %
const DISABLED_TEXT: Color = Color::new(0x61E6E0E9); // on-surface at 38 %

const SCROLL_DISTANCE: f64 = 20_000.0; // points, about 250 rich rows
const SCROLL_MS: f64 = 5_000.0;
const WARM_RUNS: u32 = 14;
const HUMAN_PAUSE_MS: f64 = 1_200.0;
const PAGE_SIZE: usize = 50;
const ROWS_AHEAD: usize = 20;
/// Flutter's ListView builds rows this far (logical px) past the viewport and asks for the next page while building
/// them (its default cache extent): the scroll asks the same distance earlier, so every twin asks at one point.
const BUILD_AHEAD: f32 = 250.0;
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
enum Screen {
    Menu,
    Bench,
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
    screen: Screen,
    /// The bench was opened from the menu: its app bar has a back arrow, Back returns to the menu.
    from_menu: bool,
    mode: Mode,
    uneven: bool,
    autorun: bool,
    root: Handle<SkiaLayout>,
    scroll: Handle<SkiaScroll>,
    /// The feed's load-more distance is set from the rows measured (LoadMorePage.cs SetDistanceFromRows).
    distance_set: bool,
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
    /// Points the constant-speed scroll has moved so far.
    scrolled: f64,
    ready_logged: bool,
    first_frame_at: Option<f64>,
    startup_logged: bool,
    clock: probe::Clock,
    pages: u32,
    page_busy: bool,
    /// Start of the frame this tick runs in (ns, the marks' clock).
    tick_ns: i64,
    bind_ns: i64,
    was_moving: bool,
    was_at_end: bool,
    /// The page's frame function runs: only while something needs it, so a resting page draws nothing (as Flutter's).
    looping: bool,
}

impl App {
    fn new(mode: Mode, uneven: bool, autorun: bool) -> Self {
        Self {
            screen: if autorun { Screen::Bench } else { Screen::Menu },
            from_menu: false,
            mode,
            uneven,
            autorun,
            root: Handle::default(),
            scroll: Handle::default(),
            distance_set: false,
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
            scrolled: 0.0,
            ready_logged: false,
            first_frame_at: None,
            startup_logged: false,
            clock: probe::Clock::default(),
            pages: 0,
            page_busy: false,
            tick_ns: 0,
            bind_ns: 0,
            was_moving: false,
            was_at_end: false,
            looping: false,
        }
    }

    /// Opens a check from the menu, as a fresh page (BenchFlutter pushes a new page): one cold-style run, no protocol.
    fn open(&mut self, mode: Mode, uneven: bool, cx: &mut Cx) {
        self.screen = Screen::Bench;
        self.from_menu = true;
        self.mode = mode;
        self.uneven = uneven;
        self.reset(cx);
        if let Some(mut list) = cx.get_mut(self.list) {
            list.set_measure_items_strategy(if uneven { MeasuringStrategy::MeasureVisible } else { MeasuringStrategy::MeasureFirst });
        }
        cx.set_viewport_offset_y(self.scroll, 0.0);
        self.load_items(cx);
    }

    /// Back to the menu; a run still on its way is dropped.
    fn back(&mut self, cx: &mut Cx) {
        self.screen = Screen::Menu;
        self.reset(cx);
    }

    fn reset(&mut self, cx: &mut Cx) {
        self.rx = None;
        self.loading = false;
        self.reveal = None;
        self.bind_at = None;
        self.runs = 0;
        self.pages = 0;
        self.page_busy = false;
        self.items.clear();
        self.all.clear();
        self.total_text = "—".into();
        self.run_label.clear();
        self.throughput = "tap Run benchmark".into();
        self.phases = "JSON — · LINQ — · Dates — · Bind —".into();
        cx.items_reset(self.list);
    }

    /// One run of the benchmark: empty the list (it blinks, as in the bench), phases 1-3 on a thread.
    fn load_items(&mut self, cx: &mut Cx) {
        if self.loading || self.reveal.is_some() {
            return;
        }
        self.wake(cx);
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
        let work = move || {
            let json = json.unwrap_or_else(|| Arc::new(data::build_json(data::ITEM_COUNT)));
            let phases = data::run_phases(&json);
            let _ = tx.send((json, phases));
        };
        // the browser build has no threads: there the phases run here, and the next frame binds them
        if cfg!(target_os = "emscripten") {
            work();
        } else {
            std::thread::spawn(work);
        }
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
            self.bind_ns = probe::now_ns();
        } else {
            self.all = r.items;
            self.items = self.all.drain(..PAGE_SIZE).collect();
            cx.items_reset(self.list);
            self.distance_set = false;
        }
        let bind = sw.elapsed().as_millis();
        let total = r.total + bind;
        self.runs += 1;
        self.run_label = if self.runs == 1 { "to load data, cold".into() } else { format!("to load data, warm #{}", self.runs) };
        self.phases = format!("JSON {} ms · LINQ {} ms · Dates {} ms · Bind {bind} ms", r.json, r.linq, r.dates);
        let per_second = if total > 0 { data::ITEM_COUNT as u128 * 1000 / total } else { 0 };
        self.throughput = format!("10,000 items · {} items/s", thousands(per_second));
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
        let previous_tick_ns = std::mem::replace(&mut self.tick_ns, probe::now_ns());
        // startup: process start to the end of the first frame (its start plus the CPU time it took, read on the next one)
        if !self.startup_logged {
            match self.first_frame_at {
                None => {
                    self.first_frame_at = probe::since_start_ms();
                    // no process clock (the browser has no /proc): nothing to log, and no file reads on every frame
                    if self.first_frame_at.is_none() {
                        self.startup_logged = true;
                    }
                    // for the on-screen check: SurfaceFlinger's frame times are on this clock
                    else if let Some(start) = probe::start_monotonic_ms() {
                        probe::log(&format!("startMono kind=rust ms={start:.0}"));
                    }
                }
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
            // the host takes the first frame presented from the one that drew the rows (the previous frame) on
            let run = format!(" run={}", self.runs);
            probe::mark("bind", self.bind_ns, &run);
            probe::mark("rows", previous_tick_ns, &run);
            if probe::diag() {
                probe::log(&format!("rows kind=rust run={} ms={:.1} {}", self.runs, self.last_rows_ms, probe::memory()));
            }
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
        // the scroll asks for the next page 20 rows (at the height of the rows measured so far) plus Flutter's
        // build-ahead before the end, as LoadMorePage.cs sets LoadMoreOffset once the first page is measured
        if self.mode == Mode::LoadMore && !self.distance_set && !self.items.is_empty() {
            let height = cx.find::<SkiaScroll>(self.scroll).zip(cx.base(self.scroll)).map(|(s, b)| s.content_size().height / b.scale.max(0.1));
            if let Some(height) = height.filter(|h| *h > 0.0) {
                let distance = ROWS_AHEAD as f32 * height / self.items.len() as f32 + BUILD_AHEAD;
                if let Some(mut s) = cx.get_mut(self.scroll) {
                    s.set_load_more_offset(distance);
                }
                self.distance_set = true;
                probe::log(&format!("loadmore distance={distance:.0}pt"));
            }
        }
        if self.autorun {
            self.autorun_step(now_ms, cx);
        }
        touched
    }

    fn idle(&self) -> bool {
        !self.loading && self.reveal.is_none() && self.rx.is_none()
    }

    /// Something the page does on every frame: a run on its way, the reveal, the rows mark, the scroll, the feed.
    fn wants_frames(&self) -> bool {
        !self.startup_logged
            || !self.idle()
            || self.bind_at.is_some()
            || (self.screen == Screen::Bench && self.mode == Mode::LoadMore)
            || matches!(self.step, Step::Scroll | Step::Watch)
    }

    /// Starts the page's frame function again when it rests.
    fn wake(&mut self, cx: &mut Cx) {
        if !std::mem::replace(&mut self.looping, true) {
            cx.start_frame_loop(self.root, tick);
        }
    }

    /// The frame function rests: the protocol's next step comes back at its time, with no frames in between.
    fn rest(&mut self, now_ms: f64, cx: &mut Cx) {
        self.looping = false;
        if !self.autorun || self.screen != Screen::Bench {
            return;
        }
        let at = match self.step {
            Step::Runs if self.runs > 0 => self.idle_since + HUMAN_PAUSE_MS,
            Step::Ready => self.step_at + if self.ready_logged { 4000.0 } else { 2000.0 },
            _ => return,
        };
        cx.after(self.root, (at - now_ms).max(0.0) as f32, |app: &mut App, cx| app.wake(cx));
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
                    probe::mark("watch-start", self.tick_ns, "");
                    if probe::diag() {
                        self.clock.start(BINDS.load(Ordering::Relaxed));
                    }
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
                    if probe::diag() {
                        self.clock.start(BINDS.load(Ordering::Relaxed));
                    }
                    probe::mark("scroll-start", self.tick_ns, "");
                    self.step = Step::Scroll;
                    self.step_at = now_ms;
                    self.scrolled = 0.0;
                }
            }
            Step::Scroll => {
                if probe::diag() {
                    self.clock.sample(cx);
                }
                let progress = ((now_ms - self.step_at) / SCROLL_MS).min(1.0);
                // by steps, as the other lists move: ScrollBy counts as scrolling, as a finger does
                let to = progress * SCROLL_DISTANCE;
                cx.scroll_by(self.scroll, 0.0, (to - self.scrolled) as f32);
                self.scrolled = to;
                if progress >= 1.0 {
                    probe::mark("scroll-end", self.tick_ns, "");
                    let line = if probe::diag() { self.clock.summary(BINDS.load(Ordering::Relaxed), None) } else { String::new() };
                    probe::log(&format!("scroll kind=rust {line} reload={:.1}", self.last_rows_ms));
                    probe::log("autorun done");
                    self.step = Step::Done;
                }
            }
            Step::Watch => {
                // the list sits at its end (scrolled as far as it goes) while the next page is on its way
                let at_end = self.page_busy
                    && cx.find::<SkiaScroll>(self.scroll).zip(cx.base(self.scroll)).is_some_and(|(s, b)| {
                        let scale = b.scale.max(0.1);
                        s.viewport_offset_y() <= -(s.content_size().height - b.rect.height()).max(0.0) / scale + 1.0
                    });
                if probe::diag() {
                    self.clock.sample_at_end(cx, at_end);
                }
                // the host scores frame gaps only while the list moves, and adds up the time it sits at its end
                let moving = cx.find::<SkiaScroll>(self.scroll).is_some_and(|s| s.is_user_panning() || s.is_animating());
                if moving != self.was_moving {
                    probe::mark(if moving { "move-on" } else { "move-off" }, self.tick_ns, "");
                    self.was_moving = moving;
                }
                if at_end != self.was_at_end {
                    probe::mark(if at_end { "end-on" } else { "end-off" }, self.tick_ns, "");
                    self.was_at_end = at_end;
                }
                if now_ms - self.step_at >= WATCH_MS {
                    probe::mark("watch-end", self.tick_ns, "");
                    let line = if probe::diag() { self.clock.summary(BINDS.load(Ordering::Relaxed), Some(())) } else { String::new() };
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

/// The page's frame function: runs once per drawn frame while the page has work (`App::wants_frames`), as the
/// platform frame callback the bench uses (Choreographer); a resting page asks for no frames.
fn tick(_control: ControlId, time_ms: f64, state: &mut dyn Any, cx: &mut Cx) -> FrameTick {
    let app = state.downcast_mut::<App>().expect("app state");
    let touched = app.tick(time_ms, cx);
    let keep = app.wants_frames();
    if !keep {
        app.rest(time_ms, cx);
    }
    FrameTick { keep, state_touched: touched }
}

// Material icons as BenchFlutter draws them (glyphs of Flutter's MaterialIcons-Regular font, 512 units).
const ICON_VIEW_AGENDA_OUTLINED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><path d="M405 277H107C83 277 64 297 64 320V405C64 429 83 448 107 448H405C429 448 448 429 448 405V320C448 297 429 277 405 277ZM405 405H107V320H405V405ZM405 64H107C83 64 64 83 64 107V192C64 215 83 235 107 235H405C429 235 448 215 448 192V107C448 83 429 64 405 64ZM405 192H107V107H405V192Z"/></svg>"#;
const ICON_NOTES: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><path d="M64 384H320V341H64V384ZM64 128V171H448V128H64ZM64 277H448V235H64V277Z"/></svg>"#;
const ICON_DYNAMIC_FEED_OUTLINED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><path d="M171 171H128V320C128 343 147 363 171 363H363V320H171V171ZM427 64H256C233 64 213 83 213 107V235C213 258 233 277 256 277H427C450 277 469 258 469 235V107C469 83 450 64 427 64ZM427 235H256V149H427V235ZM85 256H43V405C43 429 62 448 85 448H277V405H85V256ZM171 171H128V320C128 343 147 363 171 363H363V320H171V171ZM427 64H256C233 64 213 83 213 107V235C213 258 233 277 256 277H427C450 277 469 258 469 235V107C469 83 450 64 427 64ZM427 235H256V149H427V235ZM85 256H43V405C43 429 62 448 85 448H277V405H85V256Z"/></svg>"#;
const ICON_PLAYLIST_ADD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><path d="M299 213H64V256H299V213ZM299 128H64V171H299V128ZM384 299V213H341V299H256V341H341V427H384V341H469V299H384ZM64 341H213V299H64V341Z"/></svg>"#;
const ICON_CHEVRON_RIGHT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><path d="M213 128 183 158 281 256 183 354 213 384 341 256 213 128Z"/></svg>"#;
const ICON_ARROW_BACK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><path d="M427 235H167L286 115L256 85L85 256L256 427L286 397L167 277H427V235Z"/></svg>"#;

const ON_SURFACE_VARIANT: Color = hex(0xCAC4D0);
const PRIMARY_CONTAINER: Color = hex(0x4D3D75); // as BenchFlutter's CircleAvatar draws on the BV8800
/// Material 3 text lines (bodyMedium 1.43, bodyLarge 1.5 x the font size) against a label's own 1.172 x.
const BODY_MEDIUM_LINE: f32 = 1.43 / 1.172;
const BODY_LARGE_LINE: f32 = 1.5 / 1.172;
// Material 3 letter spacing in points (bodyMedium 0.25, bodyLarge 0.5, labelLarge 0.1): character_spacing 1 + it.
const BODY_MEDIUM_SPACING: f32 = 1.25;
const BODY_LARGE_SPACING: f32 = 1.5;
const LABEL_LARGE_SPACING: f32 = 1.1;

fn build(app: &mut App) -> Build<SkiaLayout> {
    SkiaLayer::new().fill().background_color(PAGE).assign(&mut app.root).children((menu(), bench(app)))
}

/// The app bar of BenchFlutter: 56 points, the title at 16 points, or at 72 after a back arrow.
fn app_bar(title: impl Fn(&App) -> String + 'static, back: bool) -> Build<SkiaLayout> {
    SkiaLayout::new().fill_x().height_request(56).children((
        SkiaSvg::from_string(ICON_ARROW_BACK)
            .tint_color(ON_SURFACE)
            .width_request(24)
            .height_request(24)
            .margin((16, 0, 0, 0))
            .vertical_options(LayoutOptions::Center)
            .is_visible(false)
            .observe(move |me, app: &App| me.set_is_visible(back && app.from_menu))
            .on_tapped(|_me, app: &mut App, cx| app.back(cx)),
        SkiaLabel::new("")
            .font_size(22)
            .text_color(ON_SURFACE)
            .fill()
            .padding((16, 0))
            .vertical_text_alignment(TextAlignment::Center)
            .input_transparent(true)
            .observe(move |me, app: &App| {
                me.set_text(title(app));
                me.set_translation_x(if back && app.from_menu { 56.0 } else { 0.0 });
            }),
    ))
}

/// BenchFlutter's menu: intro line, then one filled card per check (avatar with icon, title, subtitle, chevron).
fn menu() -> Build<SkiaLayout> {
    SkiaStack::new()
        .fill()
        .spacing(0)
        .observe(|me, app: &App| me.set_is_visible(app.screen == Screen::Menu))
        .children((
            app_bar(|_| "Benchmarks DrawnUI".to_owned(), false),
            SkiaStack::new().spacing(0).padding(16).fill_x().children((
                SkiaLabel::new("10,000 rows, same data and look in DrawnUI and Flutter.")
                    .font_size(14)
                    .text_color(TEXT)
                    .opacity(0.75)
                    .line_height(BODY_MEDIUM_LINE)
                    .character_spacing(BODY_MEDIUM_SPACING)
                    .fill_x()
                    .margin((0, 0, 0, 16)),
                SkiaStack::new().spacing(10).fill_x().children((
                    menu_card("Even rows", "Every row same height", ICON_VIEW_AGENDA_OUTLINED, Mode::List, false),
                    menu_card("Uneven rows", "A bio of 1 to 4 lines", ICON_NOTES, Mode::List, true),
                    menu_card("Load more", "Endless feed, 50-row pages", ICON_DYNAMIC_FEED_OUTLINED, Mode::LoadMore, false),
                    menu_card("Load more, uneven", "Endless feed with bios", ICON_PLAYLIST_ADD, Mode::LoadMore, true),
                )),
            )),
        ))
}

fn menu_card(title: &str, subtitle: &str, icon: &'static str, mode: Mode, uneven: bool) -> Build<SkiaShape> {
    SkiaShape::new()
        .corner_radius(12)
        .background_color(HEADER)
        .fill_x()
        .height_request(84)
        .padding((16, 0))
        .on_tapped(move |_me, app: &mut App, cx| app.open(mode, uneven, cx))
        .children(SkiaLayout::new().fill().children((
            SkiaShape::new()
                .shape_type(ShapeType::Circle)
                .width_request(40)
                .height_request(40)
                .background_color(PRIMARY_CONTAINER)
                .vertical_options(LayoutOptions::Center)
                .children(SkiaSvg::from_string(icon).tint_color(PRIMARY).width_request(24).height_request(24).center()),
            SkiaStack::new().spacing(0).margin((56, 0, 40, 0)).fill_x().vertical_options(LayoutOptions::Center).children((
                SkiaLabel::new(title).font_size(16).font_family("RobotoMedium").font_weight(600).text_color(ON_SURFACE).line_height(BODY_LARGE_LINE).character_spacing(BODY_LARGE_SPACING).max_lines(1),
                SkiaLabel::new(subtitle).font_size(14).text_color(ON_SURFACE_VARIANT).line_height(BODY_MEDIUM_LINE).character_spacing(BODY_MEDIUM_SPACING).max_lines(1),
            )),
            SkiaSvg::from_string(ICON_CHEVRON_RIGHT)
                .tint_color(ON_SURFACE_VARIANT)
                .width_request(24)
                .height_request(24)
                .horizontal_options(LayoutOptions::End)
                .vertical_options(LayoutOptions::Center),
        )))
}

fn bench(app: &mut App) -> Build<SkiaLayout> {
    SkiaGrid::new()
        .fill()
        .row_definitions("Auto,Auto,*")
        .row_spacing(0)
        .observe(|me, app: &App| me.set_is_visible(app.screen == Screen::Bench))
        .children((
            app_bar(
                |app| {
                    match (app.mode, app.uneven) {
                        (Mode::List, false) => "DrawnUI, even rows",
                        (Mode::List, true) => "DrawnUI, uneven rows",
                        (Mode::LoadMore, false) => "DrawnUI, load more",
                        (Mode::LoadMore, true) => "DrawnUI, load more, uneven",
                    }
                    .to_owned()
                },
                true,
            )
            .row(0),
            stats_header().row(1),
            SkiaScroll::new()
                .fill()
                .assign(&mut app.scroll)
                .on_load_more(|_me, app: &mut App, cx| {
                    if app.mode == Mode::LoadMore {
                        app.load_page(cx);
                    }
                })
                .row(2)
                .content(
                SkiaStack::new()
                    .spacing(0)
                    .recycling_template(RecyclingTemplate::Enabled)
                    // even rows: every row has the height of the first one; uneven rows are measured as they come
                    .measure_items_strategy(if app.uneven { MeasuringStrategy::MeasureVisible } else { MeasuringStrategy::MeasureFirst })
                    .assign(&mut app.list)
                    .items(|app: &App| app.items.len(), row_cell, bind_row),
            ),
        ))
}

/// Result of the last run and the run button, as the bench's StatsHeader (one fixed height in every run and in the
/// other apps: the list gets the same room whatever the numbers say); the feed has a one-line status there instead.
fn stats_header() -> Build<SkiaLayout> {
    SkiaLayout::new().fill_x().children((
        SkiaShape::new()
            .corner_radius(16)
            .background_color(HEADER)
            .margin((16, 8))
            .padding((16, 12))
            .height_request(166)
            .fill_x()
            .observe(|me, app: &App| me.set_is_visible(app.mode == Mode::List))
            .children(SkiaStack::new().spacing(4).fill_x().children((
                SkiaRow::new().spacing(8).children((
                    SkiaLabel::new("")
                        .font_size(28)
                        .font_family("RobotoBold")
                        .text_color(TEXT)
                        .line_height(BODY_MEDIUM_LINE)
                        .character_spacing(BODY_MEDIUM_SPACING)
                        .max_lines(1)
                        .observe(|me, app: &App| me.set_text(app.total_text.as_str())),
                    SkiaLabel::new("")
                        .font_size(12)
                        .text_color(TEXT)
                        .line_height(BODY_MEDIUM_LINE)
                        .character_spacing(BODY_MEDIUM_SPACING)
                        .margin((0, 0, 0, 3))
                        .vertical_options(LayoutOptions::End)
                        .observe(|me, app: &App| me.set_text(app.run_label.as_str())),
                )),
                SkiaLabel::new("").font_size(12).text_color(TEXT).line_height(BODY_MEDIUM_LINE).character_spacing(BODY_MEDIUM_SPACING).max_lines(1).observe(|me, app: &App| me.set_text(app.throughput.as_str())),
                SkiaLabel::new("").font_size(12).text_color(TEXT).opacity(0.8).line_height(BODY_MEDIUM_LINE).character_spacing(BODY_MEDIUM_SPACING).max_lines(1).observe(|me, app: &App| me.set_text(app.phases.as_str())),
                // BenchFlutter's FilledButton: a pill 40 points tall, grayed while a run is going
                SkiaShape::new()
                    .corner_radius(20)
                    .height_request(40)
                    .fill_x()
                    // FilledButton's 48-point tap target around its 40-point pill: 4 points above it
                    .margin((0, 12, 0, 0))
                    .background_color(PRIMARY)
                    .observe(|me, app: &App| me.set_background_color(if app.idle() { PRIMARY } else { DISABLED_FILL }))
                    .on_tapped(|_me, app: &mut App, cx| app.load_items(cx))
                    .children(
                        SkiaLabel::new("Run benchmark")
                            .font_size(14)
                            .font_family("RobotoMedium")
                            .character_spacing(LABEL_LARGE_SPACING)
                            .text_color(ON_PRIMARY)
                            .center()
                            .observe(|me, app: &App| me.set_text_color(if app.idle() { ON_PRIMARY } else { DISABLED_TEXT })),
                    ),
            ))),
        // the feed's status line, as LoadMorePage.cs: 13 points, one line, 20 points tall
        SkiaLabel::new("")
            .font_size(13)
            .text_color(TEXT)
            .character_spacing(BODY_MEDIUM_SPACING)
            .margin((16, 8))
            .height_request(20)
            .max_lines(1)
            .vertical_text_alignment(TextAlignment::Center)
            .observe(|me, app: &App| {
                me.set_is_visible(app.mode == Mode::LoadMore);
                me.set_text(app.total_text.as_str());
            }),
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
fn row_cell() -> (Build<SkiaLayout>, RowHandles) {
    let mut h = RowHandles::default();
    let pill = |out: &mut Handle<SkiaLabel>| {
        SkiaShape::new()
            .corner_radius(9)
            .padding((7, 2))
            .background_color(PILL)
            .children(SkiaLabel::new("").character_spacing(BODY_MEDIUM_SPACING).font_size(10).text_color(ON_PILL).assign(out))
    };
    let tags = SkiaRow::new().spacing(4).children((pill(&mut h.tag1), pill(&mut h.tag2)));
    let cell = SkiaLayout::new().fill_x().padding((16, 4)).use_cache(probe::row_cache()).children(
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
                        SkiaLabel::new("").character_spacing(BODY_MEDIUM_SPACING)
                            .font_size(15)
                            .font_family("RobotoBold")
                            .text_color(Color::WHITE)
                            .center()
                            .assign(&mut h.initials),
                    ),
                SkiaStack::new().spacing(3).vertical_options(LayoutOptions::Center).column(1).children((
                    SkiaLabel::new("").character_spacing(BODY_MEDIUM_SPACING).font_size(15).font_family("RobotoBold").text_color(TEXT).max_lines(1).assign(&mut h.title),
                    SkiaLabel::new("").character_spacing(BODY_MEDIUM_SPACING).font_size(11).text_color(TEXT).opacity(0.7).max_lines(1).assign(&mut h.email),
                    SkiaLabel::new("").character_spacing(BODY_MEDIUM_SPACING).font_size(12).text_color(TEXT).opacity(0.85).fill_x().is_visible(false).assign(&mut h.bio),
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
                                SkiaLabel::new("").character_spacing(BODY_MEDIUM_SPACING)
                                    .font_size(12)
                                    .font_family("RobotoBold")
                                    .text_color(Color::WHITE)
                                    .assign(&mut h.score),
                            ),
                        SkiaLabel::new("").character_spacing(BODY_MEDIUM_SPACING)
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
                            SkiaLabel::new("").character_spacing(BODY_MEDIUM_SPACING)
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

/// 83333 -> "83,333", as BenchFlutter writes it.
fn thousands(n: u128) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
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
    if let Some(mut bio) = cx.get_mut(h.bio) {
        bio.set_is_visible(app.uneven);
        if app.uneven {
            bio.set_text(item.bio().to_owned());
        }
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
        // a list opened at launch with one cold run and no protocol (screenshots, start-up videos)
        Some("view") => (Mode::List, false),
        _ => (Mode::List, false),
    };
    let view = setting.starts_with("view");
    let uneven = parts.next() == Some("uneven");
    let _ = MODE.set((mode, uneven, autorun, view));
    drawnui::run_sized("List Benchmarks", 412.0, 900.0, || {
        let (mode, uneven, autorun, view) = *MODE.get().expect("mode");
        let mut app = App::new(mode, uneven, autorun);
        if view {
            app.screen = Screen::Bench;
        }
        let mut started = false;
        Box::new(system_roboto(Ui::new(app, build))

        .on_canvas_resized(move |app: &mut App, _size, cx| {
            if !std::mem::replace(&mut started, true) {
                // a check opened at launch arrives with data: its first (cold) run starts with the page
                if app.screen == Screen::Bench {
                    app.load_items(cx);
                }
                app.wake(cx);
            }
        })
        // Android Back on a check opened from the menu returns to the menu (as BenchFlutter's page pop)
        .on_key_down(|app: &mut App, event, cx| {
            if event.key == "BrowserBack" && app.screen == Screen::Bench && app.from_menu {
                app.back(cx);
                return true;
            }
            false
        }))
    });
}

/// Roboto from the phone (/system/fonts: the faces Flutter draws with), nothing shipped in the app. DrawnUI registers
/// bytes at the regular weight, so each face has its own name: the regular one is the default font, labels name
/// "RobotoMedium" or "RobotoBold". The browser has no system fonts: there the same three faces come with the page
/// (assets/). Elsewhere (desktop) the system default font stays.
fn system_roboto(ui: Ui<App>) -> Ui<App> {
    if cfg!(target_os = "emscripten") {
        return ui
            .font("Roboto", "assets/roboto-regular.ttf")
            .font("RobotoMedium", "assets/roboto-medium.ttf")
            .font("RobotoBold", "assets/roboto-bold.ttf");
    }
    let face = |name: &str| std::fs::read(format!("/system/fonts/Roboto-{name}.ttf")).ok();
    match (face("Regular"), face("Medium"), face("Bold")) {
        (Some(regular), Some(medium), Some(bold)) => {
            ui.font_bytes("Roboto", &regular).font_bytes("RobotoMedium", &medium).font_bytes("RobotoBold", &bold)
        }
        _ => ui,
    }
}

// run_sized takes a plain fn, so the launch setting reaches it through a static.
static MODE: std::sync::OnceLock<(Mode, bool, bool, bool)> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: drawnui::AndroidApp) {
    drawnui::set_android_app(app);
    run();
}
