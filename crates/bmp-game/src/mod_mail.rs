//! MOD2026 (PRD R39, R45): the mails about news a manager gets in his inbox: new advertising
//! offers, new players on the transfer list and the full hundreds his players reach. The
//! settings screen switches each kind on and off ([`ModSwitches`]). Not part of the
//! original.
//!
//! The mails only inform. They go to the inbox like the original's mail about a finished
//! stadium construction: the office opens the inbox at the manager's next turn, and the mail
//! is deleted after three half-weeks. They bear the date of the day and draw no random
//! number, so the game goes on exactly as without them.

use bmp_i18n::text;

use crate::archive::{Feat, Milestone};
use crate::finance::message_queue_add_today;
use crate::rng::{NumberFormat, format_long_thousands};
use crate::sponsors::{new_offers_mail_lines, open_offers};
use crate::squad::{find_player_by_id, squad_count_listed};
use crate::state::{CLUB_LISTED, GameState, MANAGER_SLOTS, TRANSFER_LIST};

/// The kinds of mails, in the order of the settings' switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// New offers for free advertising slots ([`new_offers`]).
    Offers,
    /// New players on the transfer list ([`new_on_transfer_list`]).
    Transfers,
    /// A player's full hundreds ([`milestones`]).
    Records,
}

impl News {
    pub const ALL: [News; 3] = [News::Offers, News::Transfers, News::Records];

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// Bit of [`ModSwitches`] for the charge on a high balance, beside those of [`News`].
const WEALTH_CHARGE_OFF: u8 = 1 << 3;

/// The mod's own switches of the settings screen: which mails come, and whether a balance above
/// 2 million costs the monthly charge (PRD R50). Everything is on unless switched off; like the
/// game's other settings they are those of the game, not of one manager.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModSwitches {
    off: u8,
}

impl ModSwitches {
    pub fn on(self, news: News) -> bool {
        self.off & news.bit() == 0
    }

    pub fn set(&mut self, news: News, on: bool) {
        if on {
            self.off &= !news.bit();
        } else {
            self.off |= news.bit();
        }
    }

    /// Whether a manager of the upper two leagues pays the original's monthly charge on a
    /// balance above 2 million ([`crate::finance::finance_monthly_expenses`]).
    pub fn wealth_charge(self) -> bool {
        self.off & WEALTH_CHARGE_OFF == 0
    }

    pub fn set_wealth_charge(&mut self, on: bool) {
        if on {
            self.off &= !WEALTH_CHARGE_OFF;
        } else {
            self.off |= WEALTH_CHARGE_OFF;
        }
    }

    /// The byte of a save: a bit for everything switched off.
    pub(crate) fn byte(self) -> u8 {
        self.off
    }

    pub(crate) fn from_byte(off: u8) -> Self {
        Self { off }
    }
}

/// The rows of [`GameState::team_slots`] a mail may take a slot of: the one the original
/// leaves empty first.
const MAIL_ROWS: [u8; 3] = [0, 1, 2];

/// Posts `lines` to the inbox of manager `m`; nothing without a free message slot.
fn post(state: &mut GameState, m: usize, lines: &[Vec<u8>; 3]) -> bool {
    let lines = [&lines[0][..], &lines[1][..], &lines[2][..]];
    message_queue_add_today(state, m, lines, &MAIL_ROWS)
}

fn number(v: u32) -> Vec<u8> {
    let fmt = NumberFormat {
        pad_width: 1,
        ..Default::default()
    };
    format_long_thousands(v as i32, fmt)
}

/// The current manager's advertising offers were drawn anew: a mail names his free slots,
/// also those he may cancel after a promotion, and the best offers for them. None without a
/// free slot or an offer for it.
pub fn new_offers(state: &mut GameState, switches: ModSwitches) -> bool {
    let Some(m) = state.current_index().filter(|&m| m < MANAGER_SLOTS) else {
        return false;
    };
    let open = open_offers(state, m);
    if !switches.on(News::Offers) || open.best == [0; 2] {
        return false;
    }
    post(state, m, &new_offers_mail_lines(&open))
}

/// The players the clubs have on the transfer list (pool records).
pub fn club_listed(state: &GameState) -> Vec<u8> {
    let count = usize::from(squad_count_listed(state, TRANSFER_LIST));
    state.squads[TRANSFER_LIST][..count]
        .iter()
        .map(|r| r.player_id)
        .filter(|&p| state.players[usize::from(p)].owner_manager == CLUB_LISTED)
        .collect()
}

/// The four positions as the transfer list names them.
const POSITIONS: [&[u8]; 4] = [b"TOR", b"ABW", b"MIT", b"ANG"];
/// The first line of the mail about the transfer list.
pub const TRANSFERS_HEAD: &[u8] = b"Neu auf der Transferliste:";

/// The transfer list may have changed since the clubs had the players `before` on it
/// ([`club_listed`]): a mail to every manager counts the new ones by position and names the
/// strongest, by the mean of his three skills. None when there is no new player.
pub fn new_on_transfer_list(state: &mut GameState, switches: ModSwitches, before: &[u8]) {
    if !switches.on(News::Transfers) {
        return;
    }
    let Some(lines) = new_on_transfer_list_lines(state, before) else {
        return;
    };
    for m in 0..usize::from(state.manager_count).min(MANAGER_SLOTS) {
        post(state, m, &lines);
    }
}

fn new_on_transfer_list_lines(state: &GameState, before: &[u8]) -> Option<[Vec<u8>; 3]> {
    let position = |p: u8| usize::from(state.players[usize::from(p)].position_band()).min(3);
    let mut new = club_listed(state);
    new.retain(|p| !before.contains(p));
    let strength = |p: u8| {
        let mut records = state.squads[TRANSFER_LIST].iter();
        records
            .find(|r| r.player_id == p)
            .map_or(0, |r| r.average_skill())
    };
    // The first one of the list on a tie.
    let best = new.iter().copied().rev().max_by_key(|&p| strength(p))?;
    let counts: Vec<Vec<u8>> = (0..POSITIONS.len())
        .map(|k| (k, new.iter().filter(|&&p| position(p) == k).count()))
        .filter(|&(_, n)| n != 0)
        .map(|(k, n)| [&number(n as u32)[..], b" ", text!(POSITIONS[k])].concat())
        .collect();
    let name = state.players[usize::from(best)].name();
    Some([
        text!(TRANSFERS_HEAD).to_vec(),
        counts.join(&b", "[..]),
        [
            text!(b"Bester: "),
            name,
            b" (",
            &number(strength(best) as u32),
            b")",
        ]
        .concat(),
    ])
}

/// The full hundreds reached on a match day ([`crate::archive::Archive::after_matches`]): a
/// mail for each to the manager whose player it is.
pub fn milestones(state: &mut GameState, switches: ModSwitches, reached: &[Milestone]) {
    if !switches.on(News::Records) {
        return;
    }
    for milestone in reached {
        let Some((group, _)) = find_player_by_id(state, milestone.player) else {
            continue;
        };
        let player = &state.players[usize::from(milestone.player)];
        // A manager's player on the transfer list is still his.
        let m = match group {
            TRANSFER_LIST => usize::from(player.owner_manager),
            m => m,
        };
        if m < usize::from(state.manager_count).min(MANAGER_SLOTS) {
            let lines = milestone_lines(player.name(), milestone);
            post(state, m, &lines);
        }
    }
}

/// The three lines of the mail about `milestone` of the player `name`.
pub fn milestone_lines(name: &[u8], milestone: &Milestone) -> [Vec<u8>; 3] {
    let (verb, what): (&[u8], &[u8]) = match milestone.feat {
        Feat::Games => (text!(b"macht sein "), text!(b". Spiel")),
        Feat::Goals => (text!(b"schie~t sein "), text!(b". Tor")),
        Feat::Assists => (text!(b"gibt seine "), text!(b". Vorlage")),
        Feat::Yellow => (text!(b"sieht seine "), text!(b". Gelbe Karte")),
        Feat::Red => (text!(b"sieht seine "), text!(b". Rote Karte")),
    };
    [
        name.to_vec(),
        [verb, &number(milestone.count), what].concat(),
        text!(b"f}r den Verein.").to_vec(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::Archive;
    use crate::league_layout::{MOD2026, set_layout};
    use crate::sponsors::NEW_OFFERS_HEAD;
    use crate::state::NO_OWNER;

    /// Two managers on 14 August 2026, the second one's turn.
    fn state() -> Box<GameState> {
        set_layout(&MOD2026);
        let mut s = Box::new(GameState::zeroed());
        s.manager_count = 2;
        s.current_manager = 1;
        (s.managers[0].team, s.managers[1].team) = (5, 6);
        (s.day_of_month, s.month, s.year) = (14, 7, 2026);
        for p in &mut s.players {
            p.owner_manager = NO_OWNER;
        }
        s
    }

    fn off(news: News) -> ModSwitches {
        let mut switches = ModSwitches::default();
        switches.set(news, false);
        switches
    }

    /// The lines of manager `m`'s mails, the newest first, without the template's last blank.
    fn inbox(s: &GameState, m: usize) -> Vec<Vec<String>> {
        let Some(mails) = s.messages.get(m) else {
            return Vec::new();
        };
        mails
            .iter()
            .map(|mail| {
                let text = String::from_utf8_lossy(&mail.bytes);
                let text = text.trim_end_matches('\0').trim_end_matches('^');
                text.split('^').map(|l| l.trim_end().to_string()).collect()
            })
            .collect()
    }

    /// Puts pool record `p` as `name` into record `i` of `group`.
    fn put(s: &mut GameState, group: usize, i: usize, p: u8, name: &[u8], skill: u8) {
        s.players[usize::from(p)].name[..name.len()].copy_from_slice(name);
        s.players[usize::from(p)].team = 5 + group as u8;
        s.players[usize::from(p)].owner_manager = group as u8;
        s.squads[group][i].player_id = p;
        s.squads[group][i].skills = [skill; 3];
    }

    #[test]
    fn the_switches_are_on_until_switched_off() {
        let mut switches = ModSwitches::default();
        assert!(News::ALL.into_iter().all(|n| switches.on(n)));
        switches.set(News::Transfers, false);
        assert_eq!(News::ALL.map(|n| switches.on(n)), [true, false, true]);
        assert_eq!(ModSwitches::from_byte(switches.byte()), switches);
        switches.set(News::Transfers, true);
        assert_eq!(switches, ModSwitches::default());
    }

    /// The mail goes to the current manager, dated today, and moves nothing but the inbox.
    #[test]
    fn new_offers_come_with_every_draw_while_a_slot_is_free() {
        let mut s = state();
        // Manager 1's third shirt offer; every slot is free.
        s.far_002e[88..92].copy_from_slice(&85_000i32.to_le_bytes());
        let old = s.clone();
        assert!(!new_offers(&mut s, off(News::Offers)));
        assert!(*s == *old);
        assert!(new_offers(&mut s, ModSwitches::default()));
        assert!(inbox(&s, 0).is_empty());
        let mail = &inbox(&s, 1)[0];
        assert_eq!(mail[0], "14. August 2026");
        assert_eq!(mail[1].as_bytes(), NEW_OFFERS_HEAD);
        assert!(mail[2].starts_with("Trikot frei: bis 85.000"), "{mail:?}");
        assert_eq!(s.far_56e2, [0, 1, 0, 0]);
        assert_eq!(s.team_slots[0][0], 3);
        assert_eq!(s.message_pointers[0][0], s.messages[1][0].old_pointer);
        let mut want = old.clone();
        want.messages = s.messages.clone();
        want.message_counts = [0, 1, 0, 0];
        want.far_56e2 = s.far_56e2;
        want.team_slots = s.team_slots;
        want.message_pointers = s.message_pointers;
        assert!(*s == *want);
        // The next draw is worth a mail again.
        assert!(new_offers(&mut s, ModSwitches::default()));
        assert_eq!(inbox(&s, 1).len(), 2);

        // Nothing without a free slot, an offer or a message slot.
        let mut bound = old.clone();
        bound.far_0000[2] = 12;
        assert!(!new_offers(&mut bound, ModSwitches::default()));
        let mut none = old.clone();
        none.far_002e.fill(0);
        assert!(!new_offers(&mut none, ModSwitches::default()));
        let mut full = old.clone();
        full.team_slots = [[2; 10]; 3];
        let before = full.clone();
        assert!(!new_offers(&mut full, ModSwitches::default()));
        assert!(*full == *before);
    }

    /// The office shows the unread messages only: a later one does not bring the older ones
    /// back, and what is deleted unread no longer counts.
    #[test]
    fn the_flag_counts_the_unread_messages() {
        use crate::news::message_delete;
        let mut s = state();
        s.far_002e[88..92].copy_from_slice(&85_000i32.to_le_bytes());
        let all = ModSwitches::default();
        assert!(new_offers(&mut s, all) && new_offers(&mut s, all));
        assert_eq!(s.far_56e2[1], 2);
        // The manager reads them; one more comes.
        s.far_56e2[1] = 0;
        assert!(new_offers(&mut s, all));
        assert_eq!((s.far_56e2[1], s.message_counts[1]), (1, 3));
        // A read one goes, then the unread one.
        let [new, _, old] = [0, 1, 2].map(|i| s.messages[1][i].old_pointer);
        message_delete(&mut s, old);
        assert_eq!(s.far_56e2[1], 1);
        message_delete(&mut s, new);
        assert_eq!((s.far_56e2[1], s.message_counts[1]), (0, 1));
    }

    #[test]
    fn new_players_on_the_transfer_list_come_by_mail_to_every_manager() {
        let mut s = state();
        for (i, (p, name, skill)) in [
            (10, &b"KEEPER"[..], 50),
            (80, b"MIDDLE", 61),
            (100, b"FORWARD", 61),
        ]
        .into_iter()
        .enumerate()
        {
            put(&mut s, TRANSFER_LIST, i, p, name, skill);
            s.players[usize::from(p)].position_value = [0, 50, 75][i];
        }
        assert_eq!(club_listed(&s), [10, 80, 100]);
        // A player a manager put on the list is not the clubs'.
        put(&mut s, TRANSFER_LIST, 3, 140, b"OWN", 99);
        s.players[140].owner_manager = 0;
        assert_eq!(club_listed(&s), [10, 80, 100]);

        let old = s.clone();
        new_on_transfer_list(&mut s, off(News::Transfers), &[]);
        new_on_transfer_list(&mut s, ModSwitches::default(), &[10, 80, 100, 99]);
        assert!(*s == *old);
        new_on_transfer_list(&mut s, ModSwitches::default(), &[10, 99]);
        for m in 0..2 {
            assert_eq!(
                inbox(&s, m)[0][1..],
                [
                    "Neu auf der Transferliste:",
                    "1 MIT, 1 ANG",
                    "Bester: MIDDLE (61)"
                ]
            );
        }
        assert_eq!((s.current_manager, s.saved_manager), (1, 0));
    }

    /// A player's numbers grow over a match day; his manager hears of every full hundred.
    #[test]
    fn a_full_hundred_comes_by_mail_to_the_players_manager() {
        let mut s = state();
        put(&mut s, 0, 0, 30, b"VETERAN", 60);
        put(&mut s, 1, 0, 90, b"STRIKER", 60);
        put(&mut s, TRANSFER_LIST, 0, 91, b"LISTED", 60);
        s.players[91].owner_manager = 1;
        let mut archive = Archive::default();
        // The first look: 99 games in league and cup, 98 goals, 99 yellow and red cards.
        s.players[30].counters = [0, 95];
        s.squads[0][0].appearances = [0, 3, 1];
        s.players[90].counters = [98, 20];
        s.squads[TRANSFER_LIST][0].cards = [99, 99, 0];
        assert!(archive.after_matches(&s).is_empty());
        archive.before_matches(&s);
        // The day: the 100th cup game, three goals, a yellow and a red card.
        s.squads[0][0].appearances[2] += 1;
        s.players[90].counters = [101, 21];
        s.squads[TRANSFER_LIST][0].cards = [100, 100, 0];
        let reached = archive.after_matches(&s);
        let of = |player, feat| Milestone {
            player,
            feat,
            count: 100,
        };
        assert_eq!(
            reached,
            [
                of(30, Feat::Games),
                of(90, Feat::Goals),
                of(91, Feat::Yellow),
                of(91, Feat::Red)
            ]
        );
        let old = s.clone();
        milestones(&mut s, off(News::Records), &reached);
        assert!(*s == *old);
        milestones(&mut s, ModSwitches::default(), &reached);
        assert_eq!(
            inbox(&s, 0),
            [[
                "14. August 2026",
                "VETERAN",
                "macht sein 100. Spiel",
                "f}r den Verein."
            ]]
        );
        let lines: Vec<String> = inbox(&s, 1).iter().map(|m| m[1..3].join(" ")).collect();
        assert_eq!(
            lines,
            [
                "LISTED sieht seine 100. Rote Karte",
                "LISTED sieht seine 100. Gelbe Karte",
                "STRIKER schie~t sein 100. Tor",
            ]
        );
        // The same numbers are no news; the next hundred is.
        assert!(archive.after_matches(&s).is_empty());
        s.players[90].counters[0] = 201;
        let reached = archive.after_matches(&s);
        assert_eq!((reached.len(), reached[0].count), (1, 200));
        // What the season's end clears and a new season counts adds up.
        archive.before_matches(&s);
        s.players[90].counters = [0, 0];
        archive.before_matches(&s);
        s.players[90].counters = [99, 0];
        assert_eq!(archive.after_matches(&s)[0].count, 300);
    }
}
