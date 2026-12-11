//! MOD2026 (PRD R27, R33): the block a mod save carries after the original format's last
//! byte, where the original's loader reads nothing: what the lists of the cups show of days
//! and rounds that are over. The game's own state does not keep it.
//!
//! The block is the magic, a version byte and the content. Version 1 holds the results of
//! the European cups' league match days ([`DayResults`]), version 2 adds the knock-out
//! rounds played ([`CupHistory`]). A game writes version 2 and reads both.

use crate::cup_history::{CupHistory, HISTORY_LEN};
use crate::euro_league::{DayResults, RESULTS_LEN};

/// The first bytes of the block.
const MAGIC: &[u8; 8] = b"BMPMOD26";
/// The version without and with the knock-out rounds.
const VERSION_RESULTS: u8 = 1;
const VERSION_HISTORY: u8 = 2;
const HEAD_LEN: usize = MAGIC.len() + 1;

/// The block a mod save ends with.
pub fn trailer(results: &DayResults, history: &CupHistory) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.push(VERSION_HISTORY);
    out.extend_from_slice(results.bytes());
    out.extend_from_slice(&history.bytes());
    out
}

/// The content of the last `len` bytes of `bytes` when they are a block of `version`.
fn block(bytes: &[u8], version: u8, len: usize) -> Option<&[u8]> {
    let block = bytes.get(bytes.len().checked_sub(HEAD_LEN + len)?..)?;
    let (head, content) = block.split_at(HEAD_LEN);
    (head[..MAGIC.len()] == MAGIC[..] && head[MAGIC.len()] == version).then_some(content)
}

/// What the save file `bytes` carries after the original format: the kept results and
/// rounds. A save of version 1 has no rounds; `None` for a save without the block (an older
/// one, or the original's) or with an unknown version of it.
pub fn from_save(bytes: &[u8]) -> Option<(DayResults, CupHistory)> {
    if let Some(content) = block(bytes, VERSION_HISTORY, RESULTS_LEN + HISTORY_LEN) {
        let (results, history) = content.split_at(RESULTS_LEN);
        return Some((
            DayResults::from_bytes(results),
            CupHistory::from_bytes(history),
        ));
    }
    let results = block(bytes, VERSION_RESULTS, RESULTS_LEN)?;
    Some((DayResults::from_bytes(results), CupHistory::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_carries_results_and_rounds_after_its_last_byte() {
        let save = vec![0x5a; 4000];
        assert_eq!(from_save(&save), None);
        assert_eq!(from_save(b"short"), None);

        let results = DayResults::from_bytes(&[3; RESULTS_LEN]);
        let history = CupHistory::from_bytes(&[7; HISTORY_LEN]);
        let mut file = save.clone();
        file.extend(trailer(&results, &history));
        assert_eq!(
            file.len(),
            save.len() + HEAD_LEN + RESULTS_LEN + HISTORY_LEN
        );
        assert_eq!(from_save(&file), Some((results.clone(), history)));

        // A save of version 1 has the results only.
        let mut old = save.clone();
        old.extend_from_slice(MAGIC);
        old.push(VERSION_RESULTS);
        old.extend_from_slice(results.bytes());
        assert_eq!(from_save(&old), Some((results, CupHistory::default())));

        // An unknown version is no block.
        let version = file.len() - RESULTS_LEN - HISTORY_LEN - 1;
        file[version] += 1;
        assert_eq!(from_save(&file), None);
    }
}
