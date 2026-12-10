//! MOD2026 (PRD R22): the fixture lists of the league phases with their pots. Not part of the
//! original.
//!
//! A league phase orders its 36 clubs by strength and cuts the order into pots: four pots of
//! [`EIGHT_DAY_POT`] clubs for eight match days, six pots of [`SIX_DAY_POT`] for six. League
//! index `pot * size + i` is club `i` of pot `pot`. With eight match days a club meets two
//! clubs of every pot, its own included, one of them at home; with six it meets one club of
//! every pot and plays three matches at home. So nobody plays the strongest clubs only.
//!
//! The tables are written by `tools/euro-schedule.py`: the pairings follow a rule (a ring
//! inside a pot and two shifted matchings between two pots; one match inside the pot and one
//! with every other pot), and the script spreads them over the match days so that the rows
//! of home or of away matches stay short.

use crate::euro_league::PAIRINGS;

/// Clubs of a pot of a league phase of eight match days.
pub(crate) const EIGHT_DAY_POT: usize = 9;
/// Clubs of a pot of a league phase of six match days.
pub(crate) const SIX_DAY_POT: usize = 6;

/// The pairings `[home, away]` of the eight match days by league index.
#[rustfmt::skip]
pub(crate) const EIGHT_DAYS: [[[u8; 2]; PAIRINGS]; 8] = [
    [[2, 32], [6, 16], [10, 11], [12, 7], [13, 35], [15, 1], [17, 3], [18, 19], [20, 34], [21, 14], [22, 27], [23, 28], [24, 0], [25, 9], [26, 31], [29, 4], [30, 5], [33, 8]],
    [[1, 2], [4, 5], [6, 27], [7, 17], [9, 31], [13, 8], [14, 0], [18, 3], [19, 12], [20, 21], [22, 23], [24, 25], [26, 10], [28, 11], [29, 30], [32, 15], [33, 16], [34, 35]],
    [[0, 20], [3, 4], [5, 6], [7, 28], [8, 9], [10, 22], [11, 23], [12, 13], [15, 18], [16, 19], [24, 29], [25, 1], [27, 2], [30, 21], [31, 14], [32, 33], [34, 17], [35, 26]],
    [[3, 33], [4, 24], [5, 15], [8, 0], [9, 10], [12, 34], [13, 25], [14, 27], [17, 30], [18, 11], [21, 22], [23, 16], [26, 2], [28, 19], [29, 20], [31, 6], [32, 7], [35, 1]],
    [[1, 31], [2, 3], [6, 26], [10, 5], [11, 12], [14, 15], [16, 29], [17, 9], [18, 32], [19, 4], [20, 13], [21, 35], [22, 7], [23, 8], [25, 30], [27, 28], [33, 24], [34, 0]],
    [[0, 30], [1, 11], [3, 13], [4, 14], [7, 18], [8, 19], [15, 28], [16, 2], [20, 5], [21, 6], [24, 17], [25, 26], [27, 10], [29, 12], [31, 22], [32, 23], [33, 34], [35, 9]],
    [[0, 1], [2, 22], [3, 23], [4, 34], [5, 25], [7, 8], [9, 21], [10, 32], [11, 6], [12, 24], [13, 14], [15, 16], [17, 20], [19, 33], [26, 18], [28, 29], [30, 31], [35, 27]],
    [[0, 10], [1, 21], [2, 12], [5, 35], [6, 7], [8, 29], [9, 4], [11, 33], [14, 26], [16, 17], [19, 20], [22, 15], [23, 24], [27, 18], [28, 3], [30, 13], [31, 32], [34, 25]],
];

/// The pairings `[home, away]` of the six match days by league index.
#[rustfmt::skip]
pub(crate) const SIX_DAYS: [[[u8; 2]; PAIRINGS]; 6] = [
    [[1, 14], [3, 16], [5, 12], [6, 32], [8, 34], [10, 30], [13, 0], [15, 2], [17, 4], [18, 24], [20, 26], [22, 28], [25, 19], [27, 21], [29, 23], [31, 11], [33, 7], [35, 9]],
    [[0, 30], [2, 32], [4, 34], [7, 27], [9, 29], [11, 25], [12, 20], [14, 22], [16, 18], [19, 17], [21, 13], [23, 15], [24, 10], [26, 6], [28, 8], [31, 1], [33, 3], [35, 5]],
    [[0, 8], [2, 10], [4, 6], [7, 5], [9, 1], [11, 3], [13, 25], [15, 27], [17, 29], [18, 31], [20, 33], [22, 35], [24, 12], [26, 14], [28, 16], [30, 23], [32, 19], [34, 21]],
    [[1, 26], [3, 28], [5, 24], [6, 23], [8, 19], [10, 21], [12, 33], [14, 35], [16, 31], [18, 7], [20, 9], [22, 11], [25, 0], [27, 2], [29, 4], [30, 15], [32, 17], [34, 13]],
    [[0, 3], [2, 5], [4, 1], [6, 9], [8, 11], [10, 7], [12, 15], [14, 17], [16, 13], [19, 22], [21, 18], [23, 20], [25, 28], [27, 24], [29, 26], [31, 34], [33, 30], [35, 32]],
    [[1, 18], [3, 20], [5, 22], [7, 16], [9, 12], [11, 14], [13, 10], [15, 6], [17, 8], [19, 2], [21, 4], [23, 0], [24, 31], [26, 33], [28, 35], [30, 29], [32, 25], [34, 27]],
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::euro_league::CLUBS;

    /// Every day pairs all clubs, no two clubs meet twice, and a club meets `per_pot` clubs
    /// of every pot. Returns each club's venues by day (`true` = home) and its home matches
    /// by the opponent's pot.
    fn check(
        days: &[[[u8; 2]; PAIRINGS]],
        pot: usize,
        per_pot: usize,
    ) -> (Vec<Vec<bool>>, Vec<Vec<usize>>) {
        let pots = CLUBS / pot;
        let mut met = vec![vec![false; CLUBS]; CLUBS];
        let mut venues = vec![Vec::new(); CLUBS];
        let mut opponents = vec![vec![0usize; pots]; CLUBS];
        let mut homes = vec![vec![0usize; pots]; CLUBS];
        for day in days {
            let mut playing = [false; CLUBS];
            for &[h, a] in day {
                let (h, a) = (usize::from(h), usize::from(a));
                assert!(
                    h != a && !playing[h] && !playing[a],
                    "a club plays once a day"
                );
                playing[h] = true;
                playing[a] = true;
                assert!(!met[h][a], "no pairing twice");
                met[h][a] = true;
                met[a][h] = true;
                venues[h].push(true);
                venues[a].push(false);
                opponents[h][a / pot] += 1;
                opponents[a][h / pot] += 1;
                homes[h][a / pot] += 1;
            }
            assert!(playing.iter().all(|&p| p));
        }
        for club in &opponents {
            assert_eq!(club, &vec![per_pot; pots]);
        }
        (venues, homes)
    }

    /// The longest row of matches at one venue.
    fn longest_row(venues: &[bool]) -> usize {
        venues
            .chunk_by(|a, b| a == b)
            .map(<[bool]>::len)
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn eight_days_give_two_clubs_of_every_pot_one_of_them_at_home() {
        let (venues, homes) = check(&EIGHT_DAYS, EIGHT_DAY_POT, 2);
        for club in 0..CLUBS {
            assert_eq!(homes[club], [1; 4], "club {club}");
            assert!(longest_row(&venues[club]) <= 3, "club {club}");
        }
    }

    #[test]
    fn six_days_give_one_club_of_every_pot_and_three_home_matches() {
        let (venues, homes) = check(&SIX_DAYS, SIX_DAY_POT, 1);
        for club in 0..CLUBS {
            assert_eq!(homes[club].iter().sum::<usize>(), 3, "club {club}");
            assert!(longest_row(&venues[club]) <= 2, "club {club}");
        }
    }
}
