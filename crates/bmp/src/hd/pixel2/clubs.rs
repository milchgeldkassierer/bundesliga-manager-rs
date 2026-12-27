//! Optional data-only venue pack. No file extraction or executable extensions.
use super::*;
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    sync::OnceLock,
};
#[derive(Default, Copy, Clone, PartialEq, Eq)]
pub enum Control {
    #[default]
    Unknown,
    Manager,
    Ai,
}
#[derive(Default, Copy, Clone, PartialEq, Eq)]
pub enum AiCondition {
    #[default]
    Good,
    DrawPerFixture,
    ByTier,
}
#[derive(Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    clubs: Vec<serde_json::Value>,
    finals: Vec<serde_json::Value>,
}
#[derive(Deserialize)]
struct Club {
    club_id: u8,
    reference_capacity: u32,
    unlock_capacity: Option<u32>,
}
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Shape {
    Stand,
    Wall,
    Diamond,
    Brick,
    Track,
    Forest,
    Silver,
    Wembley,
    Sevilla,
    Prague,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Rect,
    Line,
}
#[derive(Deserialize)]
struct Layer {
    kind: Kind,
    x: u16,
    y: u16,
    x2: u16,
    y2: u16,
    #[serde(deserialize_with = "rgb")]
    color: Col,
}
fn rgb<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Col, D::Error> {
    let s = String::deserialize(d)?;
    if s.len() != 6 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(serde::de::Error::custom("RRGGBB"));
    }
    Ok(std::array::from_fn(|i| {
        u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()
    }))
}
#[derive(Deserialize)]
pub struct Profile {
    pub name: String,
    architecture: Shape,
    pub(super) stand: Option<stands::Stand>,
    #[serde(deserialize_with = "rgb")]
    pub seat: Col,
    #[serde(deserialize_with = "rgb")]
    accent: Col,
    #[serde(deserialize_with = "rgb")]
    steel: Col,
    pub turf: u8,
    #[serde(default)]
    layers: Vec<Layer>,
}
struct Entry {
    club: Option<Club>,
    profile: Profile,
}
type Pack = HashMap<u8, Entry>;
fn load(path: &std::path::Path) -> Option<Pack> {
    let raw = if crate::package::active() {
        crate::package::asset("Stadien.zip")?.to_vec()
    } else {
        if path.metadata().ok()?.len() > 16 * 1024 * 1024 {
            return None;
        }
        std::fs::read(path).ok()?
    };
    decode(&raw)
}

pub(crate) fn validate(raw: &[u8]) -> bool {
    decode(raw).is_some()
}
fn decode(raw: &[u8]) -> Option<Pack> {
    if raw.len() > 16 * 1024 * 1024 {
        return None;
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(raw)).ok()?;
    let mut names = HashSet::new();
    for n in 0..zip.len() {
        if !names.insert(zip.by_index_raw(n).ok()?.name().to_owned()) {
            return None;
        }
    }
    let mut read = |name: &str| -> Option<Vec<u8>> {
        let file = zip.by_name(name).ok()?;
        let mut data = Vec::new();
        file.take(65537).read_to_end(&mut data).ok()?;
        (data.len() <= 65536).then_some(data)
    };
    let m: Manifest = serde_json::from_slice(&read("info.json")?).ok()?;
    if m.clubs.len() > 200
        || m.finals.len() > 4
        || m.format != "bmp-stadiums"
        || !matches!(m.version, 1 | 2)
    {
        return None;
    }
    let mut pack = Pack::new();
    let mut seen = HashSet::new();
    for (finals, rows) in [(false, m.clubs), (true, m.finals)] {
        for row in rows {
            let key = if finals {
                match row["competition"].as_str() {
                    Some("champions") => 201,
                    Some("europa") => 202,
                    Some("conference") => 203,
                    Some("dfb") => 204,
                    _ => continue,
                }
            } else {
                match row["club_id"].as_u64() {
                    Some(id @ 0..=199) => id as u8,
                    _ => continue,
                }
            };
            if !seen.insert(key) {
                pack.remove(&key);
                continue;
            }
            let Some(id) = row["venue_id"].as_str() else {
                continue;
            };
            if id.is_empty()
                || id.len() > 48
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            {
                continue;
            }
            let club = if finals {
                None
            } else {
                let Ok(c) = serde_json::from_value::<Club>(row.clone()) else {
                    continue;
                };
                if c.club_id != key || c.reference_capacity == 0 || c.unlock_capacity == Some(0) {
                    continue;
                }
                Some(c)
            };
            let Some(p) = read(&format!("venues/{id}.json"))
                .and_then(|b| serde_json::from_slice::<Profile>(&b).ok())
            else {
                continue;
            };
            if matches!(p.architecture, Shape::Stand) != p.stand.is_some()
                || p.stand
                    .as_ref()
                    .is_some_and(|s| m.version < 2 || !s.valid())
                || p.turf > 3
                || p.name.trim().is_empty()
                || p.name.chars().count() > 40
                || p.name.chars().any(char::is_control)
                || p.layers.len() > 128
                || p.layers
                    .iter()
                    .any(|l| l.x.max(l.x2) > 1279 || l.y.max(l.y2) > 141)
            {
                continue;
            }
            pack.insert(key, Entry { profile: p, club });
        }
    }
    Some(pack)
}
fn pack() -> &'static Pack {
    static DB: OnceLock<Pack> = OnceLock::new();
    DB.get_or_init(|| {
        let root = if cfg!(test) {
            Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../HD"))
        } else {
            std::env::current_exe()
                .ok()
                .and_then(|exe| crate::assets::folder(&exe))
        };
        root.and_then(|dir| load(&dir.join("Stadien.zip")))
            .unwrap_or_default()
    })
}
impl MatchContext {
    pub fn neutral(self) -> bool {
        self.final_match
            && !self.relegation
            && matches!(self.competition,Some(c) if c!=Competition::Liga)
    }
    pub fn grade(self) -> u8 {
        if !self.neutral() && self.home_control == Control::Ai {
            return match self.ai_condition_mode {
                AiCondition::Good | AiCondition::ByTier => 6,
                AiCondition::DrawPerFixture => 1 + (hash(self.seed ^ 0x70697463 ^ 0x68) % 6) as u8,
            };
        }
        self.condition.unwrap_or(6).clamp(1, 6)
    }
    pub(super) fn ground(self) -> (Option<u8>, Option<u32>) {
        let actual = self.capacity.filter(|&n| n > 0);
        if self.neutral() || self.home_control == Control::Unknown {
            return (None, actual);
        }
        let club = self.home_id.and_then(|id| pack().get(&id)?.club.as_ref());
        let reference = self
            .reference_capacity
            .filter(|&n| n > 0)
            .or(club.map(|c| c.reference_capacity));
        if self.home_control == Control::Ai {
            return (club.map(|c| c.club_id), reference.or(actual));
        }
        // Game rule: completed seats and terraces only, independent of reference size.
        let eligible =
            club.filter(|c| actual.is_some_and(|n| n >= c.unlock_capacity.unwrap_or(54_000)));
        (eligible.map(|c| c.club_id), actual)
    }
}
impl Venue {
    #[cfg(not(bmp_editor))]
    pub fn profile(self) -> Option<&'static Profile> {
        let key = if self.arena().is_some() {
            200 + self.competition as u8
        } else {
            self.club?
        };
        Some(&pack().get(&key)?.profile)
    }
}
#[cfg(bmp_editor)]
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/scenes/profiles.rs"));

impl Profile {
    pub(super) fn paint(&self, d: &mut Canvas, v: Venue) {
        let (s, a, b) = (self.seat, self.accent, self.steel);
        let ink = [15, 23, 36];

        let night = v.night();
        use Shape::*;
        match self.architecture {
            Stand => self.stand.as_ref().unwrap().paint(d, v, s, a, b),
            Track => finals::berlin(d, night),
            Wembley => finals::wembley(d, night),
            Sevilla => finals::sevilla(d, night),
            Prague => finals::prague(d, night),
            Wall => {
                d.rect(0, 0, 1280, 30, ink);
                for x in (0..1280).step_by(32) {
                    d.line((x, 4), (x + 16, 23), [122, 133, 141]);
                    d.line((x + 16, 23), (x + 32, 4), [122, 133, 141]);
                    d.rect(x, 25, 30, 3, b);
                    d.rect(x, 53, 30, 5, a);
                }
                for x in (52..1280).step_by(196) {
                    for k in [-1, 1] {
                        let t = x + 15 * k;
                        d.line((x, 1), (x + 85 * k, 29), b);
                        d.rect(t - 3, 0, 7, 122, ink);
                        d.rect(t - 2, 0, 4, 121, b);
                        for y in (61..120).step_by(12) {
                            d.rect(t - 2, y, 4, 4, a);
                        }
                    }
                    d.rect(x - 18, 62, 36, 4, b);
                }
                for x in (0..1280).step_by(20) {
                    for y in 0..12 {
                        d.rect(x - y, 127 + y, 10, 1, s);
                        d.rect(x - y + 10, 127 + y, 10, 1, a)
                    }
                }
            }
            Diamond => {
                for x in (0..1280).step_by(32) {
                    for (y, shift) in [(0, 0), (16, 16), (50, 0), (125, 16)] {
                        for j in 0i32..16 {
                            let w = 16 - (j - 8).abs() * 2;
                            d.rect(x + shift - 16, y + j, 32, 1, mix(s, b, 40));
                            if w > 0 {
                                d.rect(x + shift - 16, y + j, w, 1, mix(s, ink, 25));
                                d.rect(x + shift + 16 - w, y + j, w, 1, mix(b, a, 38 - j * 2))
                            }
                        }
                    }
                }
                for y in [29, 49, 66, 125, 140] {
                    d.rect(0, y, 1280, 2, a)
                }
            }
            Brick | Forest => {
                let forest = matches!(self.architecture, Forest);
                v.skyline(d, 46);
                if forest {
                    for x in (0..1280).step_by(9) {
                        let h = 12 + (hash(x as u32) % 25) as i32;
                        for j in 0..h {
                            let w = j / 3 + j % 5;
                            d.rect(
                                x - w,
                                44 - h + j,
                                w * 2 + 1,
                                1,
                                mix([20, 57, 38], [77, 126, 56], (x + j) % 41),
                            )
                        }
                    }
                } else {
                    for x in (0..1280).step_by(98) {
                        d.rect(x, 14, 87, 32, s);
                        d.rect(x + 8, 4, 9, 13, b);
                        for j in 0..7 {
                            d.rect(x + 4 + j * 12, 20, 8, 16, [89, 122, 136]);
                        }
                    }
                }
                d.rect(0, 43, 1280, 23, ink);
                for x in (0..1280).step_by(32) {
                    d.line((x, 47), (x + 16, 61), a);
                    d.line((x + 16, 61), (x + 32, 47), a);
                    d.rect(x, 63, 31, 3, b)
                }
                for x in (52..1280).step_by(196) {
                    d.rect(x - 5, 49, 10, 78, ink);
                    d.rect(x - 3, 50, 6, 76, b);
                    for k in [-1, 1] {
                        d.line((x, 87), (x + 29 * k, 62), b);
                        d.line((x, 88), (x + 29 * k, 63), b)
                    }
                }
                if forest {
                    for x in (0..1280).step_by(6) {
                        d.rect(x, 116, 1, 25, [135, 146, 153]);
                        d.rect(x, 132, 5, 8, s)
                    }
                    d.rect(0, 117, 1280, 2, a)
                } else {
                    d.rect(0, 126, 1280, 16, ink);
                    for j in 0..4 {
                        for x in (0..1292).step_by(12) {
                            d.rect(
                                x - (j % 2) * 6,
                                126 + j * 4,
                                11,
                                3,
                                mix(s, a, (hash((x + j) as u32) % 29) as i32),
                            )
                        }
                    }
                }
            }
            Silver => {
                for (y, h) in [(0, 29), (47, 20), (124, 18)] {
                    d.rect(0, y, 1280, h, ink);
                    for x in (0..1280).step_by(16) {
                        let lift = ((x - 640i32).abs() / 133).min(3);
                        d.rect(x, y + 3, 15, h - 6, mix(s, ink, 45 + x % 34));
                        d.line((x, y + 9), (x + 9, y + 3), [108, 155, 192]);
                        for j in [0, 4, h - 4] {
                            d.rect(x, y + j - lift, 16, 3, b);
                            d.rect(x, y + j - lift, 16, 1, a)
                        }
                    }
                }
            }
        }
        for l in &self.layers {
            let (x, y, u, w) = (l.x as i32, l.y as i32, l.x2 as i32, l.y2 as i32);
            match l.kind {
                Kind::Rect => d.rect(
                    x.min(u),
                    y.min(w),
                    (x - u).abs() + 1,
                    (y - w).abs() + 1,
                    l.color,
                ),
                Kind::Line => d.line((x, y), (u, w), l.color),
            }
        }
    }
}

#[cfg(test)]
#[path = "clubs_tests.rs"]
mod tests;
