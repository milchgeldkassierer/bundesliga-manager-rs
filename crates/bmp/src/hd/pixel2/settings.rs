use super::{Venue, Weather, clubs::AiCondition};

#[derive(Clone, Copy)]
pub(crate) struct Settings {
    pub individual: bool,
    pub build: u8,
    pub ai: AiCondition,
    pub weather: Option<Weather>,
    pub lights: Option<bool>,
    pub jubel: bool,
    pub titles: bool,
    pub fans: bool,
    pub staff: bool,
    pub branding: bool,
    pub effects: bool,
}
impl Settings {
    const CURRENT_BUILD: u8 = 9;
    pub fn read(data: &std::path::Path) -> Self {
        Self::parse(
            &std::fs::read_to_string(data.with_file_name("Pixel-HD.ini")).unwrap_or_default(),
        )
    }
    pub fn parse(text: &str) -> Self {
        let mut s = Self {
            individual: true,
            build: Self::CURRENT_BUILD,
            ai: AiCondition::ByTier,
            weather: None,
            lights: None,
            jubel: true,
            titles: true,
            fans: true,
            staff: true,
            branding: true,
            effects: true,
        };
        for line in text.lines() {
            let Some((key, value)) = line.trim_start_matches('\u{feff}').split_once('=') else {
                continue;
            };
            let v = value.trim();
            let on = v != "0";
            match key.trim() {
                "build" => {
                    s.build = v
                        .parse()
                        .ok()
                        .filter(|n| (1..=Self::CURRENT_BUILD).contains(n))
                        .unwrap_or(Self::CURRENT_BUILD)
                }
                "ki_los" => {
                    s.ai = if v == "auto" {
                        AiCondition::ByTier
                    } else if on {
                        AiCondition::DrawPerFixture
                    } else {
                        AiCondition::Good
                    }
                }
                "wetter" => {
                    s.weather = v
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| Weather::ALL.get(i).copied())
                }
                "licht" => {
                    s.lights = match v {
                        "0" => Some(false),
                        "1" => Some(true),
                        _ => None,
                    }
                }
                "jubel" => s.jubel = on,
                "titel" => s.titles = on,
                "fans" => s.fans = on,
                "personal" => s.staff = on,
                "banden" => s.branding = on,
                "effekte" => s.effects = on,
                _ => {}
            }
        }
        s.jubel &= s.build >= 3;
        s.titles &= s.build >= 5;
        s
    }
    pub fn apply(self, mut v: Venue) -> Venue {
        if self.build < 8 {
            v.grass = None;
        }
        v.generic_stands = !self.individual;
        if !self.individual
            || (self.build < 7
                && (self.build < 6 || !matches!(v.club, Some(0 | 1 | 10 | 20 | 24 | 65))))
        {
            v.club = None
        }
        if self.build < 4 {
            v.final_match = false;
            v.fill = 100
        }
        if self.build < 2 {
            v.weather = Weather::Clear;
            v.derby = false
        }
        v.supporter_blocks = self.build >= 9;
        v.fans = self.build >= 2 && self.fans;
        v.staff = self.build >= 2 && self.staff;
        v.effects = self.build >= 2 && self.effects;
        v.branding = self.branding;
        v
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generic_stand_preserves_attendance() {
        let mut settings = Settings::parse("");
        let original = Venue {
            club: Some(10),
            fill: 45,
            ..Default::default()
        };
        assert_eq!(settings.apply(original).club, Some(10));
        settings.individual = false;
        let result = settings.apply(original);
        assert!(result.club.is_none());
        assert_eq!(result.fill, 45);
        let final_game = settings.apply(Venue {
            final_match: true,
            competition: super::super::Competition::Champions,
            ..Default::default()
        });
        assert!(final_game.final_match && final_game.arena().is_none());
    }
    #[test]
    fn stages() {
        for i in 1..=Settings::CURRENT_BUILD {
            let s = Settings::parse(&format!("build={i}"));
            let v = s.apply(Venue {
                club: Some(63),
                fill: 31,
                ..Default::default()
            });
            assert_eq!(v.club.is_some(), i >= 7);
            assert_eq!(s.jubel, i >= 3);
            assert_eq!(s.titles, i >= 5);
            assert_eq!(v.fill == 31, i >= 4);
            assert_eq!(v.fans, i >= 2);
            assert_eq!(v.supporter_blocks, i >= 9);
        }
    }
}
