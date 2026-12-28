//! Read-only save browser. Never enter the load path (ID history, fixups, RNG).
use super::*;
use std::io::Read;

const X: i16 = 254;
const Y: i16 = 33;
const W: i16 = 61;
const H: i16 = 153;

struct Entry {
    manager: Vec<u8>,
    club: Vec<u8>,
    crest: u8,
    rank: Option<usize>,
    tier: usize,
}

struct Summary {
    season: String,
    entries: Vec<Entry>,
    current: usize,
}

impl Summary {
    fn parse(bytes: &[u8]) -> Option<Self> {
        let save = SaveGame::parse(bytes).ok()?;
        let state = GameState::from_savegame(&save).ok()?;
        if saved_layout(&state.league_teams).is_some_and(|l| l != layout()) {
            return None;
        }
        let mut entries = Vec::new();
        for m in state.active_managers() {
            let team = usize::from(m.team);
            let club = state.clubs.get(team)?;
            let tier = usize::from(m.league);
            let n = usize::from(*layout().team_count.get(tier)?);
            let rank = state
                .league_teams
                .get(tier)?
                .get(..n)?
                .iter()
                .position(|&id| id == m.team)
                .map(|p| p + 1);
            entries.push(Entry {
                manager: m.name().to_vec(),
                club: club.name().to_vec(),
                crest: club.crest & 0x7f,
                rank,
                tier: tier + 1,
            });
        }
        if entries.is_empty() {
            return None;
        }
        let current = state
            .current_index()
            .filter(|&i| i < entries.len())
            .unwrap_or(0);
        let year = u32::from(state.start_year);
        Some(Self {
            season: format!("{year}/{:02}", (year + 1) % 100),
            entries,
            current,
        })
    }

    fn read(path: &Path) -> Option<Self> {
        let mut bytes = Vec::new();
        let file = std::fs::File::open(path).ok()?;
        if !file.metadata().ok()?.is_file() {
            return None;
        }
        file.take(1024 * 1024).read_to_end(&mut bytes).ok()?;
        Self::parse(&bytes)
    }
}

#[derive(Default)]
pub(super) struct Preview {
    name: Vec<u8>,
    summary: Option<Summary>,
}

impl Preview {
    pub(super) fn select(&mut self, h: &mut Host, dir: &Path, file: Option<&[u8]>) {
        let name = file.filter(|s| is_save_name(s)).unwrap_or_default();
        if self.name == name {
            return;
        }
        self.name = name.to_vec();
        self.summary = if name.is_empty() {
            None
        } else {
            Summary::read(&file_in(dir, name))
        };
        self.draw(h);
    }

    pub(super) fn cycle(&mut self, h: &mut Host, x: i16, y: i16) {
        if (X..=X + W).contains(&x)
            && (Y..=Y + H).contains(&y)
            && let Some(s) = &mut self.summary
            && s.entries.len() > 1
        {
            s.current = (s.current + 1) % s.entries.len();
            self.draw(h);
        }
    }

    pub(super) fn draw(&self, h: &mut Host) {
        let rp = h.rp;
        h.set_font(2);
        Gfx::rastport_set_draw_mode(&mut h.rp, 0);
        let screen = h.screen();
        ui_fill_rect(&mut h.g, &mut h.rp, X, Y, X + W, Y + H, 8);
        crate::gfx::ui_draw_frame(&mut h.g, &mut h.rp, X, Y, X + W, Y + H, 2);
        h.g.hd_panel(screen, X, Y, W + 1, H + 1, 8);
        let (title, season, manager, league, rank, missing) = match bmp_i18n::language() {
            "en" => (
                "PREVIEW",
                "SEASON",
                "MANAGER",
                "LEAGUE",
                "RANK",
                "NO PREVIEW",
            ),
            "it" => (
                "ANTEPRIMA",
                "STAGIONE",
                "ALLENATORE",
                "SERIE",
                "POS.",
                "NON DISP.",
            ),
            _ => (
                "VORSCHAU",
                "SAISON",
                "MANAGER",
                "LIGA",
                "PLATZ",
                "NICHT LESBAR",
            ),
        };
        let line = |h: &mut Host, y: i16, t: &[u8], c: u8| {
            let t = fitting(&h.g, &h.rp, t, W - 5);
            ui_draw_text_centered_shadow(&mut h.g, &mut h.rp, t, X + 2, X + W - 2, Y + y, c, 0);
        };
        line(
            h,
            11,
            self.name
                .strip_suffix(b".MAN")
                .filter(|s| !s.is_empty())
                .unwrap_or(title.as_bytes()),
            23,
        );
        for y in [16, 81, 107] {
            ui_draw_line(
                &mut h.g,
                &mut h.rp,
                X + 4,
                (Y + y) as u8,
                X + W - 4,
                (Y + y) as u8,
                4,
            );
        }
        if let Some(s) = &self.summary {
            let e = &s.entries[s.current];
            if let Ok(logo) = h.load_picture(80 + u16::from(e.crest)) {
                // Two slate tones bridge the white crest backing and the navy panel.
                let (x, y) = (X + 12, Y + 21);
                for (inset, colour) in [(2, 4), (1, 1)] {
                    crate::gfx::ui_draw_frame(
                        &mut h.g,
                        &mut h.rp,
                        x - inset,
                        y - inset,
                        x + 37 + inset,
                        y + 37 + inset,
                        colour,
                    );
                }
                h.g.blit_bitmap(logo, 0, 0, screen, x, y, 38, 38);
                h.g.free(logo);
            }
            let name = text_to_upper_de(&e.club);
            let a = fitting(&h.g, &h.rp, &name, W - 5);
            if a.len() == name.len() {
                line(h, 72, a, 0x1d);
            } else {
                let split = a
                    .iter()
                    .rposition(|&c| c == b' ')
                    .filter(|&i| i > 0)
                    .unwrap_or(a.len());
                line(h, 68, &name[..split], 0x1d);
                line(h, 77, name[split..].trim_ascii_start(), 0x1d);
            }
            let label = if s.entries.len() > 1 {
                format!(
                    "{} {}/{}",
                    if manager == "ALLENATORE" {
                        "ALL."
                    } else {
                        manager
                    },
                    s.current + 1,
                    s.entries.len()
                )
            } else {
                manager.to_string()
            };
            line(h, 91, label.as_bytes(), 1);
            line(h, 101, &text_to_upper_de(&e.manager), 23);
            line(h, 117, season.as_bytes(), 1);
            line(h, 127, s.season.as_bytes(), 0x1d);
            let pos = e.rank.map_or_else(|| "-".into(), |r| r.to_string());
            line(h, 138, format!("{league} {}", e.tier).as_bytes(), 1);
            line(h, 148, format!("{rank} {pos}").as_bytes(), 23);
        } else {
            line(
                h,
                64,
                if self.name.is_empty() {
                    b"*.MAN"
                } else {
                    missing.as_bytes()
                },
                1,
            );
        }
        h.rp = rp;
    }
}

#[test]
fn preview_reads_saved_standings_and_active_manager() {
    assert!(Summary::parse(b"not a save").is_none());
    let mut state = GameState::zeroed();
    state.start_year = 2099;
    state.manager_count = 2;
    state.messages = vec![Vec::new(); 2];
    state.current_manager = 1;
    for (i, m) in state.managers[..2].iter_mut().enumerate() {
        m.value_10a = 1;
        m.team = i as u8;
    }
    for tier in 0..3 {
        for (i, id) in layout().team_ids(tier).enumerate() {
            state.league_teams[tier][i] = id;
        }
    }
    state.clubs[1].crest = 0x85;
    state.league_teams[0].swap(1, 15);
    let bytes = state.to_savegame().to_bytes().unwrap();
    let preview = Summary::parse(&bytes).unwrap();
    assert_eq!(preview.season, "2099/00");
    assert_eq!(preview.current, 1);
    assert_eq!(preview.entries.len(), 2);
    assert_eq!(preview.entries[1].rank, Some(16));
    assert_eq!(preview.entries[1].crest, 5);
    assert!(Summary::parse(&bytes[..100]).is_none());
}
