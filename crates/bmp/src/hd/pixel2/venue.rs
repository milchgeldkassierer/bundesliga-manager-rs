use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Competition {
    Liga,
    Champions,
    Europa,
    Conference,
    Dfb,
}
impl Competition {
    #[cfg(test)]
    pub const ALL: [Self; 5] = [
        Self::Liga,
        Self::Champions,
        Self::Europa,
        Self::Conference,
        Self::Dfb,
    ];
    pub fn night(self) -> bool {
        self != Self::Liga
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Liga => "Liga",
            Self::Dfb => "DFB-Pokal",
            Self::Champions => "UEFA Champions League",
            Self::Europa => "UEFA Europa League",
            Self::Conference => "UEFA Conference League",
        }
    }
}

/// Same four capacity bands and three condition pairs as stadium_picture.
/// TORE has no match metadata. The live match supplies the match context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Venue {
    pub club: Option<u8>,
    pub generic_stands: bool,
    pub size: usize,
    pub condition: usize,
    pub(super) grass: Option<grass::Grass>,
    pub competition: Competition,
    pub fill: u8,
    pub weather: Weather,
    pub lights: Option<bool>,
    pub derby: bool,
    pub final_match: bool,
    pub scoring_home: Option<bool>,
    pub staff: bool,
    pub fans: bool,
    pub supporter_blocks: bool,
    pub effects: bool,
    pub branding: bool,
}
impl Default for Venue {
    fn default() -> Self {
        Self {
            club: None,
            generic_stands: false,
            size: 2,
            condition: 2,
            grass: None,
            competition: Competition::Liga,
            fill: 100,
            weather: Weather::Clear,
            lights: None,
            derby: false,
            final_match: false,
            scoring_home: None,
            staff: true,
            fans: true,
            supporter_blocks: true,
            effects: true,
            branding: true,
        }
    }
}
impl Venue {
    pub fn from_match(places: u32, grade: u8, competition: Competition) -> Self {
        Self {
            size: [14000, 34000, 54000]
                .into_iter()
                .filter(|&n| places > n)
                .count(),
            condition: usize::from(grade.saturating_sub(1) / 2).min(2),
            competition,
            ..Default::default()
        }
    }
    pub fn first_row(self) -> i32 {
        [102, 80, 0, 45][self.size]
    }
    pub fn surface(self, x: i32, y: i32, mut c: Col) -> Col {
        let age = 2 - self.condition as i32;
        if let Some(grass) = self.grass {
            c = grass.paint(c, x, y, self.weather);
        } else if age > 0 {
            let dx = x.min(1276 - x);
            let d = (dx - 76) * (dx - 76) / 3 + (y - 275) * (y - 275);
            let grain = hash((x / 4 + y / 3 * 432) as u32) % 25;
            let patch = hash((x / 23 + y / 11 * 79) as u32) % 17;
            let stress =
                (45 - d / 80).max(0) + (28 - ((x - 638).abs() / 3 + (y - 303).abs())).max(0);
            let lane = (16 - ((y - 310).abs() / 3 + (dx - 160).abs() / 7)).max(0);
            let wear = (grain as i32 + patch as i32 + stress + lane - 27).max(0);
            c = mix(c, [158, 123, 71], (age * (wear + 5)).min(79));
        }
        if self.night() {
            // Fixed light pools in pitch space, independent of the camera.
            let ax = (x - 320).rem_euclid(640) - 320;
            let ay = y - 311;
            let fall = (ax * ax / 5300 + ay * ay / 670).min(40);
            c = mix(c, [8, 36, 64], 13 + fall);
            let hot = 40 - fall;
            c = [
                c[0].saturating_sub(9),
                c[1].saturating_add(hot as u8),
                c[2].saturating_add((hot / 2) as u8),
            ];
        }
        c
    }
    pub(super) fn skyline(self, d: &mut Canvas, base: i32) {
        let dark = self.night();
        for y in 0..base {
            let (top, low) = if dark {
                ([6, 14, 39], [65, 75, 126])
            } else {
                ([105, 160, 197], [237, 222, 184])
            };
            d.rect(0, y, 1280, 1, mix(top, low, 100 * y / base));
        }
        for i in 0..52 {
            let x = i * 26;
            let h = hash(i as u32 + 91);
            let y = base - 18 - (h % 27) as i32;
            let wall = if dark { [30, 40, 67] } else { [150, 160, 160] };
            d.rect(x, y, 28, base - y, wall);
            for j in 0..6 {
                d.rect(
                    x + j,
                    y - j,
                    28 - 2 * j,
                    1,
                    if dark { [19, 26, 47] } else { [119, 89, 82] },
                );
            }
            d.rect(x + 19, y - 9, 3, 7, wall);
            for a in 0..3 {
                for b in 0..3 {
                    d.rect(
                        x + 4 + a * 8,
                        y + 3 + b * 8,
                        4,
                        5,
                        if dark && (h >> (a + b * 3)) & 1 != 0 {
                            [254, 196, 112]
                        } else {
                            [68, 81, 98]
                        },
                    )
                }
            }
        }
        for i in 0..155 {
            let seed = hash(i * 79);
            let x = i as i32 * 9;
            let height = 12 + (seed % 18) as i32;
            for k in -10i32..=10 {
                let crown = base - height + k * k / 10 + (hash((x + k) as u32) % 4) as i32;
                let leaf = if dark { [12, 34, 41] } else { [48, 88, 63] };
                d.rect(
                    x + k,
                    crown,
                    1,
                    base - crown,
                    mix(
                        leaf,
                        [144, 179, 93],
                        if dark { 0 } else { (seed % 19) as i32 },
                    ),
                );
                d.rect(
                    x + k,
                    crown,
                    1,
                    2,
                    mix(leaf, [182, 199, 97], if dark { 5 } else { 32 }),
                );
            }
        }
    }
    fn architecture(self, d: &mut Canvas, kits: &[Col; 12]) {
        let steel = [[113, 79, 59], [111, 120, 125], [174, 191, 197]][self.condition];
        let fascia = mix(steel, [15, 29, 53], 50);
        let edge = [28, 37, 52];
        match self.size {
            0 => {
                self.skyline(d, 95);
                d.rect(0, 89, 1280, 12, fascia);
                for i in 0..65 {
                    let x = i * 20;
                    d.rect(x, 80, 2, 48, steel);
                    d.rect(x, 82, 20, 1, steel);
                    d.rect(x, 87, 20, 1, steel);
                    d.rect(x, 90, 19, 1, steel);
                }
                // A shallow standing terrace with timber front and crush barriers.
                d.rect(0, 126, 1280, 16, edge);
                for i in 0..160 {
                    let x = i * 8;
                    d.rect(
                        x,
                        129,
                        7,
                        12,
                        mix(steel, [93, 67, 50], 27 + (hash(i as u32) % 45) as i32),
                    );
                    if i % 6 == 0 {
                        d.rect(x, 118, 2, 12, steel);
                        d.rect(x, 118, 48, 2, steel);
                    }
                }
            }
            1 => {
                self.skyline(d, 77);
                for x in (0..1280).step_by(160) {
                    d.rect(x, 47, 159, 31, edge);
                    for i in 0..8 {
                        let a = x + i * 20;
                        d.line((a, 63), (a + 10, 75), steel);
                        d.line((a + 10, 75), (a + 20, 63), steel);
                        d.rect(a, 46, 19, 9, fascia);
                    }
                    d.rect(x, 45, 160, 2, steel);
                    d.rect(x, 55, 160, 6, mix(kits[0], edge, 35));
                    d.rect(x, 61, 160, 2, steel);
                    d.rect(x, 75, 160, 2, fascia);
                    d.rect(x, 60, 5, 67, edge);
                    d.rect(x, 61, 2, 66, steel);
                }
            }
            2 => {}
            _ => {
                // Press boxes suspended between the two seating decks.
                d.rect(0, 38, 1280, 31, edge);
                d.rect(0, 38, 1280, 2, steel);
                for i in 0..80 {
                    let x = i * 16;
                    d.rect(x, 43, 14, 15, [51, 72, 97]);
                    d.rect(
                        x,
                        44,
                        14,
                        3,
                        if self.night() {
                            [255, 218, 156]
                        } else {
                            [133, 165, 179]
                        },
                    );
                    d.line((x + 1, 52), (x + 6, 47), [98, 129, 155]);
                    d.rect(x + 7, 51, 3, 6, edge);
                    d.rect(x, 58, 14, 1, steel);
                }
                d.rect(0, 61, 1280, 8, fascia);
                d.rect(0, 62, 1280, 2, steel);
                d.rect(0, 67, 1280, 2, [217, 165, 73]);
                for x in (0..1280).step_by(98) {
                    d.rect(x, 69, 6, 57, edge);
                    d.rect(x, 70, 2, 52, steel);
                    d.line((x, 85), (x + 15, 69), steel);
                    d.line((x, 85), (x - 15, 69), steel);
                }
            }
        }
    }
    pub(super) fn finish(self, d: &mut Canvas, kits: &[Col; 12]) {
        if self.arena().is_some() {
            finals::paint(d, self);
            if self.branding {
                stadium::european_boards(d, self.competition);
            }
            return;
        }
        if let Some(p) = self.profile() {
            p.paint(d, self)
        } else {
            self.architecture(d, kits)
        }
        let spacing = [328, 320, 240, 160][self.size];
        let height = [72, 66, 55, 66][self.size];
        let offset = [110, 80, 120, 80][self.size];
        if self == Self::default() {
            return;
        }
        let age = 2 - self.condition as i32;
        for y in 0..180 {
            for x in 0..1280 {
                let i = ((y * 1280 + x) * 4) as usize;
                let mut c = [d.buf[i], d.buf[i + 1], d.buf[i + 2]];
                if self.club.is_none() && age > 0 && y >= self.first_row().saturating_sub(18) {
                    let stain = hash((x / 6 + y / 12 * 256) as u32) % 15;
                    c = mix(c, [119, 103, 87], age * (6 + stain as i32));
                    if hash((x / 2 + y * 641) as u32) % 100 < (age * 3) as u32 {
                        c = mix(c, [56, 44, 33], 45)
                    }
                }
                if self.night() {
                    let ax = (x + spacing / 2 - offset).rem_euclid(spacing) - spacing / 2;
                    let dy = y - height;
                    let glow = (42 - (ax * ax + dy * dy) / 73).max(0);
                    c = mix(c, [5, 14, 47], if y >= 144 { 13 } else { 45 });
                    c = mix(c, [143, 197, 255], glow);
                }
                d.put(x, y, c)
            }
        }
        if self.night() {
            for x in (offset..1300).step_by(spacing as usize) {
                let y = height;
                if self.size == 0 {
                    d.rect(x - 2, y, 4, 24, [47, 54, 76]);
                    d.line((x - 18, y + 4), (x, y + 14), [88, 112, 139]);
                    d.line((x + 18, y + 4), (x, y + 14), [88, 112, 139]);
                }
                d.rect(x - 22, y - 5, 44, 11, [30, 49, 81]);
                d.rect(x - 21, y - 4, 42, 9, [101, 162, 210]);
                for j in -4..4 {
                    let a = x + j * 5;
                    d.rect(a, y - 3, 4, 7, [185, 236, 255]);
                    for v in [y - 3, y + 1] {
                        d.rect(a, v, 4, 3, [255, 255, 248]);
                    }
                }
            }
        }
        if self.branding && self.competition != Competition::Liga {
            stadium::european_boards(d, self.competition);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn match_bands() {
        for (size, places) in [14000, 14001, 34000, 34001, 54000, 54001]
            .into_iter()
            .enumerate()
        {
            for g in 1..=6 {
                let v = Venue::from_match(places, g, Competition::Champions);
                assert_eq!(v.size, (size + 1) / 2);
                assert_eq!(v.condition, (g as usize - 1) / 2);
                assert!(v.competition.night());
            }
        }
    }
}
