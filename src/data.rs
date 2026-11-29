//! Same seeded data and the same timed phases as DrawnUi.ListBench (BenchmarkListViewModel.cs), which takes them from
//! the "Virtual list (10k items)" benchmark of the HorusStudio Material Design Controls sample.

use std::time::Instant;

use drawnui::prelude::Color;
use serde::Deserialize;

pub const ITEM_COUNT: usize = 10_000;
const DATA_SEED: i32 = 42;

/// System.Random(seed) of .NET (the seeded Knuth subtractive generator): byte-identical data.
struct DotNetRandom {
    seed: [i32; 56],
    inext: usize,
    inextp: usize,
}

impl DotNetRandom {
    const MBIG: i32 = i32::MAX;
    const MSEED: i32 = 161_803_398;

    fn new(seed: i32) -> Self {
        let mut s = [0i32; 56];
        let mut mj = Self::MSEED - seed.abs();
        s[55] = mj;
        let (mut mk, mut ii) = (1i32, 0usize);
        for _ in 1..55 {
            ii += 21;
            if ii >= 55 {
                ii -= 55;
            }
            s[ii] = mk;
            mk = mj - mk;
            if mk < 0 {
                mk += Self::MBIG;
            }
            mj = s[ii];
        }
        for _ in 1..5 {
            for i in 1..56 {
                let mut n = i + 30;
                if n >= 55 {
                    n -= 55;
                }
                s[i] = s[i].wrapping_sub(s[1 + n]);
                if s[i] < 0 {
                    s[i] += Self::MBIG;
                }
            }
        }
        Self { seed: s, inext: 0, inextp: 21 }
    }

    fn sample(&mut self) -> i32 {
        self.inext = if self.inext + 1 >= 56 { 1 } else { self.inext + 1 };
        self.inextp = if self.inextp + 1 >= 56 { 1 } else { self.inextp + 1 };
        let mut r = self.seed[self.inext].wrapping_sub(self.seed[self.inextp]);
        if r == Self::MBIG {
            r -= 1;
        }
        if r < 0 {
            r += Self::MBIG;
        }
        self.seed[self.inext] = r;
        r
    }

    fn next_double(&mut self) -> f64 {
        self.sample() as f64 * (1.0 / Self::MBIG as f64)
    }

    fn next(&mut self, max: usize) -> usize {
        (self.next_double() * max as f64) as usize
    }
}

const FIRST: [&str; 24] = [
    "James", "Olivia", "Ethan", "Emma", "Liam", "Ava", "Noah", "Sophia", "Mason", "Isabella", "Lucas", "Mia", "Henry",
    "Charlotte", "Owen", "Amelia", "Jack", "Harper", "Leo", "Evelyn", "Nathan", "Grace", "Oliver", "Chloe",
];
const LAST: [&str; 24] = [
    "Bennett", "Carter", "Mitchell", "Harrison", "Brooks", "Sullivan", "Parker", "Hayes", "Coleman", "Foster", "Reeves",
    "Wallace", "Hudson", "Barrett", "Fletcher", "Grayson", "Whitaker", "Sinclair", "Prescott", "Ashford", "Donovan",
    "Kingsley", "Marshall", "Rowland",
];
const DOMAINS: [&str; 4] = ["acme.io", "northwind.co", "globex.com", "initech.dev"];
const DEPARTMENTS: [&str; 13] = [
    "Engineering", "Engineering", "Engineering", "Engineering", "Sales", "Sales", "Sales", "Marketing", "Marketing",
    "Design", "Design", "Finance", "HR",
];
const TAGS: [[&str; 2]; 6] = [
    ["senior", "backend"], ["remote", "fulltime"], ["junior", "frontend"], ["lead", "mobile"], ["contract", "data"],
    ["intern", "devops"],
];

const fn hex(rgb: u32) -> Color {
    Color::new(0xFF00_0000 | rgb)
}
const SCORE_HIGH: Color = hex(0x2E7D32);
const SCORE_MID: Color = hex(0xEF6C00);
const SCORE_LOW: Color = hex(0xB3261E);
const ACTIVE: Color = hex(0x2E7D32);
const INACTIVE: Color = hex(0x79747E);
const AVATARS: [Color; 8] = [
    hex(0x5E35B1), hex(0x00897B), hex(0xC2185B), hex(0x1E88E5), hex(0xF4511E), hex(0x43A047), hex(0x6D4C41), hex(0x3949AB),
];

/// Uneven rows: a bio of 1 to 4 lines, picked by index so every runtime sees the same text.
const BIOS: [&str; 6] = [
    "Ships features.",
    "Owns the release pipeline and keeps the build green across every platform we support.",
    "Leads the mobile guild. Mentors new hires, reviews most pull requests and writes the internal style guide for the apps.",
    "Data person. Builds dashboards, cleans pipelines, answers the questions nobody else can, and still finds time to run the monthly knowledge-sharing session for the whole department.",
    "Remote since 2019.",
    "Designs the onboarding flow and tests every screen with real users before it ships.",
];

/// Days since 2020-01-01 as (year, month, day).
fn add_days(days: usize) -> (i32, u32, u32) {
    let (mut y, mut d) = (2020, days as i64);
    loop {
        let len = if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 366 } else { 365 };
        if d < len {
            break;
        }
        d -= len;
        y += 1;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let months = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut m = 0;
    while d >= months[m] {
        d -= months[m];
        m += 1;
    }
    (y, m as u32 + 1, d as u32 + 1)
}

pub fn build_json(count: usize) -> String {
    let mut rng = DotNetRandom::new(DATA_SEED);
    let mut sb = String::with_capacity(count * 190);
    sb.push('[');
    for i in 0..count {
        let first = FIRST[rng.next(FIRST.len())];
        let last = LAST[rng.next(LAST.len())];
        let dept = DEPARTMENTS[rng.next(DEPARTMENTS.len())];
        let tags = TAGS[rng.next(TAGS.len())];
        let score = ((rng.next_double() + rng.next_double() + rng.next_double()) / 3.0 * 100.0).clamp(0.0, 100.0) as i32;
        let (y, m, d) = add_days(rng.next(2190));
        let active = if rng.next_double() > 0.22 { "true" } else { "false" };
        let domain = DOMAINS[rng.next(DOMAINS.len())];
        let email = format!("{first}.{last}{}@{domain}", i % 97).to_lowercase();
        sb.push_str(&format!(
            "{{\"id\":{i},\"name\":\"{first} {last}\",\"email\":\"{email}\",\"department\":\"{dept}\",\"score\":{score},\"registered_at\":\"{y}-{m:02}-{d:02}\",\"tags\":[\"{}\",\"{}\"],\"is_active\":{active}}}",
            tags[0], tags[1]
        ));
        if i < count - 1 {
            sb.push(',');
        }
    }
    sb.push(']');
    sb
}

#[derive(Deserialize)]
struct RawDto {
    id: i32,
    name: String,
    email: String,
    department: String,
    score: i32,
    registered_at: String,
    tags: Vec<String>,
    is_active: bool,
}

pub struct Item {
    pub index: usize,
    pub score: i32,
    pub title: String,
    pub email: String,
    pub department: String,
    pub score_text: String,
    pub formatted_date: String,
    pub tag1: String,
    pub tag2: String,
    pub status_label: &'static str,
    pub initials: String,
    pub score_color: Color,
    pub status_color: Color,
    pub avatar_color: Color,
}

impl Item {
    fn new(dto: RawDto, index: usize) -> Self {
        let parts: Vec<&str> = dto.name.split(' ').collect();
        let initials = if parts.len() >= 2 {
            format!("{}{}", &parts[0][..1], &parts[1][..1])
        } else {
            dto.name.get(..1).unwrap_or("?").to_owned()
        };
        let mut tags = dto.tags.into_iter();
        Self {
            index,
            score: dto.score,
            score_text: dto.score.to_string(),
            score_color: if dto.score >= 75 { SCORE_HIGH } else if dto.score >= 40 { SCORE_MID } else { SCORE_LOW },
            status_color: if dto.is_active { ACTIVE } else { INACTIVE },
            status_label: if dto.is_active { "Active" } else { "Inactive" },
            initials: initials.to_uppercase(),
            avatar_color: AVATARS[dto.id as usize % AVATARS.len()],
            title: dto.name,
            email: dto.email,
            department: dto.department,
            formatted_date: dto.registered_at,
            tag1: tags.next().unwrap_or_default(),
            tag2: tags.next().unwrap_or_default(),
        }
    }

    pub fn bio(&self) -> &'static str {
        BIOS[self.index % BIOS.len()]
    }
}

pub struct Phases {
    pub json: u128,
    pub linq: u128,
    pub dates: u128,
    pub total: u128,
    pub items: Vec<Item>,
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Phases 1-3 of the benchmark (off the UI thread, as the bench runs them in Task.Run).
pub fn run_phases(json: &str) -> Phases {
    let total = Instant::now();
    let sw = Instant::now();
    let dtos: Vec<RawDto> = serde_json::from_str(json).expect("bench json");
    let json_ms = sw.elapsed().as_millis();

    // map + sort by score desc; sort_by is stable, as LINQ OrderByDescending
    let sw = Instant::now();
    let mut list: Vec<Item> = dtos.into_iter().enumerate().map(|(i, dto)| Item::new(dto, i + 1)).collect();
    list.sort_by(|a, b| b.score.cmp(&a.score));
    let linq_ms = sw.elapsed().as_millis();

    let sw = Instant::now();
    for item in &mut list {
        let p: Vec<&str> = item.formatted_date.split('-').collect();
        if let [y, m, d] = p[..] {
            if let (Ok(y), Ok(m @ 1..=12), Ok(d)) = (y.parse::<i32>(), m.parse::<usize>(), d.parse::<u32>()) {
                item.formatted_date = format!("{} {d:02}, {y}", MONTHS[m - 1]);
            }
        }
    }
    let dates_ms = sw.elapsed().as_millis();

    Phases { json: json_ms, linq: linq_ms, dates: dates_ms, total: total.elapsed().as_millis(), items: list }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values printed by the .NET generator of DrawnUi.ListBench.
    #[test]
    fn same_data_as_the_dotnet_bench() {
        let json = build_json(ITEM_COUNT);
        assert_eq!(json.len(), 1_804_767);
        assert!(json.starts_with(r#"[{"id":0,"name":"Jack Harrison","email":"jack.harrison0@initech.dev","department":"Engineering","score":38,"registered_at":"2023-01-28","tags":["lead","mobile"],"is_active":false},"#));
        assert!(json.ends_with(r#"{"id":9999,"name":"Lucas Coleman","email":"lucas.coleman8@northwind.co","department":"Marketing","score":54,"registered_at":"2022-10-09","tags":["contract","data"],"is_active":true}]"#));
        let r = run_phases(&json);
        assert_eq!(r.items.len(), ITEM_COUNT);
        assert!(r.items[0].score >= r.items[ITEM_COUNT - 1].score);
    }
}
