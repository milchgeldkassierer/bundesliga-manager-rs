//! Read-only end-of-season issue. The archive identifies clubs by name across slot swaps.
use super::{
    Cell,
    facilities::{label, trophy},
    office_art::paint,
    press, sk, usvg,
};
use bmp_formats::font::decode_cp437 as decode;
use bmp_game::{
    archive::{Archive, TableRow},
    league_layout::layout,
    ledger,
    runtime::Runtime,
    state::GameState,
};

const GOLD: u32 = 0xffd06a;
const WHITE: u32 = 0xdde5ff;
const MUTED: u32 = 0xb7c6ea;
const RULE: u32 = 0x9cadcf;
const INK: u32 = 0x142439;
const PAPER: u32 = 0xf3eddd;
const RED: u32 = 0x952f24;
const MINT: u32 = 0x90d9ae;
const CORAL: u32 = 0xff9a86;
fn tr(de: &'static str, en: &'static str, it: &'static str) -> &'static str {
    match bmp_i18n::language() {
        "en" => en,
        "it" => it,
        _ => de,
    }
}
#[derive(Default)]
struct League {
    name: String,
    champion: String,
    points: u8,
    scorer: Option<(String, String, u8, u8)>,
    up: Vec<String>,
    down: Vec<String>,
}
struct Manager {
    name: String,
    club: String,
    tier: usize,
    rank: usize,
    row: TableRow,
    crowd: Option<u32>,
    titles: Vec<usize>,
    opening: i32,
    closing: i32,
    partial: bool,
    balances: Vec<i32>,
    previous: Option<usize>,
}
pub(crate) struct Review {
    year: u16,
    leagues: [League; 3],
    old: Vec<(String, usize)>,
    cups: [Option<String>; 4],
    managers: Vec<Manager>,
}
fn names() -> [String; 5] {
    [
        decode(crate::game::tables::league_names()[0]),
        decode(crate::package::profile::cup(b"DFB-Pokal")),
        "Champions League".into(),
        "Conference League".into(),
        "Europa League".into(),
    ]
}
impl Review {
    pub fn read(state: &GameState, archive: &Archive, rt: &Runtime) -> Option<Self> {
        let season = archive
            .seasons()
            .iter()
            .rev()
            .find(|s| s.year == state.start_year)?;
        let club = |id| decode(archive.club_name(id));
        let mut old = Vec::new();
        let labels = crate::game::tables::league_names();
        let leagues = std::array::from_fn(|i| {
            let mut l = League {
                name: decode(labels[i]),
                ..Default::default()
            };
            for r in &season.tables[i] {
                old.push((club(r.club), i));
            }
            if let Some(first) = season.tables[i].first() {
                l.champion = club(first.club);
                l.points = first.points;
            }
            l.scorer = season.scorers[i]
                .first()
                .filter(|s| s.goals > 0)
                .and_then(|s| {
                    let p = archive.career(s.career)?;
                    Some((decode(&p.name), club(s.club), s.goals, s.games))
                });
            l
        });
        let cups = std::array::from_fn(|i| season.cup_winner(i).map(club));
        let mut managers = Vec::new();
        let ledger = rt.ledger.borrow();
        for (i, m) in state.active_managers().iter().enumerate() {
            let id = season.managers[i];
            let Some((tier, rank, row)) = season.tables.iter().enumerate().find_map(|(tier, t)| {
                t.iter()
                    .enumerate()
                    .find(|(_, r)| r.club == id)
                    .map(|(k, r)| (tier, k + 1, *r))
            }) else {
                continue;
            };
            let mut titles = Vec::new();
            if season.champion() == Some(id) {
                titles.push(0);
            }
            for j in 0..4 {
                if season.cup_winner(j) == Some(id) {
                    titles.push(j + 1);
                }
            }
            let crowd = season.crowds[tier]
                .iter()
                .find(|c| c.club == id && c.matches > 0)
                .map(|c| c.average());
            let previous = archive
                .seasons()
                .iter()
                .find(|s| s.year.checked_add(1) == Some(season.year))
                .and_then(|s| s.tables[tier].iter().position(|r| r.club == id))
                .map(|k| k + 1);
            let book = ledger.of(i);
            let mut balances = vec![book.opening];
            let last = book
                .entries
                .last()
                .map(|e| ledger::period(e.day))
                .unwrap_or(0);
            for p in ledger::period(book.started)..=last {
                balances.push(book.closing(p));
            }
            balances.push(m.balance);
            managers.push(Manager {
                name: decode(m.name()),
                club: club(id),
                tier,
                rank,
                row,
                crowd,
                titles,
                opening: book.opening,
                closing: m.balance,
                partial: book.started != 0,
                balances,
                previous,
            });
        }
        Some(Self {
            year: season.year,
            leagues,
            old,
            cups,
            managers,
        })
    }
    pub fn promotions(&mut self, state: &GameState) {
        let l = layout();
        for (slot, c) in state.clubs.iter().take(64).enumerate() {
            let name = decode(c.name());
            if name.is_empty() {
                continue;
            }
            let before = self
                .old
                .iter()
                .find(|(n, _)| n == &name)
                .map_or(3, |(_, k)| *k);
            let after = (0..3)
                .find(|&k| l.team_ids(k).contains(&(slot as u8)))
                .unwrap_or(3);
            if before > after {
                self.leagues[after].up.push(name);
            } else if before < after {
                self.leagues[before].down.push(name);
            }
        }
    }
    pub fn pages(&self) -> usize {
        3 + self.managers.len() * 2
    }
    pub fn draw(&self, page: usize, wide: bool, classic: Option<&crate::gfx::Gfx>) -> sk::Pixmap {
        let wide = wide && classic.is_none();
        let w = if wide { 1280 } else { 960 };
        let mut p = Page {
            classic,
            lines: Vec::new(),
            img: sk::Pixmap::new(w, 720).unwrap(),
            w: w as i32,
        };
        let mid = p.w / 2;
        let year = format!("{}/{:02}", self.year, (u32::from(self.year) + 1) % 100);
        p.backdrop(page == 0);
        if page == 0 {
            self.paper(&mut p, &year);
            return p.finish();
        }
        let heading = match page {
            1 => tr(
                "AUF- UND ABSTIEG",
                "PROMOTION AND RELEGATION",
                "PROMOZIONI E RETROCESSIONI",
            ),
            2 => tr("GOLDENER SCHUH", "GOLDEN BOOT", "SCARPA D'ORO"),
            n if n % 2 == 1 => tr("MEINE SAISON", "MY SEASON", "LA MIA STAGIONE"),
            _ => tr(
                "TITEL UND FINANZEN",
                "TROPHIES AND FINANCES",
                "TITOLI E FINANZE",
            ),
        };
        p.txt(mid, 47, 26, p.w - 112, WHITE, heading);
        p.txt(
            mid,
            84,
            16,
            700,
            MUTED,
            &format!("{}  {}", tr("SAISON", "SEASON", "STAGIONE"), year),
        );
        p.rect(25, 106, p.w - 50, 3, RULE);
        if page == 1 {
            let col = (p.w - 96) / 2;
            for (i, l) in self.leagues.iter().enumerate() {
                let y = 131 + 186 * i as i32;
                if i > 0 {
                    p.rect(42, y - 10, p.w - 84, 2, RULE);
                }
                p.txt(mid, y + 22, 19, 600, WHITE, &l.name);
                p.rect(mid, y + 44, 1, 104, 0x4a6588);
                for (x, names, title, color) in [
                    (
                        mid - 12 - col / 2,
                        &l.up,
                        tr("AUFSTEIGER", "PROMOTED", "PROMOSSE"),
                        MINT,
                    ),
                    (
                        mid + 12 + col / 2,
                        &l.down,
                        tr("ABSTEIGER", "RELEGATED", "RETROCESSE"),
                        CORAL,
                    ),
                ] {
                    p.txt(x, y + 53, 15, col - 4, color, title);
                    let count = names.len().max(1) as i32;
                    let cols = (count + 3) / 4;
                    let rows = (count + cols - 1) / cols;
                    if names.is_empty() {
                        p.txt(x, y + 105, 17, col, WHITE, "-");
                    }
                    for (j, name) in names.iter().enumerate() {
                        let j = j as i32;
                        p.txt(
                            x + (2 * (j % cols) + 1 - cols) * col / (2 * cols),
                            y + 68 + (2 * (j / cols) + 1) * 88 / (2 * rows),
                            if cols == 1 { 16 } else { 13 },
                            col / cols - 12,
                            WHITE,
                            name,
                        );
                    }
                }
            }
        } else if page == 2 {
            let x = p.w / 4;
            if classic.is_some() {
                p.pixel_boot(x, 393);
            } else {
                let tree =
                    usvg::Tree::from_str(include_str!("boot.svg"), &usvg::Options::default())
                        .unwrap();

                resvg::render(
                    &tree,
                    sk::Transform::from_translate((x - 190) as f32, 205.),
                    &mut p.img.as_mut(),
                );
            }
            for (i, l) in self.leagues.iter().enumerate() {
                let y = 133 + i as i32 * 185;
                let left = p.w * 43 / 100;
                let width = p.w - left - 38;
                let cx = left + width / 2;
                if i > 0 {
                    p.rect(left, y - 12, width, 2, RULE);
                }
                p.txt(cx, y + 24, 15, width - 30, MUTED, &l.name);
                if let Some((player, club, goals, games)) = &l.scorer {
                    p.txt(cx, y + 62, 24, width - 32, WHITE, player);
                    p.txt(cx, y + 96, 16, width - 30, MUTED, club);
                    p.txt(
                        cx,
                        y + 132,
                        17,
                        width - 30,
                        GOLD,
                        &format!(
                            "{} {}   /   {} {}",
                            goals,
                            tr("TORE", "GOALS", "GOL"),
                            games,
                            tr("SPIELE", "GAMES", "PARTITE")
                        ),
                    );
                } else {
                    p.txt(cx, y + 84, 17, width - 20, WHITE, "-");
                }
            }
        } else {
            let m = &self.managers[(page - 3) / 2];
            p.txt(
                mid,
                137,
                21,
                p.w - 78,
                GOLD,
                &format!("{}   /   {}", m.name, m.club),
            );
            if page % 2 == 1 {
                self.personal(&mut p, m);
            } else {
                self.finances(&mut p, m);
            }
        }
        p.finish()
    }

    fn paper(&self, p: &mut Page, year: &str) {
        let mid = p.w / 2;

        p.txt(
            mid,
            63,
            38,
            p.w - 126,
            INK,
            tr("SPORTNACHRICHTEN", "FOOTBALL NEWS", "NOTIZIE DI CALCIO"),
        );
        p.rect(46, 102, p.w - 92, 3, INK);
        p.txt(
            mid,
            124,
            15,
            700,
            RED,
            &format!(
                "{}   /   {}",
                tr(
                    "SONDERAUSGABE ZUM SAISONENDE",
                    "END OF SEASON SPECIAL",
                    "SPECIALE FINE STAGIONE"
                ),
                year
            ),
        );
        p.rect(46, 144, p.w - 92, 1, INK);
        let winner = &self.leagues[0];
        let second = self
            .old
            .iter()
            .filter(|(_, tier)| *tier == 0)
            .nth(1)
            .map(|(s, _)| s.as_str())
            .unwrap_or("-");
        let headline = match bmp_i18n::language() {
            "en" => format!("{} WIN THE TITLE", winner.champion),
            "it" => format!("{} VINCE IL CAMPIONATO", winner.champion),
            _ => format!("{} IST MEISTER", winner.champion),
        };
        p.txt(mid, 190, 34, p.w - 106, INK, &headline);
        let split = p.w * 52 / 100;
        let width = split - 66;
        let mut cache = None;
        let cell = Cell {
            width: width as u16,
            height: 250,
            ..Cell::asset(229, 0, 0)
        };
        if crate::assets::loaded() {
            let photo = press::photo(&mut cache, cell, 1);
            p.rect(46, 233, width + 6, 256, INK);
            paint(
                &mut p.img,
                photo,
                [0, 0, width as u32, 250],
                [49, 236, width as u32, 250],
            );
        } else {
            p.rect(46, 233, width + 6, 256, INK);
            p.txt(49 + width / 2, 330, 24, width - 16, GOLD, &winner.name);
            p.txt(49 + width / 2, 390, 32, width - 16, WHITE, &winner.champion);
        }
        let cx = (split + p.w - 46) / 2;
        let cw = p.w - 56 - split;
        p.txt(
            cx,
            245,
            18,
            cw,
            RED,
            tr("DIE POKALSIEGER", "CUP WINNERS", "VINCITORI DELLE COPPE"),
        );
        let labels = names();
        for (i, cup) in self.cups.iter().enumerate() {
            let y = 281 + i as i32 * 57;
            p.txt(cx, y, 13, cw, INK, &labels[i + 1]);
            p.txt(cx, y + 24, 18, cw, INK, cup.as_deref().unwrap_or("-"));
        }
        p.rect(46, 510, p.w - 92, 2, INK);
        let main = match bmp_i18n::language() {
            "en" => format!(
                "{} finish on {} points. {} take second place.",
                winner.champion, winner.points, second
            ),
            "it" => format!(
                "{} chiude con {} punti. Secondo posto per {}.",
                winner.champion, winner.points, second
            ),
            _ => format!(
                "{} holt {} Punkte. {} wird Zweiter.",
                winner.champion, winner.points, second
            ),
        };
        p.txt(mid, 541, 17, p.w - 108, INK, &main);
        for i in 1..3 {
            let l = &self.leagues[i];
            let line = match bmp_i18n::language() {
                "en" => format!(
                    "{} top the {} with {} points.",
                    l.champion, l.name, l.points
                ),
                "it" => format!(
                    "{} al primo posto in {} con {} punti.",
                    l.champion, l.name, l.points
                ),
                _ => format!(
                    "{} gewinnt die {} mit {} Punkten.",
                    l.champion, l.name, l.points
                ),
            };
            p.txt(mid, 541 + i as i32 * 33, 16, p.w - 108, INK, &line);
        }
    }
    fn personal(&self, p: &mut Page, m: &Manager) {
        let mid = p.w / 2;
        let l = &self.leagues[m.tier];
        let r = m.row;
        p.rect(42, 167, p.w - 84, 2, RULE);
        p.txt(mid, 207, 18, 700, MUTED, &l.name);
        p.txt(
            mid,
            260,
            32,
            p.w - 130,
            WHITE,
            &format!(
                "{} {}   /   {} {}",
                tr("PLATZ", "RANK", "POSIZIONE"),
                m.rank,
                r.points,
                tr("PUNKTE", "POINTS", "PUNTI")
            ),
        );
        let w = (p.w - 80) / 4;
        for (i, (title, n)) in [
            (tr("SPIELE", "PLAYED", "PARTITE"), r.played),
            (tr("SIEGE", "WINS", "VITTORIE"), r.won),
            (tr("REMIS", "DRAWS", "PAREGGI"), r.drawn),
            (tr("NIEDERLAGEN", "LOSSES", "SCONFITTE"), r.lost),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 40 + i as i32 * w;
            if i == 0 {
                p.rect(42, 316, p.w - 84, 2, RULE);
                p.rect(42, 418, p.w - 84, 2, RULE);
            }
            p.txt(x + w / 2, 348, 14, w - 13, MUTED, title);
            p.txt(x + w / 2, 393, 26, w - 10, WHITE, &n.to_string());
        }
        let change = if self.leagues.iter().any(|tier| tier.up.contains(&m.club)) {
            tr("AUFSTIEG", "PROMOTED", "PROMOZIONE").to_owned()
        } else if l.down.contains(&m.club) {
            tr("ABSTIEG", "RELEGATED", "RETROCESSIONE").to_owned()
        } else if let Some(rank) = m.previous {
            format!(
                "{} {}",
                tr(
                    "VORJAHR   PLATZ",
                    "LAST SEASON   RANK",
                    "STAGIONE SCORSA   POSIZIONE"
                ),
                rank
            )
        } else {
            l.name.clone()
        };
        for (i, (key, val)) in [
            (
                tr("TORE", "GOALS", "GOL"),
                format!(
                    "{} : {}   ({:+})",
                    r.goals_for,
                    r.goals_against,
                    i32::from(r.goals_for) - i32::from(r.goals_against)
                ),
            ),
            (
                tr(
                    "ZUSCHAUER PRO HEIMSPIEL",
                    "AVG. HOME ATTENDANCE",
                    "MEDIA SPETTATORI IN CASA",
                ),
                m.crowd.map(|n| number(n.into())).unwrap_or("-".into()),
            ),
            (tr("SAISONBILANZ", "SEASON REVIEW", "BILANCIO"), change),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 468 + i as i32 * 65;
            p.txt(mid / 2, y, 16, mid - 96, MUTED, key);
            p.txt(mid + mid / 2, y, 18, mid - 96, WHITE, &val);
            p.rect(42, y + 29, p.w - 84, 1, 0x354c68);
        }
    }
    fn finances(&self, p: &mut Page, m: &Manager) {
        let mid = p.w / 2;
        let labels = names();
        if m.titles.is_empty() {
            p.txt(
                mid,
                229,
                19,
                760,
                MUTED,
                tr(
                    "KEIN TITEL IN DIESER SAISON",
                    "NO TROPHIES THIS SEASON",
                    "NESSUN TITOLO IN QUESTA STAGIONE",
                ),
            );
        }
        for (i, &id) in m.titles.iter().enumerate() {
            let col = (p.w - 84) / m.titles.len() as i32;
            let x = 42 + col * i as i32 + col / 2;
            if crate::assets::loaded() || crate::package::individual_trophies() {
                let art = trophy(id);
                let w = 98 * art.width() / art.height();
                paint(
                    &mut p.img,
                    &art,
                    [0, 0, art.width(), art.height()],
                    [(x - w as i32 / 2) as u32, 168, w, 98],
                );
            } else {
                p.txt(x, 214, 32, col - 10, WHITE, &format!("* {} *", self.year));
            }
            p.txt(x, 290, 15, col - 10, GOLD, &labels[id]);
        }
        p.rect(42, 317, p.w - 84, 2, RULE);
        p.txt(
            mid,
            345,
            17,
            760,
            MUTED,
            tr(
                "KONTOSTAND IN EURO",
                "ACCOUNT BALANCE IN EUR",
                "SALDO IN EURO",
            ),
        );
        let lo = i64::from(*m.balances.iter().min().unwrap());
        let hi = i64::from(*m.balances.iter().max().unwrap());
        let y = |v: i64| {
            if hi == lo {
                438
            } else {
                500 - ((v - lo) * 126 / (hi - lo)) as i32
            }
        };
        for k in 0..=3 {
            p.rect(76, 374 + 42 * k, p.w - 152, 1, 0x354f70);
        }
        if lo < 0 && hi > 0 {
            p.rect(76, y(0), p.w - 152, 2, 0x9ca9bf);
        }
        let mut path = sk::PathBuilder::new();
        for (i, &v) in m.balances.iter().enumerate() {
            let x = 76 + (p.w - 152) * i as i32 / (m.balances.len() as i32 - 1);
            let yy = y(v.into());
            if i == 0 {
                path.move_to(x as f32, yy as f32);
            } else {
                path.line_to(x as f32, yy as f32);
            }
            p.rect(x - 4, yy - 4, 9, 9, GOLD);
        }
        let mut pen = sk::Paint::default();
        pen.set_color_rgba8(255, 208, 106, 255);
        p.img.stroke_path(
            &path.finish().unwrap(),
            &pen,
            &sk::Stroke {
                width: 3.,
                ..Default::default()
            },
            Default::default(),
            None,
        );
        p.txt(
            mid,
            521,
            12,
            p.w - 160,
            MUTED,
            &format!(
                "{} {}   /   {} {}",
                tr("TIEF", "LOW", "MINIMO"),
                number(lo),
                tr("HOCH", "HIGH", "MASSIMO"),
                number(hi)
            ),
        );
        let diff = i64::from(m.closing) - i64::from(m.opening);
        let first = if m.partial {
            tr("AB ERFASSUNG", "FIRST RECORD", "PRIMO DATO")
        } else {
            tr("SAISONSTART", "OPENING", "INIZIO")
        };
        let w = (p.w - 80) / 3;
        for (i, (key, n)) in [
            (first, m.opening.into()),
            (tr("SAISONENDE", "CLOSING", "FINE"), m.closing.into()),
            (tr("VERÄNDERUNG", "CHANGE", "VARIAZIONE"), diff),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 40 + i as i32 * w + w / 2;
            p.txt(x, 576, 14, w - 16, MUTED, key);
            let val = if i == 2 && n > 0 {
                format!("+{}", number(n))
            } else {
                number(n)
            };
            p.txt(
                x,
                623,
                21,
                w - 18,
                if i != 2 {
                    WHITE
                } else if n >= 0 {
                    MINT
                } else {
                    CORAL
                },
                &val,
            );
        }
    }
}

fn number(n: i64) -> String {
    let mut s = n.unsigned_abs().to_string();
    for i in (1..s.len())
        .rev()
        .filter(|i| (s.len() - i) % 3 == 0)
        .collect::<Vec<_>>()
    {
        s.insert(
            i,
            if bmp_i18n::language() == "en" {
                ','
            } else {
                '.'
            },
        );
    }
    if n < 0 {
        s.insert(0, '-');
    }
    s
}

struct Page<'a> {
    classic: Option<&'a crate::gfx::Gfx>,
    lines: Vec<(i32, i32, i32, i32, u32, String)>,
    img: sk::Pixmap,
    w: i32,
}
impl Page<'_> {
    // A small indexed sprite, independent of the detailed HD illustration.
    fn pixel_boot(&mut self, cx: i32, cy: i32) {
        const BOOT: &[&str] = &[
            "              ##",
            "   ##        #yy#",
            "  #wy##    ##yfby#",
            "  #wfy#####bbbfyyb#",
            "  #fybbbbbbwffbbbby#",
            " #yfffyyyybbbywwffby#",
            " #fyyffyfyyybbybbbyyb#",
            " #fybywfyffyybbwwffbyb##",
            " #fybywfybyffyybbbyybyyy##",
            " #fybyyffybyffyybbwwffyyyy###",
            " #yfybyyffybyffyybbbbbyyfffff###",
            " #byfybyyffybyffyyyyyyfffwwwwwff##",
            " #bbbbbyyyffybyffyyyyfffwwfffffffy#",
            " #yfffyybbbyyyyyyyyyyyyyyyyyyyyyyy#",
            "  #bbbb####bbbyyyyyyybbbbbbbbyyybb#",
            "   #yb# #yb#  ###bbbbffffffffbbb##",
            "   ###  ###     #yy#############",
            "               #ywf# #yb#  #yb#",
            "              #fywfy# ##    ##",
            "             #bfywfyb#",
            "        #####yyyyyyyyy#####",
            "       #wwfffffffffffffffyy#",
            "       #bbbbbbbbbbbbbbbbbbb#",
            "      #ddddd#wwfffffff#ddddd#",
            "      #ddddd#yyyyyyyyy#ddddd#",
            "     #ffffffffffffffffffffffy#",
            "     #########################",
        ];
        for (row, line) in BOOT.iter().enumerate() {
            for (col, c) in line.bytes().enumerate() {
                let rgb = match c {
                    b'#' => 0x110000,
                    b'b' => 0x994400,
                    b'y' => 0xee9900,
                    b'f' => 0xffdd44,
                    b'w' => 0xffffbb,
                    b'd' => 0x444455,
                    _ => continue,
                };
                self.rect(
                    cx + (col as i32 - 18) * 9,
                    cy + (row as i32 - 13) * 9,
                    9,
                    9,
                    rgb,
                );
            }
        }
    }

    fn backdrop(&mut self, paper: bool) {
        self.rect(0, 0, self.w, 720, 0x444466);
        if crate::assets::loaded() {
            super::marble(&mut self.img);
        }
        self.rect(20, 21, self.w - 32, 687, 0x000000);
        self.rect(16, 16, self.w - 32, 684, 0x435681);
        self.rect(16, 16, self.w - 34, 2, 0xaabbdc);
        self.rect(16, 16, 2, 682, 0xaabbdc);
        if paper {
            self.rect(18, 18, self.w - 36, 680, PAPER);
        } else if self.classic.is_some() {
            self.rect(18, 18, self.w - 36, 680, 0x000066);
        } else {
            for y in 18..698 {
                let c = |a: i32, b: i32| ((a * (698 - y) + b * (y - 18)) / 680) as u32;
                self.rect(
                    18,
                    y,
                    self.w - 36,
                    1,
                    c(29, 16) << 16 | c(52, 29) << 8 | c(102, 58),
                );
            }
        }
    }
    fn finish(self) -> sk::Pixmap {
        let Some(g) = self.classic else {
            return self.img;
        };
        // Quantize illustration colours before painting the native bitmap glyphs.
        let mut out = sk::Pixmap::new(640, 480).unwrap();
        for (i, pixel) in out.data_mut().chunks_exact_mut(4).enumerate() {
            let x = i % 640;
            let y = i / 640;
            let src = ((y * 3 / 2) * 960 + x * 3 / 2) * 4;
            for k in 0..3 {
                pixel[k] = (self.img.data()[src + k] >> 4) * 17;
            }
            pixel[3] = 255;
        }
        for (x, y, h, max, color, text) in self.lines {
            let bytes = bmp_formats::font::encode_cp437(&text);
            let mut options = vec![(3, 2), (3, 1), (2, 2), (1, 2), (2, 1), (1, 1)];
            options.retain(|&(n, scale)| {
                g.fonts[n as usize].as_ref().is_some_and(|f| {
                    i32::from(f.height) * scale <= h * 2 / 3 + 2
                        && bytes
                            .iter()
                            .all(|&c| c == b' ' || g.glyph(n, f, c).bits.iter().any(|&v| v != 0))
                })
            });
            let (n, scale) = options
                .into_iter()
                .find(|&(n, scale)| i32::from(g.text_width(n, &bytes)) * scale <= max * 2 / 3)
                .unwrap_or((1, 1));
            let Some(f) = &g.fonts[n as usize] else {
                continue;
            };
            let width = i32::from(g.text_width(n, &bytes)) * scale;
            let mut left = x * 2 / 3 - width / 2;
            let top = y * 2 / 3 - i32::from(f.height) * scale / 2;
            let rgb = match color {
                GOLD => 0xffcc55,
                WHITE => 0xffffff,
                MUTED => 0xccccff,
                INK => 0x111122,
                RED => 0x990000,
                _ => color,
            };
            for c in bytes {
                let b = g.glyph(n, f, c);
                for row in 0..i32::from(f.height) * scale {
                    for col in 0..i32::from(b.width) * scale {
                        let (u, v) = (left + col, top + row);
                        if (0..640).contains(&u)
                            && (0..480).contains(&v)
                            && b.pixel((col / scale) as usize, (row / scale) as usize)
                        {
                            let offset = ((v * 640 + u) * 4) as usize;
                            out.data_mut()[offset..offset + 3]
                                .copy_from_slice(&rgb.to_be_bytes()[1..]);
                        }
                    }
                }
                left += i32::from(b.width) * scale;
            }
        }
        out
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let (w, h) = if self.classic.is_some() {
            (w.max(2), h.max(2))
        } else {
            (w, h)
        };
        let color = if self.classic.is_some() {
            match color {
                RULE => 0xccccdd,
                0x354f70 | 0x354c68 | 0x4a6588 => 0x777799,
                _ => color,
            }
        } else {
            color
        };
        let mut pen = sk::Paint::default();
        pen.set_color_rgba8((color >> 16) as u8, (color >> 8) as u8, color as u8, 255);
        self.img.fill_rect(
            sk::Rect::from_xywh(x as f32, y as f32, w as f32, h as f32).unwrap(),
            &pen,
            Default::default(),
            None,
        );
    }
    fn txt(&mut self, x: i32, y: i32, h: i32, max: i32, color: u32, s: &str) {
        let s = s.to_uppercase();
        if s.is_empty() {
            return;
        }
        if self.classic.is_some() {
            self.lines.push((x, y, h, max, color, s));
            return;
        }
        let w = (s.chars().count() as f32 * h as f32 * 0.91).min(max as f32);
        label(
            &mut self.img,
            &s,
            [x as f32, y as f32, w, h as f32],
            color,
            1,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archived_results_survive_slot_changes() {
        let mut s = GameState::zeroed();
        let mut rt = Runtime::default();
        s.start_year = 2026;
        s.manager_count = 2;
        for (i, c) in s.clubs.iter_mut().enumerate() {
            let name = format!("Club {i}");
            c.name[..name.len()].copy_from_slice(name.as_bytes());
        }
        for tier in 0..3 {
            for (i, id) in layout().team_ids(tier).enumerate() {
                s.league_teams[tier][i] = id;
            }
        }
        let promoted = layout().first_team[1];
        s.managers[0].team = 0;
        s.managers[1].team = promoted;
        s.managers[0].balance = 120000;
        s.managers[1].balance = -90000;
        s.team_tables[0].points = [32, 40, 0, 0];
        s.players[1].name[..5].copy_from_slice(b"Meyer");
        s.players[1].team = 3;
        s.players[1].age = 24;
        s.players[1].counters[0] = 23;
        s.players[1].counters[1] = 31;
        rt.ledger.borrow_mut().open(&s);
        rt.archive.close_season(&s, &rt.cup_history);
        s.team_swap_slots(4, promoted, true);
        s.managers[1].balance = 230000;
        s.team_tables[0].points = [0; 4];
        let mut issue = Review::read(&s, &rt.archive, &rt).unwrap();
        issue.promotions(&s);
        assert_eq!(issue.pages(), 7);
        assert_eq!(issue.managers[0].row.points, 72);
        assert_eq!(issue.managers[0].titles, [0]);
        assert_eq!(issue.managers[1].tier, 1);
        assert_eq!(issue.managers[1].opening, -90000);
        assert_eq!(issue.managers[1].closing, 230000);
        assert!(issue.leagues[0].up.contains(&issue.managers[1].club));
        assert_eq!(issue.leagues[0].scorer.as_ref().unwrap().2, 23);
    }

    #[test]
    fn season_issue() {
        let leagues: [League; 3] = std::array::from_fn(|i| League {
            name: ["Bundesliga", "2. Bundesliga", "3. Liga"][i].into(),
            champion: ["FC München", "Dresden", "FC Essen"][i].into(),
            points: [72, 65, 77][i],
            scorer: Some((
                ["Alexander Winter", "Stefan Wagner", "Marco Sommer"][i].into(),
                ["VfL Bochum", "Dresden", "FC Essen"][i].into(),
                [21, 18, 24][i],
                [33, 32, 36][i],
            )),
            ..Default::default()
        });
        let old = vec![
            ("FC München".into(), 0),
            ("Dortmund".into(), 0),
            ("Hamburg".into(), 0),
            ("Dresden".into(), 1),
            ("Rostock".into(), 1),
            ("FC Essen".into(), 2),
            ("Erfurt".into(), 2),
        ];
        let row = TableRow {
            club: 0,
            played: 34,
            won: 22,
            drawn: 6,
            lost: 6,
            goals_for: 79,
            goals_against: 32,
            points: 72,
        };
        let manager = Manager {
            name: "Michael".into(),
            club: "FC München".into(),
            tier: 0,
            rank: 1,
            row,
            crowd: Some(52880),
            titles: vec![0, 1, 2],
            opening: 1200000,
            closing: 3160000,
            partial: false,
            balances: vec![
                1200000, 850000, 1600000, 1200000, 2410000, 2750000, 1940000, 1880000, 2010000,
                3160000,
            ],
            previous: Some(3),
        };
        let mut review = Review {
            year: 2026,
            leagues,
            old,
            cups: ["FC München", "FC München", "FC London", "Madrid"].map(|s| Some(s.into())),
            managers: vec![manager],
        };
        let mut state = GameState::zeroed();
        state.clubs[0].name[..7].copy_from_slice(b"Dresden");
        state.clubs[layout().first_team[1] as usize].name[..7].copy_from_slice(b"Hamburg");
        let l = layout();
        state.clubs[l.first_team[1] as usize + 1].name[..8].copy_from_slice(b"FC Essen");
        state.clubs[l.first_team[2] as usize].name[..7].copy_from_slice(b"Rostock");
        state.clubs[l.first_team[2] as usize + 1].name[..4].copy_from_slice(b"Bonn");
        state.clubs[63].name[..6].copy_from_slice(b"Erfurt");
        review.promotions(&state);
        assert_eq!(review.leagues[1].up, ["FC Essen"]);
        assert_eq!(review.leagues[1].down, ["Rostock"]);
        assert_eq!(review.leagues[2].up, ["Bonn"]);
        assert_eq!(review.leagues[2].down, ["Erfurt"]);
        assert_eq!(review.leagues[0].up, ["Dresden"]);
        assert_eq!(review.leagues[0].down, ["Hamburg"]);
        assert_eq!(review.pages(), 5);
        let mut gfx = crate::gfx::Gfx::new();
        let data = std::env::var_os("BMP_REVIEW_CLASSIC");
        if let Some(path) = data.as_ref() {
            gfx.set_fonts(&bmp_formats::font::FontSet::load(std::path::Path::new(path)).unwrap());
        }
        for (wide, classic) in [(false, false), (true, false), (false, true)] {
            for i in 0..review.pages() {
                let img = review.draw(i, wide, classic.then_some(&gfx));
                assert_eq!(
                    (img.width(), img.height()),
                    if classic {
                        (640, 480)
                    } else {
                        (if wide { 1280 } else { 960 }, 720)
                    }
                );
                if let Some(dir) = std::env::var_os("BMP_REVIEW_QA")
                    && (!classic || data.is_some())
                {
                    let rgb: Vec<_> = img
                        .data()
                        .chunks_exact(4)
                        .flat_map(|p| p[..3].iter().copied())
                        .collect();
                    crate::video::write_rgb_png(
                        &std::path::PathBuf::from(dir).join(format!("{}-{i}.png", img.width())),
                        img.width(),
                        img.height(),
                        &rgb,
                    )
                    .unwrap();
                }
            }
        }
    }
}
