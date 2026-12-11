//! MOD2026 (PRD R31): what the game level gives a new manager, the two places where the mod
//! grades it level by level. The level is stored as `5 - shown level` (`DS:4a28`,
//! [`crate::state::GameState::level`]): 5 is the easiest game (shown as level 0), 0 the
//! hardest (shown as 5). Without the mod both functions give the original's value.
//!
//! Everything else the level does stays the original's in a mod game: the line bonus of the
//! manager's team, the sponsors' offers, the crowd, cards and injuries, the training
//! threshold (one lower at the easiest level, so skills rise sooner) and the bank's base
//! rate (it only rises at the three easiest levels, which makes the long loans the cheapest).

/// The stored level as an index 0..=5; anything else counts as the nearest end.
fn index(level: i8) -> usize {
    level.clamp(0, 5) as usize
}

/// The mod's start money by stored level: a ladder from 1.2 million (shown level 5) to
/// 1.9 million (shown level 0), with the original's 1.5 million at the preselected level 2.
const MOD_START_BALANCE: [i32; 6] = [
    1_200_000, 1_300_000, 1_400_000, 1_500_000, 1_700_000, 1_900_000,
];

/// A new manager's balance. The original gives 1.5 million, and 1.9 million at the stored
/// level 4 only (shown level 1).
///
/// Origin: BMMAIN.EXE 18bc:3950 (start_menu_new_or_load, manager loop)
pub fn start_balance(level: i8, mod2026: bool) -> i32 {
    if mod2026 {
        MOD_START_BALANCE[index(level)]
    } else if level == 4 {
        1_900_000
    } else {
        1_500_000
    }
}

/// The lowest start skill of a new manager's players in the third tier (the caller adds the
/// start tier's and the one-year game's bonus; a skill is drawn from this base to base + 5).
/// The original gives one point per two levels (27..=29), the mod one per level (25..=30)
/// with the original's 28 at the preselected level.
///
/// Origin: BMMAIN.EXE 18bc:3950 (start_menu_new_or_load, manager loop)
pub fn start_skill_base(level: i8, mod2026: bool) -> i16 {
    if mod2026 {
        index(level) as i16 + 0x19
    } else {
        i16::from(level) / 2 + 0x1b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_original_keeps_its_values() {
        let balance: Vec<i32> = (0..=5).map(|l| start_balance(l, false)).collect();
        assert_eq!(
            balance,
            [
                1_500_000, 1_500_000, 1_500_000, 1_500_000, 1_900_000, 1_500_000
            ]
        );
        let skill: Vec<i16> = (0..=5).map(|l| start_skill_base(l, false)).collect();
        assert_eq!(skill, [27, 27, 28, 28, 29, 29]);
    }

    /// PRD R31: money and start skills fall level by level; the preselected level (shown 2,
    /// stored 3) keeps the original's.
    #[test]
    fn the_mod_grades_every_level() {
        let balance: Vec<i32> = (0..=5).map(|l| start_balance(l, true)).collect();
        assert!(balance.windows(2).all(|w| w[0] < w[1]));
        assert_eq!((balance[0], balance[5]), (1_200_000, 1_900_000));
        let skill: Vec<i16> = (0..=5).map(|l| start_skill_base(l, true)).collect();
        assert_eq!(skill, [25, 26, 27, 28, 29, 30]);
        assert_eq!(start_balance(3, true), start_balance(3, false));
        assert_eq!(start_skill_base(3, true), start_skill_base(3, false));
        // A level outside 0..=5 counts as the nearest end.
        assert_eq!(start_balance(-1, true), 1_200_000);
        assert_eq!(start_skill_base(9, true), 30);
    }
}
