//! The Mod 2026 playthrough (PRD R7, #194): the scripts `tests/mod2026/playthrough_*.port.txt`,
//! `tests/mod2026/faces_2026.port.txt` (PRD R18) and `tests/mod2026/euro_2026.port.txt`
//! (PRD R19, R20) run headless on Mod 2026 data built from `BMP_DATA`, and their key screenshots
//! must equal the port-vs-port golden frames in `tests/mod2026/golden/` pixel for pixel. The
//! scripts `tests/mod2026/edition_*.port.txt` (PRD R25) run on `BMP_DATA` itself: the choice
//! between the games builds the mod data. Needs `BMP_DATA`.
//!
//! Regenerate the goldens after an intended change of these screens and review them before
//! committing: `BMP_PLAYTHROUGH_GOLDEN_WRITE=1 cargo test -p bmp --test mod2026_playthrough`.

use std::path::{Path, PathBuf};
use std::process::Command;

use bmp_formats::savegame::SaveGame;
use bmp_game::ledger::{Kind, Text};
use bmp_game::state::{GameState, NO_OWNER};

/// The seeds of the scripts' `# seed:` and `# seed2:` lines.
const SEEDS: [&str; 2] = ["45817", "45841"];

fn repo_file(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// A fresh directory below the system temp directory.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "bmp-mod2026-playthrough-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A finished run of a playthrough script: the mod data directory it played in and its
/// screenshots. Both are removed on drop.
struct Run {
    data: PathBuf,
    shots: PathBuf,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.data);
        let _ = std::fs::remove_dir_all(&self.shots);
    }
}

/// Builds the Mod 2026 data from `original` into a temp directory and runs the script
/// `tests/mod2026/<script>.port.txt` headless on it; asserts that `bmp` exits 0.
fn play(original: &Path, script: &str) -> Run {
    play_in(original, script, "de", script)
}

/// [`play`] in the language `lang` (`--lang`), in directories named after `name`: two
/// tests that play the same script run side by side.
fn play_in(original: &Path, script: &str, lang: &str, name: &str) -> Run {
    let run = Run {
        data: temp_dir(&format!("{name}-data")),
        shots: temp_dir(&format!("{name}-shots")),
    };
    bmp_game::mod2026::build(original, &run.data).unwrap();
    std::fs::create_dir_all(&run.shots).unwrap();
    let script_path = repo_file(&format!("tests/mod2026/{script}.port.txt"));
    let output = Command::new(env!("CARGO_BIN_EXE_bmp"))
        .args(["--lang", lang])
        .arg("--data")
        .arg(&run.data)
        .arg("run")
        .arg("--script")
        .arg(&script_path)
        .arg("--shots")
        .arg(&run.shots)
        .args(["--time", SEEDS[0], "--time2", SEEDS[1]])
        .env_remove("BMP_LANG")
        .env_remove("BMP_LANG_CHOICE")
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{script} ({lang}): {}",
        String::from_utf8_lossy(&output.stderr)
    );
    run
}

/// A program without the folder `HD` beside it, or with a damaged one, plays in the original
/// look (PRD R49). `BMP_HD_SHOTS` switches the display layer on as in a window.
#[test]
fn a_missing_or_damaged_hd_folder_leaves_the_original_look() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let run = Run {
        data: temp_dir("no-hd-data"),
        shots: temp_dir("no-hd-shots"),
    };
    bmp_game::mod2026::build(&original, &run.data).unwrap();
    let program = run.shots.join("bmp");
    std::fs::create_dir_all(&run.shots).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_bmp"), &program).unwrap();
    for damaged in [false, true] {
        if damaged {
            std::fs::create_dir(run.shots.join("HD")).unwrap();
        }
        let output = Command::new(&program)
            .env("BMP_HD_SHOTS", "3")
            .arg("--data")
            .arg(&run.data)
            .args(["run", "--nosound", "--script"])
            .arg(repo_file("tests/hd/Team.txt"))
            .arg("--shots")
            .arg(&run.shots)
            .args(["--time", SEEDS[0], "--time2", SEEDS[1]])
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{errors}");
        assert_eq!(errors.contains("HD/"), damaged, "{errors}");
    }
}

/// A list that turns its page keeps the shading of the blue panel in the HD view (PRD R49):
/// the screen wipes the list with the panel's colour, which once left a plain, darker area.
#[test]
fn the_hd_panel_keeps_its_shading_when_a_list_turns_its_page() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let run = Run {
        data: temp_dir("hd-page-data"),
        shots: temp_dir("hd-page-shots"),
    };
    bmp_game::mod2026::build(&original, &run.data).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_bmp"))
        .env("BMP_HD_SHOTS", "3")
        .arg("--data")
        .arg(&run.data)
        .args(["run", "--nosound", "--script"])
        .arg(repo_file("tests/hd/Pokal.txt"))
        .arg("--shots")
        .arg(&run.shots)
        .args(["--time", SEEDS[0], "--time2", SEEDS[1]])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{errors}");
    let (width, _, first) = read_png(&run.shots.join("Pokal-Modern-hd.png"));
    let (_, _, second) = read_png(&run.shots.join("Pokal-Seite-2-hd.png"));
    assert_ne!(first, second, "the arrow turns the page");
    // A pixel of the 320x240 picture in the picture three times its size.
    let at = |pixels: &[u8], x: usize, y: usize| {
        let i = (3 * y * width as usize + 3 * x) * 3;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    // Beside the lists, near the top and the bottom of the panel.
    for (x, y) in [(10, 30), (10, 160), (300, 160)] {
        assert_eq!(at(&first, x, y), at(&second, x, y), "({x}, {y})");
    }
    assert_ne!(
        at(&second, 10, 30),
        at(&second, 10, 160),
        "the panel is shaded"
    );
}

/// Two players who swap their places on the tactics board show each other's number in the HD
/// view (PRD R49). Once the badge drawn over the other one kept the old number and its ring,
/// so that a later move put the same number on the pitch twice.
#[test]
fn the_hd_board_swaps_the_numbers_of_two_players() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let run = Run {
        data: temp_dir("hd-swap-data"),
        shots: temp_dir("hd-swap-shots"),
    };
    bmp_game::mod2026::build(&original, &run.data).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_bmp"))
        .env("BMP_HD_SHOTS", "3")
        .arg("--data")
        .arg(&run.data)
        .args(["run", "--nosound", "--script"])
        .arg(repo_file("tests/hd/Aufstellung.txt"))
        .arg("--shots")
        .arg(&run.shots)
        .args(["--time", SEEDS[0], "--time2", SEEDS[1]])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{errors}");
    let (width, _, before) = read_png(&run.shots.join("Aufstellung-Modern-hd.png"));
    let (_, _, after) = read_png(&run.shots.join("Aufstellung-Tausch-hd.png"));
    // The number in the middle of the badge in board cell (`col`, row 0): 7 by 5 pixels of
    // the 320x240 picture, three times that in the HD picture. The grass does not show there.
    let number = |pixels: &[u8], col: usize| -> Vec<u8> {
        let (x, y) = (3 * (0xc2 + 16 * col + 3), 3 * (0x63 + 4));
        (y..y + 15)
            .flat_map(|row| {
                let start = (row * width as usize + x) * 3;
                pixels[start..start + 21 * 3].to_vec()
            })
            .collect()
    };
    // The forwards stand in the columns 2 and 4.
    assert!(number(&before, 2) != number(&before, 4), "two numbers");
    assert!(number(&after, 2) == number(&before, 4), "the left badge");
    assert!(number(&after, 4) == number(&before, 2), "the right badge");
}

/// The pointer on a player of the transfer market shows his overall strength in the box below
/// the list, and the box is empty again when the pointer has left the list (PRD R54).
#[test]
fn the_transfer_market_shows_the_overall_strength_under_the_pointer() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let run = Run {
        data: temp_dir("strength-data"),
        shots: temp_dir("strength-shots"),
    };
    bmp_game::mod2026::build(&original, &run.data).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_bmp"))
        .env("BMP_HD_SHOTS", "3")
        .env_remove("BMP_LANG")
        .arg("--data")
        .arg(&run.data)
        .args(["run", "--nosound", "--script"])
        .arg(repo_file("tests/hd/Transfer.txt"))
        .arg("--shots")
        .arg(&run.shots)
        .args(["--time", SEEDS[0], "--time2", SEEDS[1]])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{errors}");
    // The box below the market list in the 320x240 picture.
    let the_box = |shot: &str| -> Vec<u8> {
        let (width, _, pixels) = read_png(&run.shots.join(shot));
        (0x84..=0x9b)
            .flat_map(|y| {
                let start = (y * width as usize + 0xa3) * 3;
                pixels[start..start + (0x13a - 0xa3 + 1) * 3].to_vec()
            })
            .collect()
    };
    let empty = the_box("Transfer-Modern.png");
    assert!(empty.chunks(3).all(|p| p == &empty[..3]), "an empty box");
    assert!(the_box("Transfer-Staerke.png") != empty, "the strength");
    assert!(the_box("Transfer-Ohne.png") == empty, "empty again");
}

/// Runs the script `tests/mod2026/<script>.port.txt` headless on the original's data
/// `original` with the choice between the games (`bmp run --select`, PRD R25) when `select`
/// is set; `Run::data` is the mod data directory the choice may build, which does not exist
/// before. Asserts that `bmp` exits 0.
fn play_original(original: &Path, script: &str, select: bool) -> Run {
    let run = Run {
        data: temp_dir(&format!("{script}-data")),
        shots: temp_dir(&format!("{script}-shots")),
    };
    let script_path = repo_file(&format!("tests/mod2026/{script}.port.txt"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_bmp"));
    command.arg("--data").arg(original).arg("run");
    if select {
        command.arg("--select").arg("--mod-data").arg(&run.data);
    }
    let output = command
        .arg("--script")
        .arg(&script_path)
        .arg("--shots")
        .arg(&run.shots)
        .args(["--time", SEEDS[0], "--time2", SEEDS[1]])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{script}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    run
}

/// The size and RGB pixels of a PNG written by `bmp run --shots`.
fn read_png(path: &Path) -> (u32, u32, Vec<u8>) {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).unwrap();
    pixels.truncate(info.buffer_size());
    (info.width, info.height, pixels)
}

/// The shots of the choice between the games: it names the program's version, which changes
/// with every release.
const VERSION_SHOTS: [&str; 2] = ["e01-edition", "e02-edition-mod"];

/// Blackens the version in the lower right corner of a 320x240 picture.
fn clear_version(width: usize, pixels: &mut [u8]) {
    for row in pixels.chunks_exact_mut(3 * width).skip(228) {
        row[3 * 268..].fill(0);
    }
}

/// Compares each screenshot `shot` of `run` with its golden `tests/mod2026/golden/<golden>.png`,
/// or writes the goldens when `BMP_PLAYTHROUGH_GOLDEN_WRITE` is set.
fn assert_goldens(run: &Run, shots: &[(&str, &str)]) {
    let write = std::env::var_os("BMP_PLAYTHROUGH_GOLDEN_WRITE").is_some();
    let mut differing = Vec::new();
    for (shot, golden) in shots {
        let actual = run.shots.join(format!("{shot}.png"));
        let golden = repo_file(&format!("tests/mod2026/golden/{golden}.png"));
        if write {
            std::fs::copy(&actual, &golden).unwrap();
            continue;
        }
        let (w, h, mut want) = read_png(&golden);
        let (aw, ah, mut got) = read_png(&actual);
        if VERSION_SHOTS.contains(shot) {
            for (width, pixels) in [(w, &mut want), (aw, &mut got)] {
                clear_version(width as usize, pixels);
            }
        }
        if (w, h) != (aw, ah) {
            differing.push(format!("{shot}: {aw}x{ah} instead of {w}x{h}"));
        } else if got != want {
            let pixels = got
                .chunks(3)
                .zip(want.chunks(3))
                .filter(|(a, b)| a != b)
                .count();
            differing.push(format!("{shot}: {pixels} pixels differ"));
        }
    }
    assert!(differing.is_empty(), "{differing:#?}");
}

/// The clubs of each league tier's table: the longest prefix of `league_teams[tier]` whose clubs
/// hold the table positions 0, 1, 2, ... in order.
fn tier_tables(state: &GameState) -> [Vec<u8>; 3] {
    state.league_teams.map(|teams| {
        teams
            .iter()
            .enumerate()
            .take_while(|&(i, &team)| {
                state
                    .team_tables
                    .get(usize::from(team))
                    .is_some_and(|t| usize::from(t.table_position) == i)
            })
            .map(|(_, &team)| team)
            .collect()
    })
}

/// A language changes the words and nothing else: run A played in the draft languages ends
/// in the game the German run ends in, number for number. Only the mails differ, which a
/// save keeps as they were written. (The newspaper's report draws random numbers until its
/// page is full; it is written in German in every language for that reason.)
#[test]
fn a_language_changes_no_number_of_the_game() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let game = |lang: &str| {
        let run = play_in(
            &original,
            "playthrough_endless",
            lang,
            &format!("language-{lang}"),
        );
        let bytes = std::fs::read(run.data.join("PLAYTHRU.MAN")).unwrap();
        let mut state = GameState::from_savegame(&SaveGame::parse(&bytes).unwrap()).unwrap();
        let mails = std::mem::take(&mut state.messages);
        let kept = bmp_game::mod_save::from_save(&bytes).expect("a mod save");
        (state, kept, mails)
    };
    let (state, kept, mails) = game("de");
    let count = |mails: &[Vec<_>]| mails.iter().map(Vec::len).collect::<Vec<_>>();
    for lang in ["it", "en"] {
        let (other, other_kept, other_mails) = game(lang);
        assert!(other == state, "{lang}: the game's state differs");
        assert!(other_kept == kept, "{lang}: what the mod keeps differs");
        assert_eq!(count(&other_mails), count(&mails), "{lang}: mails");
        assert!(other_mails != mails, "{lang}: the mails are not translated");
    }
}

/// Run A: a new endless game through match day 1 and the whole season 2026/27 to the first
/// office of 2027/28, where the script saves the game.
#[test]
fn endless_game_plays_the_season_to_its_end() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let run = play(&original, "playthrough_endless");
    assert_goldens(
        &run,
        &[
            "a01-office",
            "a02-table-bundesliga",
            "a03-table-2-bundesliga",
            "a04-table-3-liga",
            "a08-play-off-1",
            "a09-play-off-2",
            "a11-season-end",
            "a12-office-2027",
        ]
        .map(|shot| (shot, shot)),
    );
    let save = SaveGame::parse(&std::fs::read(run.data.join("PLAYTHRU.MAN")).unwrap()).unwrap();
    let state = GameState::from_savegame(&save).unwrap();
    let tables = tier_tables(&state);
    assert_eq!(tables.each_ref().map(Vec::len), [18, 18, 20]);
    let mut clubs = tables.concat();
    clubs.sort_unstable();
    assert_eq!(
        clubs,
        (0..56).collect::<Vec<u8>>(),
        "every league club in one table"
    );
    // 29 July 2027 (`month` is 0-based): the first day of season 2027/28.
    assert_eq!((state.day_of_month, state.month, state.year), (29, 6, 2027));
    // PRD R17: the pool players stay in their leagues. The original's season end spreads them
    // by the manager's league (the 3. Liga here) and leaves the Bundesliga about four.
    let pool_players = |tier: usize| {
        state.players[1..]
            .iter()
            .filter(|p| p.owner_manager == NO_OWNER && tables[tier].contains(&p.team))
            .count()
    };
    let in_tiers = [0, 1, 2].map(pool_players);
    assert!(in_tiers[0] >= 15 && in_tiers[1] >= 15, "{in_tiers:?}");
    // PRD R52: the account book knows of every euro of the season. The game told it of each
    // change of the balance, so nothing had to be booked as unexplained, and the season's
    // bookings lead from the 1.5 million of the start to the balance of the save.
    let bytes = std::fs::read(run.data.join("PLAYTHRU.MAN")).unwrap();
    let ledger = bmp_game::mod_save::from_save(&bytes)
        .and_then(|kept| kept.ledger)
        .expect("the save carries the account books");
    assert_eq!(
        ledger.unexplained, 0,
        "a change of the balance without a booking"
    );
    let book = ledger.of(0);
    assert_eq!(book.balance(), state.managers[0].balance);
    let past = book.previous.as_ref().expect("the season before is kept");
    assert_eq!(past.opening, 1_500_000);
    let kinds = |kind: Kind| {
        past.sums
            .iter()
            .map(|month| month[kind as usize])
            .sum::<i32>()
    };
    let season: i32 = Kind::ALL.into_iter().map(kinds).sum();
    assert_eq!(past.opening + season, book.opening);
    // Twelve months of wages and of the stadium, gate money in the months with home matches.
    for month in &past.sums {
        assert!(month[Kind::Wages as usize] < 0 && month[Kind::Stadium as usize] < 0);
    }
    assert!(kinds(Kind::Gate) > 1_000_000 && kinds(Kind::Sponsors) > 0);
    // Relegated from the 3. Liga, the manager started again with 500.000 euros in the last
    // month: that difference is the only other booking of the season.
    assert!(
        past.sums[..11]
            .iter()
            .all(|month| month[Kind::Other as usize] == 0)
    );
    assert!(past.sums[11][Kind::Other as usize] > 0);
}

/// PRD R52: the manager builds, borrows, books a training camp and buys a player, plays
/// on into the winter and reads the finances; the account book of the save knows of every
/// one of his bookings and of nothing it could not explain.
#[test]
fn the_account_book_shows_what_the_manager_did() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let run = play(&original, "finances");
    assert_goldens(
        &run,
        &[
            "f01-info-menu",
            "f02-season",
            "f03-month",
            "f04-statement",
            "f05-statement-season",
            "f06-statement-last-page",
            "f07-statement-kind",
            "f08-office",
        ]
        .map(|shot| (shot, shot)),
    );
    let bytes = std::fs::read(run.data.join("FINANZEN.MAN")).unwrap();
    // A save from the middle of the mod's European cups reads only under the mod's league
    // structure (this thread's own choice).
    bmp_game::league_layout::set_layout(&bmp_game::league_layout::MOD2026);
    let state = GameState::from_savegame(&SaveGame::parse(&bytes).unwrap()).unwrap();
    let ledger = bmp_game::mod_save::from_save(&bytes)
        .and_then(|kept| kept.ledger)
        .expect("the save carries the account books");
    assert_eq!(
        ledger.unexplained, 0,
        "a change of the balance without a booking"
    );
    let book = ledger.of(0);
    assert_eq!((book.opening, book.started), (1_500_000, 0));
    assert_eq!(book.balance(), state.managers[0].balance);
    assert!(
        book.previous.is_none(),
        "the first season has none before it"
    );
    // The first day's own bookings in their order, then the loan's way back to the bank.
    let own: Vec<(Text, i32)> = book
        .entries
        .iter()
        .take_while(|e| e.day == 0)
        .map(|e| (e.text, e.amount))
        .collect();
    assert_eq!(
        own,
        [
            (Text::Building, -150_000),
            (Text::LoanTaken, 300_000),
            (Text::TrainingCamp, -200_000),
            (Text::PlayerBought, -800_000),
        ]
    );
    let of = |text: Text| book.entries.iter().filter(move |e| e.text == text);
    assert_eq!(of(Text::Unexplained).count(), 0);
    assert_eq!(
        of(Text::LoanRepaid).map(|e| e.amount).sum::<i32>(),
        -300_000
    );
    assert!(of(Text::LoanInterest).count() + of(Text::LoanInterestMonth).count() > 0);
    // Every month that ended has its wages, and the overdraft cost interest.
    let sums = book.sums();
    let months = bmp_game::ledger::period(u16::try_from(state.day_counter).unwrap());
    assert!(months >= 4, "the run stops in the winter");
    assert!(sums[..months].iter().all(|m| m[Kind::Wages as usize] < 0));
    assert!(of(Text::Overdraft).count() > 0);
    let loans: i32 = sums.iter().map(|m| m[Kind::Credit as usize]).sum();
    assert_eq!(loans, 0, "borrowed and paid back");
}

/// Run B: a new one-year game, whose manager starts in the Bundesliga, through match day 1.
#[test]
fn one_year_game_plays_match_day_1_in_the_bundesliga() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let run = play(&original, "playthrough_one_year");
    // The office does not show the league, so run B's office is run A's frame.
    assert_goldens(
        &run,
        &[
            ("b01-office", "a01-office"),
            ("b02-table-bundesliga", "b02-table-bundesliga"),
        ],
    );
}

/// Run C (PRD R18): the start menu gives two slots faces of the mod's portrait sheet; the
/// office shows the manager's, and the save keeps the face numbers.
#[test]
fn start_menu_chooses_the_managers_faces() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let run = play(&original, "faces_2026");
    assert_goldens(&run, &["c01-faces", "c02-office"].map(|shot| (shot, shot)));
    let save = SaveGame::parse(&std::fs::read(run.data.join("FACES.MAN")).unwrap()).unwrap();
    let state = GameState::from_savegame(&save).unwrap();
    let faces: Vec<u8> = state.managers.iter().take(4).map(|m| m.slot).collect();
    assert_eq!(faces, [6, 5, 3, 4]);
}

/// Run D (PRD R19 to R22): the first match days of the European cups' league phase of a new
/// game hold the German clubs of 2026/27: four in the Champions League, one in the Conference
/// League and two in the Europa League. The list's arrow shows the second match day; the
/// Champions League's table has 36 clubs on two pages, in their pots before the first match
/// day. The cup submenu has the button of the five-year ranking of the countries (two pages),
/// the Info submenu the one of the league statistics.
#[test]
fn new_game_draws_the_european_cups_of_2026() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let run = play(&original, "euro_2026");
    assert_goldens(
        &run,
        &[
            "d01-champions-league",
            "d02-conference-league",
            "d03-europa-league",
            "d04-champions-league-table",
            "d05-champions-league-table-2",
            "d06-champions-league-day-2",
            "d07-five-year-ranking",
            "d08-five-year-ranking-2",
            "d09-cup-menu",
            "d10-info-menu",
        ]
        .map(|shot| (shot, shot)),
    );
}

/// Run E (PRD R25): the start on the original's data asks which game to play. The tile of
/// Mod 2026 answers the pointer; a click on it builds the mod data into the directory of
/// `--mod-data` and plays it, so the start menu shows the clubs of 2026.
#[test]
fn start_offers_the_original_and_mod_2026() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let run = play_original(&original, "edition_2026", true);
    assert_goldens(
        &run,
        &["e01-edition", "e02-edition-mod", "e03-start-menu"].map(|shot| (shot, shot)),
    );
    assert!(bmp_game::mod2026::is_active(&run.data));
    assert!(run.data.join("MOD2026.VER").is_file());
}

/// Run F (PRD R25): the tile of the original plays the original's data as a run without
/// the choice does, and builds no mod data.
#[test]
fn the_original_tile_plays_the_original() {
    let Some(original) = bmp_formats::data_dir() else {
        eprintln!("skipped: BMP_DATA is not set");
        return;
    };
    let chosen = play_original(&original, "edition_original", true);
    let plain = play_original(&original, "edition_none", false);
    let shot = "f01-start-menu.png";
    assert_eq!(
        read_png(&chosen.shots.join(shot)),
        read_png(&plain.shots.join(shot))
    );
    assert!(!chosen.data.exists());
    assert!(!bmp_game::mod2026::is_active(&original));
}
