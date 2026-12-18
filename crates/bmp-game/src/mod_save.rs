//! MOD2026 (PRD R27, R33, R37): the block a mod save carries after the original format's
//! last byte, where the original's loader reads nothing: what the lists of the cups show of
//! days and rounds that are over, and the archive of the seasons played. The game's own
//! state does not keep them.
//!
//! The block is the magic, a version byte and the content. Version 1 holds the results of
//! the European cups' league match days ([`DayResults`]), version 2 adds the knock-out
//! rounds played ([`CupHistory`]); both have a fixed length and are found from the file's
//! end. Version 3 adds the archive ([`Archive`]), which grows with every season: its bytes
//! follow the rounds, and the block ends with their number as a 32-bit little-endian
//! value, so that it is found from the file's end too. A game writes version 3 and reads
//! all three.
//!
//! Before that block a save carries one of its own with the mod's switches of the settings
//! screen ([`ModSwitches`], PRD R45 and R50): [`NEWS_MAGIC`] and a byte. A program from before
//! it finds its block from the file's end as ever and does not see this one; a save without it
//! has everything switched on. A program that only knows the bits of the mails keeps the others.
//!
//! Before the switches a save carries the managers' account books ([`Ledger`], PRD R52): their
//! bytes, the number of those bytes as a 32-bit little-endian value and [`LEDGER_MAGIC`], so
//! that this block is found from its end as well. A program from before it does not see it.

use crate::archive::Archive;
use crate::cup_history::{CupHistory, HISTORY_LEN};
use crate::euro_league::{DayResults, RESULTS_LEN};
use crate::ledger::Ledger;
use crate::mod_mail::ModSwitches;

/// The first bytes of the block.
const MAGIC: &[u8; 8] = b"BMPMOD26";
/// The versions without the knock-out rounds, with them and with the archive.
const VERSION_RESULTS: u8 = 1;
const VERSION_HISTORY: u8 = 2;
const VERSION_ARCHIVE: u8 = 3;
const HEAD_LEN: usize = MAGIC.len() + 1;
/// Bytes of the archive's length at the end of a block of version 3.
const TAIL_LEN: usize = 4;
/// The first bytes of the block with the settings of the mails.
const NEWS_MAGIC: &[u8; 8] = b"BMPNEWS1";
const NEWS_LEN: usize = NEWS_MAGIC.len() + 1;
/// The last bytes of the block with the account books.
const LEDGER_MAGIC: &[u8; 8] = b"BMPLEDG1";

/// What a mod save carries after the original format.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub results: DayResults,
    pub history: CupHistory,
    /// `None` in a save from before the archive (versions 1 and 2).
    pub archive: Option<Archive>,
    pub news: ModSwitches,
    /// `None` in a save from before the account books, or with books that cannot be read.
    pub ledger: Option<Ledger>,
}

/// The blocks a mod save ends with.
pub fn trailer(
    results: &DayResults,
    history: &CupHistory,
    archive: &Archive,
    news: ModSwitches,
    ledger: &Ledger,
) -> Vec<u8> {
    let mut out = ledger.bytes();
    out.extend_from_slice(&(out.len() as u32).to_le_bytes());
    out.extend_from_slice(LEDGER_MAGIC);
    out.extend_from_slice(NEWS_MAGIC);
    out.push(news.byte());
    out.extend_from_slice(MAGIC);
    out.push(VERSION_ARCHIVE);
    out.extend_from_slice(results.bytes());
    out.extend_from_slice(&history.bytes());
    let archive = archive.bytes();
    out.extend_from_slice(&archive);
    out.extend_from_slice(&(archive.len() as u32).to_le_bytes());
    out
}

/// The content of the last `len` bytes of `bytes` when they are a block of `version`.
fn block(bytes: &[u8], version: u8, len: usize) -> Option<&[u8]> {
    let block = bytes.get(bytes.len().checked_sub(HEAD_LEN.checked_add(len)?)?..)?;
    let (head, content) = block.split_at(HEAD_LEN);
    (head[..MAGIC.len()] == MAGIC[..] && head[MAGIC.len()] == version).then_some(content)
}

/// The content of a block of version 3 at the end of `bytes`: the results, the rounds and
/// the archive's bytes.
fn archive_block(bytes: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let tail = bytes.last_chunk::<TAIL_LEN>()?;
    let len = usize::try_from(u32::from_le_bytes(*tail)).ok()?;
    let fixed = RESULTS_LEN + HISTORY_LEN;
    let content = block(
        bytes,
        VERSION_ARCHIVE,
        fixed.checked_add(len)?.checked_add(TAIL_LEN)?,
    )?;
    let (results, rest) = content.split_at(RESULTS_LEN);
    let (history, rest) = rest.split_at(HISTORY_LEN);
    Some((results, history, &rest[..len]))
}

/// The settings of the mails in the block `bytes` ends with; every mail without one.
fn news_block(bytes: &[u8]) -> ModSwitches {
    match bytes.last_chunk::<NEWS_LEN>() {
        Some([magic @ .., news]) if magic == NEWS_MAGIC => ModSwitches::from_byte(*news),
        _ => ModSwitches::default(),
    }
}

/// The account books in the block `bytes` ends with, before the settings of the mails when
/// the save has them.
fn ledger_block(bytes: &[u8]) -> Option<Ledger> {
    let bytes = match bytes.last_chunk::<NEWS_LEN>() {
        Some([magic @ .., _]) if magic == NEWS_MAGIC => &bytes[..bytes.len() - NEWS_LEN],
        _ => bytes,
    };
    let bytes = bytes.strip_suffix(LEDGER_MAGIC)?;
    let (bytes, len) = bytes.split_last_chunk::<TAIL_LEN>()?;
    let len = usize::try_from(u32::from_le_bytes(*len)).ok()?;
    Ledger::from_bytes(&bytes[bytes.len().checked_sub(len)?..])
}

/// What the save file `bytes` carries after the original format: the kept results, the
/// rounds and the archive. A save of version 1 has no rounds, one of version 1 or 2 no
/// archive, and a block whose archive cannot be read keeps its results and rounds; `None`
/// for a save without the block (an older one, or the original's) or with an unknown
/// version of it.
pub fn from_save(bytes: &[u8]) -> Option<Kept> {
    if let Some((results, history, archive)) = archive_block(bytes) {
        let len = HEAD_LEN + results.len() + history.len() + archive.len() + TAIL_LEN;
        let before = &bytes[..bytes.len() - len];
        return Some(Kept {
            news: news_block(before),
            ledger: ledger_block(before),
            results: DayResults::from_bytes(results),
            history: CupHistory::from_bytes(history),
            archive: Archive::from_bytes(archive),
        });
    }
    if let Some(content) = block(bytes, VERSION_HISTORY, RESULTS_LEN + HISTORY_LEN) {
        let (results, history) = content.split_at(RESULTS_LEN);
        return Some(Kept {
            results: DayResults::from_bytes(results),
            history: CupHistory::from_bytes(history),
            ..Kept::default()
        });
    }
    let results = block(bytes, VERSION_RESULTS, RESULTS_LEN)?;
    Some(Kept {
        results: DayResults::from_bytes(results),
        ..Kept::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::GameState;

    /// An archive that has looked at a small game: careers and club names of its own.
    fn archive() -> Archive {
        let mut s = GameState::zeroed();
        s.clubs[3].name[..4].copy_from_slice(b"CLUB");
        s.players[1].name[..3].copy_from_slice(b"ONE");
        s.players[1].team = 3;
        s.players[1].counters = [4, 7];
        let mut archive = Archive::default();
        archive.after_matches(&s);
        archive
    }

    /// Account books with a booking.
    fn ledger() -> Ledger {
        let mut s = GameState::program_start();
        s.manager_count = 1;
        s.managers[0].balance = 1500;
        let mut ledger = Ledger::default();
        ledger.book(&s, 0, crate::ledger::Text::Donations, 0, 0, 500);
        ledger
    }

    #[test]
    fn a_save_carries_results_rounds_and_the_archive_after_its_last_byte() {
        let save = vec![0x5a; 4000];
        assert_eq!(from_save(&save), None);
        assert_eq!(from_save(b"short"), None);

        let results = DayResults::from_bytes(&[3; RESULTS_LEN]);
        let history = CupHistory::from_bytes(&[7; HISTORY_LEN]);
        let archive = archive();
        assert_ne!(archive, Archive::default());
        let mut file = save.clone();
        let mut news = ModSwitches::default();
        news.set(crate::mod_mail::News::Records, false);
        news.set_wealth_charge(false);
        let ledger = ledger();
        file.extend(trailer(&results, &history, &archive, news, &ledger));
        assert_eq!(
            file.len(),
            save.len()
                + ledger.bytes().len()
                + TAIL_LEN
                + LEDGER_MAGIC.len()
                + NEWS_LEN
                + HEAD_LEN
                + RESULTS_LEN
                + HISTORY_LEN
                + archive.bytes().len()
                + TAIL_LEN
        );
        let kept = Kept {
            results: results.clone(),
            history: history.clone(),
            archive: Some(archive.clone()),
            news,
            ledger: Some(ledger.clone()),
        };
        assert_eq!(from_save(&file), Some(kept.clone()));
        // A save from before the account books has none; the rest is read as ever.
        let books = ledger.bytes().len() + TAIL_LEN + LEDGER_MAGIC.len();
        let mut bookless = save.clone();
        bookless.extend_from_slice(&file[save.len() + books..]);
        let no_books = Kept {
            ledger: None,
            ..kept.clone()
        };
        assert_eq!(from_save(&bookless), Some(no_books.clone()));
        // Nor has a save whose books are damaged.
        let mut damaged = file.clone();
        damaged[save.len()] ^= 0xff;
        assert_eq!(from_save(&damaged), Some(no_books.clone()));
        // A save from before the settings of the mails has them all on.
        let mut without = save.clone();
        without.extend_from_slice(&file[save.len() + books + NEWS_LEN..]);
        let all_on = Kept {
            news: ModSwitches::default(),
            ..no_books
        };
        assert_eq!(from_save(&without), Some(all_on));

        // A save of version 2 has the results and the rounds, one of version 1 the results
        // only; neither has an archive.
        let mut old = save.clone();
        old.extend_from_slice(MAGIC);
        old.push(VERSION_HISTORY);
        old.extend_from_slice(results.bytes());
        old.extend_from_slice(&history.bytes());
        let kept = Kept {
            results: results.clone(),
            history: history.clone(),
            ..Kept::default()
        };
        assert_eq!(from_save(&old), Some(kept));
        let mut older = save.clone();
        older.extend_from_slice(MAGIC);
        older.push(VERSION_RESULTS);
        older.extend_from_slice(results.bytes());
        let kept = Kept {
            results: results.clone(),
            ..Kept::default()
        };
        assert_eq!(from_save(&older), Some(kept));

        // An unknown version is no block, nor is a block whose length does not fit.
        let version = save.len() + books + NEWS_LEN + MAGIC.len();
        let mut unknown = file.clone();
        unknown[version] += 1;
        assert_eq!(from_save(&unknown), None);
        let mut cut = file.clone();
        let at = cut.len() - TAIL_LEN;
        cut[at] ^= 1;
        assert_eq!(from_save(&cut), None);
        cut[at..].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(from_save(&cut), None);

        // An archive that cannot be read leaves the results and the rounds.
        let mut broken = save.clone();
        broken.extend_from_slice(MAGIC);
        broken.push(VERSION_ARCHIVE);
        broken.extend_from_slice(results.bytes());
        broken.extend_from_slice(&history.bytes());
        broken.extend_from_slice(&[9, 9, 9]);
        broken.extend_from_slice(&3u32.to_le_bytes());
        let kept = Kept {
            results,
            history,
            ..Kept::default()
        };
        assert_eq!(from_save(&broken), Some(kept));
    }
}
