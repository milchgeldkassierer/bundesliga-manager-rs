use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Weather {
    #[default]
    Clear,
    Cloud,
    Rain,
    Snow,
    Fog,
}
impl Weather {
    pub const ALL: [Self; 5] = [Self::Clear, Self::Cloud, Self::Rain, Self::Snow, Self::Fog];
    fn seasonal(month: u8, seed: u32) -> Self {
        let roll = hash(seed) % 100;
        match month {
            12 | 1 | 2 if roll < 25 => Self::Snow,
            10..=12 | 1..=3 if roll < 35 => Self::Fog,
            6..=8 if roll < 65 => Self::Clear,
            1..=12 if roll < 52 => Self::Rain,
            1..=12 if roll < 76 => Self::Cloud,
            _ => Self::Clear,
        }
    }
}

/// One stable, presentation-only snapshot per fixture. No simulation RNG.
#[derive(Clone, Copy, Default)]
pub struct MatchContext {
    pub home_id: Option<u8>,
    pub domestic_tier: Option<u8>,
    pub home_control: clubs::Control,
    pub reference_capacity: Option<u32>,
    pub ai_condition_mode: clubs::AiCondition,
    pub capacity: Option<u32>,
    pub attendance: Option<u32>,
    pub condition: Option<u8>,
    pub competition: Option<Competition>,
    pub month: Option<u8>,
    pub weather: Option<Weather>,
    pub seed: u32,
    pub floodlights: Option<bool>,
    pub derby: bool,
    pub relegation: bool,
    pub final_match: bool,
    pub scoring_home: Option<bool>,
}
impl MatchContext {
    /// Only for Mod 2026 TickerEvent values of kind 0 and 1.
    /// The cup row is encoded as 10 + row; INI values are unrelated.
    pub fn for_chance(mut self, comp: u8, side: u8, goal: bool) -> Self {
        self.competition = match comp {
            0..=2 => Some(Competition::Liga),
            10 => Some(Competition::Dfb),
            11 if self.relegation => Some(Competition::Liga),
            11 => Some(Competition::Champions),
            12 => Some(Competition::Conference),
            13 => Some(Competition::Europa),
            _ => None,
        };
        self.scoring_home = if goal && side <= 1 {
            Some(side == 0)
        } else {
            None
        };
        self
    }
    pub fn venue(self) -> Venue {
        let (club, cap) = self.ground();
        let mut v = Venue::from_match(
            cap.unwrap_or(45000),
            self.grade(),
            self.competition.unwrap_or(Competition::Liga),
        );
        v.grass = Some(grass::Grass::new(self));
        v.club = club;
        v.fill = match (cap, self.attendance) {
            (Some(c), Some(n)) => ((u64::from(n.min(c)) * 100 + c as u64 / 2) / c as u64) as u8,
            _ => 100,
        };
        v.weather = self
            .weather
            .unwrap_or_else(|| Weather::seasonal(self.month.unwrap_or(0), self.seed));
        v.lights = self.floodlights;
        v.derby = self.derby;
        v.final_match = self.final_match && !self.relegation;
        v.scoring_home = self.scoring_home;
        v
    }
}
impl Venue {
    pub fn night(self) -> bool {
        self.lights.unwrap_or(self.competition.night())
    }
    pub(super) fn turf(self, c: Col, x: i32, y: i32) -> Col {
        match self.weather {
            Weather::Clear => c,
            Weather::Cloud => mix(c, [83, 101, 108], 28),
            Weather::Fog => mix(c, [177, 196, 200], (38 - (y - 180) / 9).max(5)),
            Weather::Rain => {
                let wet = hash((x / 14 + y * 1297) as u32) % 71;
                mix(
                    c,
                    if wet == 0 {
                        [155, 191, 197]
                    } else {
                        [14, 48, 62]
                    },
                    if wet == 0 { 27 } else { 22 },
                )
            }
            Weather::Snow => {
                let grain = (hash((x / 2 + y * 641) as u32) % 19) as i32;
                let drift = (hash((x / 14 + y / 6 * 101) as u32) % 14) as i32;
                let worn = (34 - ((x.min(1276 - x) - 66).abs() / 3 + (y - 275).abs())).max(0);
                mix(
                    c,
                    [211, 227, 234],
                    (46 + grain + drift - worn).clamp(15, 84),
                )
            }
        }
    }
    pub(super) fn sideline(self, d: &mut Canvas) {
        if self.staff {
            for (i, x) in [36, 85, 145, 332, 524, 752, 944, 1131, 1191, 1240]
                .into_iter()
                .enumerate()
            {
                let photo = matches!(i, 0 | 1 | 8 | 9);
                let vest = i == 3 || i == 6;
                let dir = if x < 640 { 1 } else { -1 };
                let y = if photo { 193 } else { 143 };
                let top = y - if photo { 17 } else { 24 };
                let ink = [20, 29, 44];
                let coat = if photo {
                    [94, 117, 138]
                } else if vest {
                    [240, 106, 32]
                } else {
                    [55, 127, 172]
                };
                for k in -10i32..=10 {
                    d.shade(x + k, y + 1, 60);
                    d.shade(x + k, y, 75);
                }
                for s in [-1, 1] {
                    d.rect(x + 2 * s - 1, top + 10, 3, y - top - 10, ink);
                    d.rect(x + 3 * s - 1, y - 2, 4, 2, ink);
                }
                d.rect(x - 5, top + 3, 11, 10, ink);
                d.rect(x - 4, top + 3, 9, 8, coat);
                d.rect(x - 3, top + 3, 2, 7, mix(coat, [255; 3], 25));
                d.rect(x - 2, top - 3, 5, 6, [205, 145, 99]);
                d.rect(x - 3, top - 4, 6, 3, ink);
                if photo {
                    d.rect(x + dir * 6 - 6, top, 13, 5, ink);
                    d.rect(x + dir * 8 - 2, top + 1, 5, 3, [207, 211, 197]);
                    d.rect(x + dir * 12 - 1, top - 1, 3, 7, ink);
                    d.rect(x + dir * 4 - 1, top + 5, 3, 2, [223, 160, 119]);
                    d.rect(x - 8, y - 4, 6, 4, ink);
                } else if vest {
                    d.rect(x - 4, top + 7, 9, 2, [237, 228, 165]);
                } else {
                    d.rect(x - 3, top + 5, 7, 2, [210, 222, 230]);
                }
            }
        }
        if self.weather == Weather::Fog || self.weather == Weather::Cloud {
            for y in 0..180 {
                for x in 0..1280 {
                    let i = ((y * 1280 + x) * 4) as usize;
                    let c = [d.buf[i], d.buf[i + 1], d.buf[i + 2]];
                    d.put(
                        x,
                        y,
                        mix(
                            c,
                            [186, 201, 211],
                            if self.weather == Weather::Cloud {
                                8
                            } else {
                                55 - y / 10
                            },
                        ),
                    );
                }
            }
        }
    }
    pub(super) fn particles(self, d: &mut Canvas, time: f32, ball: Pt) {
        let snow = self.weather == Weather::Snow;
        if !snow && self.weather != Weather::Rain {
            return;
        }
        for i in 0..if snow { 450 } else { 690 } {
            let h = hash(i + 701);
            let wind = if snow {
                time * 1.35 + (time * 0.28 + i as f32).sin() * 3.
            } else {
                -time * 5.
            };
            let x = ((h % 1280) as i32 + wind as i32).rem_euclid(1280);
            let y = ((h / 1280 % 448) as i32
                + (time
                    * if snow {
                        2.5 + (h % 4) as f32
                    } else {
                        23. + (h % 8) as f32
                    }) as i32)
                .rem_euclid(448);
            if (x - ball.0).abs() < 10 && (y - ball.1).abs() < 15 {
                continue;
            }
            if !snow && y > 180 && i % 10 == 0 && (time * 2.) as u32 % 3 == i % 3 {
                d.put(x - 1, y, [136, 188, 183]);
                d.put(x + 1, y, [136, 188, 183]);
                continue;
            }
            for j in 0..if snow { 1 + (i % 2) as i32 } else { 5 } {
                let a = x - j / 3 - d.origin.0;
                let b = y + j - d.origin.1;
                if a < 0 || b < 0 || a >= d.w || b >= d.h {
                    continue;
                }
                let at = ((b * d.w + a) * 4) as usize;
                let c = [d.buf[at], d.buf[at + 1], d.buf[at + 2]];
                d.put(
                    x - j / 3,
                    y + j,
                    mix(c, [234, 245, 255], if snow { 82 } else { 24 }),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relegation_is_not_european() {
        let c = MatchContext {
            relegation: true,
            final_match: true,
            ..Default::default()
        }
        .for_chance(11, 0, true)
        .venue();
        assert_eq!(c.competition, Competition::Liga);
        assert!(!c.night() && !c.final_match);
    }
    #[test]
    fn competition_mapping() {
        let c = MatchContext::default();
        for (code, cup) in [
            (0, Competition::Liga),
            (1, Competition::Liga),
            (2, Competition::Liga),
            (10, Competition::Dfb),
            (11, Competition::Champions),
            (12, Competition::Conference),
            (13, Competition::Europa),
        ] {
            let v = c.for_chance(code, 0, true).venue();
            assert_eq!(v.competition, cup);
            assert_eq!(v.scoring_home, Some(true));
            assert_eq!(c.for_chance(code, 1, false).scoring_home, None);
            assert_eq!(c.for_chance(code, 1, true).scoring_home, Some(false));
        }
        assert_eq!(c.for_chance(255, 255, true).competition, None);
    }
    #[test]
    fn fixture_context() {
        assert_eq!(
            Settings::parse("build=007").apply(MatchContext::default().venue()),
            Venue { supporter_blocks: false, ..Default::default() }
        );
        let c = MatchContext {
            capacity: Some(14001),
            attendance: Some(7000),
            condition: Some(3),
            month: Some(1),
            competition: Some(Competition::Europa),
            ..Default::default()
        };
        let v = c.venue();
        assert_eq!((v.size, v.condition, v.fill), (1, 1, 50));
        assert!(v.night());
        assert_eq!(v, c.venue());
        let x = MatchContext {
            capacity: Some(0),
            weather: Some(Weather::Snow),
            floodlights: Some(false),
            ..c
        }
        .venue();
        assert_eq!(x.fill, 100);
        assert!(!x.night());
        assert_eq!(x.weather, Weather::Snow);
    }
}
