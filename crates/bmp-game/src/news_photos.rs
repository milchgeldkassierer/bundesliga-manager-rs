//! MOD2026 (PRD R47): the newspaper photos of the mod. The original draws one of its 30
//! photos at random, so a season shows most of them twice and a lost match may show players
//! cheering. The mod adds 190 photos of matches of many clubs, old press photos and newer ones
//! (`docs/mod2026/photos/SOURCES.md`, made by `tools/newsphoto-make.py`), in the original's
//! size and greys, chooses by the result and shows a photo again only after the others. Not
//! part of the original.

use bmp_formats::vga::VgaImage;

use crate::mod2026::decode_crest;
use crate::rng::Rng;

type Photos = &'static [(u8, &'static [u8])];

/// Scenes of a match, cheering players and dejected ones, as (number, PNG bytes) by number.
const PLAY: Photos = include!(concat!(env!("OUT_DIR"), "/mod2026_photos_play.rs"));
const JOY: Photos = include!(concat!(env!("OUT_DIR"), "/mod2026_photos_joy.rs"));
const GRIEF: Photos = include!(concat!(env!("OUT_DIR"), "/mod2026_photos_grief.rs"));

/// The original's photos `PIC/200.VGA` to `229.VGA`.
const ORIGINAL: std::ops::RangeInclusive<u16> = 200..=229;
/// Those that show players cheering, and the one with dejected players.
const ORIGINAL_JOY: [u16; 2] = [205, 216];
const ORIGINAL_GRIEF: [u16; 1] = [228];
/// The mod's photo `n` has the number `OWN_BASE + n`.
const OWN_BASE: u16 = 1000;

/// In how many of 100 newspapers after a win players cheer, and after a defeat they grieve.
const JOY_PERCENT: i16 = 40;
const GRIEF_PERCENT: i16 = 25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mood {
    Play,
    Joy,
    Grief,
}

/// The numbers of the photos of a mood, the original's among them.
fn numbers(mood: Mood) -> Vec<u16> {
    let (own, original): (Photos, Vec<u16>) = match mood {
        Mood::Play => (
            PLAY,
            ORIGINAL
                .filter(|n| !ORIGINAL_JOY.contains(n) && !ORIGINAL_GRIEF.contains(n))
                .collect(),
        ),
        Mood::Joy => (JOY, ORIGINAL_JOY.to_vec()),
        Mood::Grief => (GRIEF, ORIGINAL_GRIEF.to_vec()),
    };
    let own = own.iter().map(|&(n, _)| OWN_BASE + u16::from(n));
    original.into_iter().chain(own).collect()
}

/// The photo for a match that ended with the goal difference `diff` for the manager's club;
/// `used` are the photos shown lately. `season` tells whether the season has ended in joy
/// (`Some(true)`) or grief for the club, which the photo then shows.
pub fn choose(rng: &mut Rng, used: &mut Vec<u16>, diff: i16, season: Option<bool>) -> u16 {
    let percent = rng.random_range(0, 99);
    let mood = if let Some(joy) = season {
        if joy { Mood::Joy } else { Mood::Grief }
    } else if diff > 0 && percent < JOY_PERCENT {
        Mood::Joy
    } else if diff < 0 && percent < GRIEF_PERCENT {
        Mood::Grief
    } else {
        Mood::Play
    };
    let all = numbers(mood);
    let mut fresh: Vec<u16> = all.iter().copied().filter(|n| !used.contains(n)).collect();
    if fresh.is_empty() {
        // Begin anew, but not with the photo shown last.
        let last = used.iter().rev().find(|n| all.contains(n)).copied();
        used.retain(|n| !all.contains(n));
        fresh = all.into_iter().filter(|&n| Some(n) != last).collect();
    }
    let photo = fresh[usize::from(rng.random_range(0, fresh.len() as i16 - 1) as u16)];
    used.push(photo);
    photo
}

/// The mod's own photo with the number `photo`, or `None` for one of the original's, which is
/// in the data directory. The pixels are those of the original's photos: the grey level with
/// its four bits reversed.
pub fn own_photo(photo: u16) -> Option<VgaImage> {
    let n = u8::try_from(photo.checked_sub(OWN_BASE)?).ok()?;
    let (_, png) = [PLAY, JOY, GRIEF]
        .into_iter()
        .flatten()
        .find(|(number, _)| *number == n)?;
    Some(decode_crest(png).expect("the embedded newspaper photos are indexed PNGs"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_photos_are_like_the_originals() {
        let own: Vec<u16> = [Mood::Play, Mood::Joy, Mood::Grief]
            .into_iter()
            .flat_map(numbers)
            .filter(|&n| n > OWN_BASE)
            .collect();
        let mut sorted = own.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (OWN_BASE + 1..=OWN_BASE + 190).collect::<Vec<_>>());
        for n in own {
            let photo = own_photo(n).unwrap();
            assert!(
                (60..=104).contains(&photo.width) && (60..=105).contains(&photo.height),
                "photo {n}: {}x{}",
                photo.width,
                photo.height
            );
            assert!(photo.pixels.iter().all(|&p| p < 16), "photo {n}");
        }
        assert!(
            ORIGINAL
                .chain([OWN_BASE, 2000])
                .all(|n| own_photo(n).is_none())
        );
    }

    /// `SOURCES.md` names one freely licensed photo with its author per picture.
    #[test]
    fn every_photo_has_a_free_source() {
        let sources = include_str!("../../../docs/mod2026/photos/SOURCES.md");
        let rows: Vec<Vec<&str>> = sources
            .lines()
            .filter(|l| l.starts_with("| ") && l.as_bytes()[2].is_ascii_digit())
            .map(|l| l.trim_matches('|').split(" | ").map(str::trim).collect())
            .collect();
        assert_eq!(rows.len(), PLAY.len() + JOY.len() + GRIEF.len());
        for row in rows {
            assert_eq!(row.len(), 7, "{row:?}");
            let photos = match row[1] {
                "play" => PLAY,
                "joy" => JOY,
                "grief" => GRIEF,
                mood => panic!("mood {mood}"),
            };
            let n: u8 = row[0].parse().unwrap();
            assert!(photos.iter().any(|&(number, _)| number == n), "{row:?}");
            let page = "https://commons.wikimedia.org/wiki/File:";
            assert!(row[2].starts_with(page), "{row:?}");
            let licences = [
                "CC0",
                "CC BY 2.0",
                "CC BY-SA 3.0",
                "CC BY-SA 3.0 DE",
                "CC BY-SA 4.0",
            ];
            assert!(licences.contains(&row[3]), "{row:?}");
            assert!(!row[4].is_empty(), "{row:?}");
        }
    }

    #[test]
    fn a_photo_fits_the_result_and_comes_back_only_after_the_others() {
        let moods = [Mood::Play, Mood::Joy, Mood::Grief].map(numbers);
        for (diff, percent) in [(1, [60, 40, 0]), (0, [100, 0, 0]), (-2, [75, 0, 25])] {
            let mut rng = Rng::new(7);
            let mut used = Vec::new();
            let mut shown = [const { Vec::new() }; 3];
            for _ in 0..2000 {
                let photo = choose(&mut rng, &mut used, diff, None);
                shown[moods.iter().position(|m| m.contains(&photo)).unwrap()].push(photo);
            }
            for ((shown, mood), percent) in shown.iter().zip(&moods).zip(percent) {
                assert!(shown.len().abs_diff(20 * percent) < 100, "{}", shown.len());
                assert!(shown.windows(2).all(|w| w[0] != w[1]));
                let mut first: Vec<u16> = shown.iter().take(mood.len()).copied().collect();
                first.sort_unstable();
                first.dedup();
                assert!(shown.is_empty() || first.len() == mood.len());
            }
        }
    }
}
