//! Pitch coordinates keep divots fixed through camera movement and replays.
use super::{
    Col, MatchContext, Venue, Weather,
    clubs::{AiCondition, Control},
    hash, mix,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Grass {
    grade: u8,
    month: u8,
    minute: u8,
    seed: u32,
}

impl Venue {
    pub(crate) fn at_minute(mut self, minute: u8) -> Self {
        if let Some(g) = &mut self.grass {
            g.minute = minute.min(120);
        }
        self
    }
}

// Cumulative percentages for grades 1..5. The remaining draws get grade 6.
fn draw(tier: u8, roll: u32) -> u8 {
    let thresholds = [
        [0, 2, 7, 20, 54],
        [2, 8, 23, 49, 80],
        [7, 21, 46, 73, 92],
        [15, 38, 65, 87, 97],
    ][usize::from(tier.min(3))];
    1 + thresholds.partition_point(|&limit| roll >= limit) as u8
}

impl Grass {
    pub(super) fn new(ctx: MatchContext) -> Self {
        let grade = if ctx.neutral() {
            6
        } else if ctx.home_control == Control::Ai && ctx.ai_condition_mode == AiCondition::ByTier {
            // Foreign clubs have no domestic tier. Treat them like a top-flight host.
            draw(
                ctx.domestic_tier.unwrap_or(0),
                hash(ctx.seed ^ 0xbad5_eed1) % 100,
            )
        } else {
            ctx.grade()
        };
        Self {
            grade,
            month: ctx.month.unwrap_or(0),
            minute: 0,
            seed: hash(ctx.seed ^ 0x51ce_1251),
        }
    }

    pub(super) fn paint(self, c: Col, x: i32, y: i32, weather: Weather) -> Col {
        let poor = 6 - i32::from(self.grade);
        let wet = matches!(weather, Weather::Rain | Weather::Snow);
        let (tint, amount, soil, stress) = match self.month {
            3..=5 => ([68, 177, 71], 27, [125, 102, 62], 1),
            6..=8 => ([166, 174, 52], 17 + poor * 3, [174, 133, 77], 2),
            9..=11 => ([131, 123, 40], 28 + poor * 2, [131, 89, 52], 3),
            12 | 1 | 2 => ([150, 161, 153], 39, [115, 92, 68], 4),
            _ => ([0; 3], 0, [138, 104, 65], 1),
        };
        let c = mix(c, tint, amount);
        // Perspective-compressed rough edges at two different scales.
        let noise = |u: i32, v: i32| (hash(self.seed ^ (u + v * 1301) as u32) % 21) as i32 - 10;
        let grain = noise(x / 2, y);
        let patch = noise((x + grain / 2) / 13, (y + grain / 4) / 6);
        let dx = x.min(1276 - x);
        let goal = (63 - (dx - 78).pow(2) / 88 - (y - 275).pow(2) / 13).max(0);
        let spot = (34 - (dx - 176).pow(2) / 21 - (y - 280).pow(2) / 6).max(0);
        let centre = (37 - (x - 638).pow(2) / 130 - (y - 303).pow(2) / 29).max(0);
        let lane = (19 - (y - 310).abs() / 3 - (dx - 165).abs() / 9).max(0);
        let traffic = goal + spot + centre + lane;
        let progress = i32::from(self.minute) * (stress + if wet { 5 } else { 2 }) / 45;
        let wear = (traffic * (poor * 12 + progress * 2 + 4) / 100
            + (grain + patch + poor * 3 - 17) * poor / 4
            + poor * 2)
            .clamp(0, 83);
        let dirt = if wet {
            mix(soil, [62, 47, 38], 53)
        } else {
            soil
        };
        mix(c, dirt, wear)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lower_tiers_increase_risk() {
        for roll in 0..100 {
            for tier in 0..3 {
                assert!(draw(tier, roll) >= draw(tier + 1, roll));
            }
        }
        for (tier, expected) in [7, 23, 46, 65].into_iter().enumerate() {
            assert_eq!(
                (0..100).filter(|&n| draw(tier as u8, n) <= 3).count(),
                expected
            );
        }
    }

    #[test]
    fn seasonal_pitch() {
        let ctx = MatchContext {
            home_control: Control::Manager,
            condition: Some(2),
            ai_condition_mode: AiCondition::ByTier,
            seed: 33,
            ..Default::default()
        };
        let mut colours = std::collections::HashSet::new();
        for month in [4, 7, 10, 1] {
            let v = MatchContext {
                month: Some(month),
                ..ctx
            }
            .venue();
            let at = |m| v.at_minute(m).surface(78, 275, [56, 133, 78]);
            assert_ne!(at(0), at(90));
            assert!(colours.insert(at(45)));
            assert_eq!(v.grass.unwrap().grade, 2);
        }
        let ai = MatchContext {
            home_control: Control::Ai,
            domestic_tier: Some(2),
            ..ctx
        };
        assert_eq!(
            ai.for_chance(10, 0, true).venue().grass,
            ai.for_chance(10, 1, false).venue().grass
        );
        assert_eq!(
            MatchContext {
                final_match: true,
                ..ai
            }
            .for_chance(10, 0, true)
            .venue()
            .grass
            .unwrap()
            .grade,
            6
        );
    }

    #[test]
    #[ignore = "manual pitch contact sheet, set BMP_GRASS_PREVIEW"]
    fn export_grass() {
        let path = std::env::var("BMP_GRASS_PREVIEW").unwrap();
        let mut pixels = vec![0u8; 960 * 560 * 3];
        for (i, month) in [4, 7, 10, 1].into_iter().enumerate() {
            let v = MatchContext {
                month: Some(month),
                weather: Some(Weather::Clear),
                home_control: Control::Manager,
                condition: Some(3),
                seed: 33,
                ..Default::default()
            }
            .venue()
            .at_minute(85);
            let r = super::super::Renderer::at(None, v);
            for y in 0..280 {
                for x in 0..480 {
                    let index = ((i / 2 * 280 + y) * 960 + (i % 2 * 480 + x)) * 3;
                    let src = ((y + 147) * 1280 + x) * 4;
                    pixels[index..index + 3].copy_from_slice(&r.pitch.data()[src..src + 3]);
                }
            }
        }
        crate::video::write_rgb_png(std::path::Path::new(&path), 960, 560, &pixels).unwrap();
    }
}
