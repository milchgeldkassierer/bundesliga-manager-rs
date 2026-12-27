//! Portable presentation only. The original draw still selects the outcome
//! and family and consumes exactly the same simulation RNG stream.
use bmp_formats::tore::{Anzahl, SceneChoice, Variant};
use bmp_game::scene_gen::{KINDS, Kind};

#[derive(Default)]
pub(super) struct Pool {
    bags: [Bag; 6],
    recent: [Option<Kind>; 3],
}

#[derive(Default)]
struct Bag {
    remaining: Vec<Pick>,
    previous: Option<Pick>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pick {
    File(i16),
    Live(Kind),
}

impl Pick {
    fn pattern(self, goal: bool) -> Kind {
        match self {
            Self::Live(kind) => kind,
            // Same order as package/media.rs. For user-edited HD files this
            // is only a spacing hint and never excludes a file from a cycle.
            Self::File(n) => match KINDS[n as usize % KINDS.len()] {
                Kind::KeeperError if !goal => Kind::LongShot,
                kind => kind,
            },
        }
    }
}

impl Pool {
    /// A returned kind replaces this showing with a fresh generated attack.
    /// Otherwise the updated scene number is read from the selected archive.
    pub(super) fn choose(
        &mut self,
        choice: &mut SceneChoice,
        counts: &Anzahl,
        classic: bool,
        seed: u32,
    ) -> Option<Kind> {
        let (family, last) = match choice.variant {
            Variant::Plain => (0, i16::from(counts.max_scene)),
            Variant::E => (1, counts.e_count as i16),
            Variant::J => (2, counts.j_count as i16),
        };
        let goal = choice.goal;
        let bag = &mut self.bags[family * 2 + usize::from(goal)];
        let hd = !classic && choice.variant == Variant::Plain;
        if bag.remaining.is_empty() {
            bag.remaining.extend((2..=last).map(Pick::File));
            if hd {
                bag.remaining.extend(
                    KINDS
                        .into_iter()
                        .filter(|&k| goal || k != Kind::KeeperError)
                        .map(Pick::Live),
                );
            }
        }
        let len = bag.remaining.len();
        if len == 0 {
            return None;
        }
        // The archive draw contributes entropy without re-rolling the match.
        let start =
            (seed.rotate_left(13) ^ (choice.number as u32).wrapping_mul(2654435761)) as usize % len;
        let order = (start..len).chain(0..start);
        let index = order
            .min_by_key(|&i| {
                let item = bag.remaining[i];
                let duplicate = Some(item) == bag.previous;
                let recency = if hd {
                    self.recent
                        .iter()
                        .position(|&k| k == Some(item.pattern(goal)))
                        .map_or(0, |p| 3 - p)
                } else {
                    0
                };
                (duplicate, recency)
            })
            .unwrap();
        let item = bag.remaining.swap_remove(index);
        bag.previous = Some(item);
        if hd {
            self.recent.rotate_right(1);
            self.recent[0] = Some(item.pattern(goal));
        }
        match item {
            Pick::File(n) => {
                choice.number = n;
                None
            }
            Pick::Live(kind) => Some(kind),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn complete_cycles_even_with_identical_draws() {
        let counts = Anzahl {
            max_scene: 43,
            e_count: 5,
            j_count: 2,
        };
        for classic in [true, false] {
            let mut pool = Pool::default();
            for _ in 0..5 {
                for (variant, files) in [(Variant::Plain, 42), (Variant::E, 4), (Variant::J, 1)] {
                    for goal in [true, false] {
                        let live = if classic || variant != Variant::Plain {
                            0
                        } else if goal {
                            10
                        } else {
                            9
                        };
                        let mut seen = BTreeSet::new();
                        let mut kinds = Vec::new();
                        for _ in 0..files + live {
                            let mut c = SceneChoice {
                                number: 2,
                                variant,
                                goal,
                                force_e: variant == Variant::E,
                            };
                            if let Some(k) = pool.choose(&mut c, &counts, classic, 7) {
                                assert!(goal || k != Kind::KeeperError);
                                assert!(!kinds.contains(&k));
                                kinds.push(k);
                            } else {
                                assert!(seen.insert(c.number));
                            }
                            assert_eq!(
                                (c.variant, c.goal, c.force_e),
                                (variant, goal, variant == Variant::E)
                            );
                        }
                        assert_eq!(seen, (2..=files as i16 + 1).collect());
                        assert_eq!(kinds.len(), live);
                    }
                }
            }
        }
    }

    #[test]
    fn interleaved_goals_and_misses_have_independent_cycles() {
        let counts = Anzahl {
            max_scene: 4,
            e_count: 5,
            j_count: 2,
        };
        let mut pool = Pool::default();
        let mut last = [0; 2];
        for i in 0..120 {
            for goal in [true, false] {
                let mut c = SceneChoice {
                    number: 2,
                    variant: Variant::Plain,
                    goal,
                    force_e: false,
                };
                assert!(pool.choose(&mut c, &counts, true, i).is_none());
                assert_ne!(last[goal as usize], c.number);
                last[goal as usize] = c.number;
            }
        }
    }
}
