//! Screen flow of BMMAIN.EXE, ported as blocking code on top of [`Host`].
//! Spec: `docs/re/logic/flow.md`.

pub mod archive_screens;
pub mod contract;
pub mod credits;
pub mod cup_screens;
pub mod disk;
mod graphics;
mod home;
pub mod edition;
pub mod fatal;
pub mod finance_screens;
pub mod goal_scene;
mod scene_pool;
pub mod league_stats;
pub mod live_match;
pub mod load_game;
pub mod messages;
pub mod negotiation;
pub mod newspaper;
pub mod office;
pub mod scorers;
pub mod season;
pub mod season_end;
pub mod season_events;
pub mod squad_screen;
pub mod stadium;
pub mod start_menu;
pub mod stats_screens;
pub mod tables;
mod title_scene;
pub mod training;
pub mod transfer_screen;
pub mod widgets;

use bmp_formats::mana::ManaDat;
use bmp_formats::vga;
use bmp_game::league_layout::{ORIGINAL, set_layout};
use bmp_game::newgame::{self, CupDraws};
use bmp_game::rng::Rng;
use bmp_game::runtime::Runtime;
use bmp_game::state::{GERMAN_CLUBS, GameState};

pub(crate) use bmp_game::mod2026::currency;
pub use bmp_game::runtime::SEASON_START_DAY;

use crate::host::{Host, LEFT_DOWN, Run};

/// `DS:224e/2250`: game option long A (1 in the shipped data; 4 selects the
/// English variant: ordinal suffixes, bench of 13).
pub const GAME_OPTION_A: i32 = 1;
/// `DS:2252/2254`: game option long B (1 in the shipped data; 3 selects the
/// French ordinal suffixes).
pub const GAME_OPTION_B: i32 = 1;

/// Game globals that live outside the save game.
pub struct Session {
    pub rng: Rng,
    /// The non-saved logic globals.
    pub rt: Runtime,
    /// `DS:05ac`: the copy protection counts as passed (initial data value 1).
    pub copy_protection_ok: bool,
    /// `DS:05d4`: automatic play ("Spiele automatisch") ends every turn at once.
    pub auto_play: bool,
    pub saves: load_game::SaveSession,
    /// `DS:0044/0046`: position and width of the status-line text.
    pub status_line: stadium::StatusLine,
    /// `DS:05ad`: set after a save from the menu; blocks saving again and
    /// ending the turn with a click (cleared by the settings cheat `d`).
    pub save_disabled: bool,
    /// `DS:05f5`: set by the settings cheat `p` (meaning not traced).
    pub cheat_05f5: bool,
    /// `DS:0668`: the tag written into new high-score entries (+0x36); 0 in
    /// the data image.
    /// TODO(re): its writer is not traced.
    pub highscore_tag: i32,
    /// `DS:5258`: weekly training-camp prices; scaled once per program run
    /// by the first visit of the camp screen.
    pub camp_prices: [i32; 8],
    /// `FAR:4bd8`: the author of the last goal scene read (`tore_scene_play` 24a4:05ec), shown
    /// by a right click in the live match; empty until the first scene of the program run.
    pub goal_scene_author: Vec<u8>,
    /// MOD2026 (PRD R35): the game day ([`GameState::day_counter`]) of the last office turn
    /// that looked at the daily autosave; `None` until the first office turn after the
    /// program start or a load, so that a game just started or loaded does not overwrite
    /// `AUTOSAVE.MAN` at once.
    pub autosave_day: Option<i32>,
    /// MOD2026 (PRD R38): the chances this session has shown as a scene; part of the seed
    /// of the next made scene.
    pub scene_count: u32,
    scene_pool: scene_pool::Pool,
    /// MOD2026 (PRD R38): the kinds of the last made scenes, so that none comes again at once.
    pub recent_kinds: bmp_game::scene_gen::RecentKinds,
}

impl Session {
    pub fn new(rng: Rng) -> Self {
        Self {
            rng,
            rt: Runtime::default(),
            copy_protection_ok: true,
            auto_play: false,
            saves: load_game::SaveSession::default(),
            status_line: stadium::StatusLine::default(),
            save_disabled: false,
            cheat_05f5: false,
            highscore_tag: 0,
            camp_prices: training::CAMP_BASE_PRICES,
            goal_scene_author: Vec::new(),
            autosave_day: None,
            scene_count: 0,
            scene_pool: scene_pool::Pool::default(),
            recent_kinds: bmp_game::scene_gen::RecentKinds::default(),
        }
    }
}

/// How [`run`] ended.
#[derive(Debug)]
pub enum Exit {
    /// The last season of the game is over.
    GameOver,
    /// `fatal_error_exit` showed its error screen; the program ends with `exit(0)` like the
    /// original.
    Fatal,
}

/// `time(NULL)`: the seconds since the epoch, the source of both RNG seeds.
pub fn time_now() -> i32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i32)
}

/// The MANA.DAT of the game data.
fn load_mana(host: &Host) -> Result<ManaDat, String> {
    if let Some(mana) = crate::package::mana() {
        return Ok(mana);
    }
    let path = host.data.join("MANA.DAT");
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    ManaDat::parse(&bytes).map_err(|e| e.to_string())
}

/// Shows the blue marble background: decoded once from `PIC\22.CP` and cached in
/// VRAM page 2, later restored from there. The screen stays faded out.
///
/// Origin: BMMAIN.EXE 18bc:3b92 (office_show_cached_background)
pub fn office_show_cached_background(host: &mut Host) -> Run<()> {
    host.screen_fade(0)?;
    host.g.mouse_pointer_hide(0);
    if !host.office_bg_cached {
        // The file is part of the game data; a failure here is fatal in the original.
        host.screen_picture(22)?;
        host.g.vga_copy_page(0, 0x9600);
        host.office_bg_cached = true;
    } else {
        host.g.vga_copy_page(0x9600, 0);
    }
    host.g.mouse_pointer_show();
    Ok(())
}

/// Upper-cases ASCII letters and the umlauts ä, ö, ü (CP437 0x84, 0x94, 0x81).
///
/// Origin: BMMAIN.EXE 4091:105d (text_to_upper_de)
pub fn text_to_upper_de(text: &[u8]) -> Vec<u8> {
    text.iter()
        .map(|&c| match c {
            b'a'..=b'z' => c - 0x20,
            0x81 => 0x9a,
            0x84 => 0x8e,
            0x94 => 0x99,
            // Languages: the letters drawn for other languages have capitals too; the
            // German game never writes them and draws their codes as blanks.
            _ if bmp_i18n::translated() => bmp_formats::font::accent_upper(c),
            _ => c,
        })
        .collect()
}

/// [`append_ordinal_suffix`] where the game's text may be in another language
/// (`docs/i18n/PLAN.md`): `mark` is the German full stop as the language layer gives it
/// back, `text!("ordinal", b".")`. While it is the full stop the game writes what its
/// edition writes; a language's own mark replaces it (`th` stands for the English marks,
/// `e` for the French ones, anything else is written as it is).
pub fn append_ordinal(buf: &mut Vec<u8>, n: u8, mark: &'static [u8]) {
    if mark == b"." {
        append_ordinal_suffix(buf, n, GAME_OPTION_A, GAME_OPTION_B);
    } else {
        buf.extend_from_slice(bmp_i18n::ordinal_mark(n, mark));
    }
}

/// The unit after a count, e.g. `" JAHR"` with the plural ending `"E"` the original
/// joins when `plural` holds. `shown` is the unit as the language layer gives it back
/// (`text!(UNIT)`): a translation is written with both forms (`" ANNO| ANNI"`) and takes
/// one of them, or stands as it is when it has only one; the ending belongs to German.
pub fn counted(
    german: &'static [u8],
    shown: &'static [u8],
    ending: &[u8],
    plural: bool,
) -> Vec<u8> {
    if std::ptr::eq(german, shown) {
        let mut text = german.to_vec();
        if plural {
            text.extend_from_slice(ending);
        }
        text
    } else {
        bmp_i18n::count_form(shown, if plural { 2 } else { 1 }).to_vec()
    }
}

/// Appends the ordinal suffix of `n` for the language selected by the game
/// options: `"st"/"nd"/"rd"/"th"` (option A = 4), `"re"/"e"` (option B = 3) or `"."`.
///
/// Origin: BMMAIN.EXE 1310:1fe7 (append_ordinal_suffix)
pub fn append_ordinal_suffix(buf: &mut Vec<u8>, n: u8, option_a: i32, option_b: i32) {
    let n = n as i8;
    let rem = n % 10;
    let suffix: &[u8] = if option_a == 4 {
        if rem < 4 && rem != 0 && !(10..=20).contains(&n) {
            [b"".as_slice(), b"st", b"nd", b"rd"][rem as usize]
        } else {
            b"th"
        }
    } else if option_b == 3 {
        if rem == 1 { b"re" } else { b"e" }
    } else {
        b"."
    };
    buf.extend_from_slice(suffix);
}

/// Pictures `main` keeps loaded for the whole game.
pub(crate) fn load_main_pictures(host: &mut Host) -> Result<(), String> {
    for i in 0..2u16 {
        let frame = host.load_picture(0x18 + i)?;
        host.ui.frames[i as usize] = Some(frame);
    }
    Ok(())
}

/// `main`: title picture, club selection, then the season loop of a new or a loaded
/// game. `time` is the first seed's `time()`; `time2` the second one's, read
/// once the start menu has set up a new game (`None`: the clock at that moment).
/// A fatal error anywhere on the way ends in [`fatal::fatal_error_exit`] with the session
/// and the game state as far as they exist.
///
/// Origin: BMMAIN.EXE 18bc:0418 (main)
pub fn run(host: &mut Host, time: i32, time2: Option<i32>) -> Result<Run<Exit>, String> {
    let mut session = None;
    let mut state = None;
    let code = match run_main(host, time, time2, &mut session, &mut state) {
        Ok(Ok(exit)) => return Ok(Ok(exit)),
        Ok(Err(q)) => match host.fatal.take() {
            Some(code) => code,
            None => return Ok(Err(q)),
        },
        // A failure without a traced code (e.g. an unreadable MANA.DAT) counts as a
        // missing file; picture failures have printed their message already.
        Err(e) => host.fatal.take().unwrap_or_else(|| {
            eprintln!("{e}");
            fatal::DISK_ERROR
        }),
    };
    Ok(fatal::fatal_error_exit(host, session.as_mut(), state.as_mut(), code).map(|()| Exit::Fatal))
}

/// The body of [`run`]; `session_slot` and `state_slot` receive the session and the game
/// state as soon as they exist, for the crash save of `fatal_error_exit`.
fn run_main(
    host: &mut Host,
    time: i32,
    time2: Option<i32>,
    session_slot: &mut Option<Session>,
    state_slot: &mut Option<GameState>,
) -> Result<Run<Exit>, String> {
    // MOD2026: the league structure of the mod data, selected before any game state exists.
    set_layout(if host.mod2026 {
        bmp_game::mod2026::package_layout()
    } else {
        &ORIGINAL
    });
    host.load_palette_slots()?;
    let _ = host.screen_fade(0);
    // Sound Blaster present and sound not disabled: start the title tune.
    let music = host.music_start()?;
    host.load_screen_picture(47)?;
    host.g.palette_load_slot(2, 0x100);
    host.g.mouse_pointer_show();
    if host.screen_fade(1).is_err() {
        return Ok(Err(crate::host::Quit));
    }
    // The title stays until the tune ends or the player clicks. Without music the
    // only pause is the `delay_ticks(150)` below.
    if music {
        while host.music_poll_status() != 0 {
            match host.input_poll_mouse() {
                Err(q) => return Ok(Err(q)),
                Ok(LEFT_DOWN) => host.music_stop(),
                Ok(_) => {}
            }
        }
    }
    host.voice_init()?;
    let mut mana = load_mana(host)?;
    let session = session_slot.insert(Session::new(Rng::default()));
    // The European draws before the start menu show no screen.
    let world = state_slot.insert(newgame::startup(
        &mana,
        &mut session.rt,
        &mut session.rng,
        time,
        &mut CupDraws(|_: u8| false),
    ));
    load_main_pictures(host)?;
    let pics = start_menu::Pictures::load(host)?;
    // The 32x23 picture of icon code 0x23, cut from the icon sheet.
    let (icon_w, icon_h) = vga::ICON_SIZE;
    let icon_alt = host.blank_bitmap(icon_w, icon_h, 0);
    let icons = host.load_picture(vga::ICON_SHEET.into())?;
    host.g
        .blit_bitmap(icons, 0xa5, 0x78, icon_alt, 0, 0, icon_w, icon_h);
    host.ui.icons = Some(icons);
    host.ui.icon_alt = Some(icon_alt);
    if let Err(q) = host.delay_ticks(150) {
        return Ok(Err(q));
    }
    let outcome = match start_menu::start_menu_new_or_load(
        host,
        &pics,
        world.clubs[..GERMAN_CLUBS].to_vec(),
        session,
        &mut |session| {
            set_layout(bmp_game::mod2026::package_layout());
            mana = crate::package::mana().expect("activated package");
            *session = Session::new(Rng::default());
            *world = newgame::startup(&mana, &mut session.rt, &mut session.rng, time,
                &mut CupDraws(|_: u8| false));
            world.clubs[..GERMAN_CLUBS].to_vec()
        },
    )? {
        Ok(o) => o,
        Err(q) => return Ok(Err(q)),
    };
    let resume = match outcome {
        start_menu::Outcome::NewGame(choices) => {
            // `bitmap_free(FAR:57d4)`: the icon sheet, reloaded by `office_load_bitmaps(2)`.
            if let Some(icons) = host.ui.icons.take() {
                host.g.free(icons);
            }
            let time2 = time2.unwrap_or_else(time_now);
            // The draw screens borrow the session; the logic holds its generator and runtime.
            let mut rt = std::mem::take(&mut session.rt);
            let mut rng = std::mem::take(&mut session.rng);
            let mut draws = CupDraws(cup_screens::DrawScreens::new(host, session));
            newgame::new_game(world, &mut rt, &mut rng, &mana, &choices, time2, &mut draws);
            let quit = draws.0.quit.take();
            session.rt = rt;
            session.rng = rng;
            // MOD2026 (PRD R52): the account books open with the balances of the first day.
            if session.rt.mod2026 {
                session.rt.ledger.borrow_mut().settle(world);
            }
            if let Some(q) = quit {
                return Ok(Err(q));
            }
            false
        }
        start_menu::Outcome::LoadGame(loaded) => {
            *world = *loaded;
            true
        }
    };
    let state = world;
    crate::settings::load(state,&mut session.rt.switches);
    host.sync_options(state);
    let bitmaps = office::OfficeBitmaps::load(host, if resume { 1 } else { 2 })?;
    // TODO(#7): tore_scene_open 24a4:0419 opens TORE\ANZAHL for the goal scenes.
    Ok(season::season_main_loop(
        host, session, &pics, &bitmaps, state, resume,
    ))
}

/// Test support: a [`Gfx`](crate::gfx::Gfx) with the glyph fonts of `BMP_DATA` and the mod's
/// euro glyphs, or `None` without `BMP_DATA`.
#[cfg(test)]
pub(crate) fn euro_gfx() -> Option<crate::gfx::Gfx> {
    let set = bmp_formats::font::FontSet::load(&bmp_formats::data_dir()?).expect("fonts");
    let mut g = crate::gfx::Gfx::new();
    g.set_fonts(&set);
    g.set_euro_glyphs();
    Some(g)
}

/// Test support: every `(mod, v1.0.0)` text pair is narrower with the mod than without, in
/// each glyph font (skipped without `BMP_DATA`).
#[cfg(test)]
pub(crate) fn assert_mod_texts_narrower(pairs: &[(Vec<u8>, Vec<u8>)]) {
    let Some(g) = euro_gfx() else {
        eprintln!("skipped: no BMP_DATA");
        return;
    };
    for (modded, original) in pairs {
        for font in 1..=3u16 {
            assert!(
                g.text_width(font, modded) < g.text_width(font, original),
                "font {font}: {:?}",
                String::from_utf8_lossy(original)
            );
        }
    }
}

/// Test support: the library font indices ([`crate::gfx::FONT_NAMES`]) of the glyph fonts.
#[cfg(test)]
pub(crate) const MICRO4: u16 = 1;
#[cfg(test)]
pub(crate) const FLOW: u16 = 2;
#[cfg(test)]
pub(crate) const NEWBOLD: u16 = 3;

/// MOD2026: the version of this program as its screens name it.
pub(crate) const PROGRAM_VERSION: &str = concat!("V", env!("CARGO_PKG_VERSION"));

/// Test support: whether `text` in library font `font`, centred on `x0..x1` like
/// [`crate::gfx::ui_draw_text_centered_shadow`], lies within the pixel columns `field`.
#[cfg(test)]
pub(crate) fn centered_fits(
    g: &crate::gfx::Gfx,
    font: u16,
    text: &[u8],
    (x0, x1): (i16, i16),
    field: std::ops::RangeInclusive<i16>,
) -> bool {
    let w = g.text_width(font, text) as i16;
    let x = (x1 - x0) / 2 - w / 2 + x0 + 1;
    field.contains(&x) && field.contains(&(x + w - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MOD2026: a text with [`currency`] in place of `" DM"` gets narrower.
    #[test]
    fn the_euro_is_narrower_than_dm() {
        assert_mod_texts_narrower(&[(currency(true).to_vec(), currency(false).to_vec())]);
    }

    /// MOD2026: every season text with an amount gets narrower in euros.
    #[test]
    fn the_season_texts_get_narrower_in_euros() {
        use bmp_game::rng::NumberFormat;
        use bmp_game::season::{MONEY_REPORT_LINES, hooligan_damage_line};
        let mut pairs: Vec<_> = MONEY_REPORT_LINES
            .iter()
            .map(|[original, modded]| (modded.to_vec(), original.to_vec()))
            .collect();
        let damage = |mod2026| hooligan_damage_line(22_000, NumberFormat::default(), mod2026);
        pairs.push((damage(true), damage(false)));
        assert_mod_texts_narrower(&pairs);
    }

    /// MOD2026: the Europa League lines of the season goal messages fit the message box
    /// (`dialog_okay`: font 1, centred on 0x3c..0xf5 in its panel; skipped without `BMP_DATA`);
    /// the original's sentence with the cup's name would not.
    #[test]
    fn the_europa_league_goal_lines_fit_the_message_box() {
        use bmp_game::finance::{MOD2026_EUROPA_LOST, MOD2026_EUROPA_SECURED};
        let Some(g) = euro_gfx() else {
            eprintln!("skipped: no BMP_DATA");
            return;
        };
        for line in MOD2026_EUROPA_LOST.iter().chain([&MOD2026_EUROPA_SECURED]) {
            let fits = centered_fits(&g, FLOW, line, (0x3c, 0xf5), 0x3d..=0xf4);
            assert!(fits, "{:?}", String::from_utf8_lossy(line));
        }
        let original_form = b"die EUROPA LEAGUE zu erreichen.";
        assert!(!centered_fits(
            &g,
            FLOW,
            original_form,
            (0x3c, 0xf5),
            0x3d..=0xf4
        ));
    }

    #[test]
    fn upper_case_handles_umlauts() {
        assert_eq!(text_to_upper_de(b"Spielstand Laden"), b"SPIELSTAND LADEN");
        assert_eq!(
            text_to_upper_de(&[0x84, 0x94, 0x81, b'1']),
            [0x8e, 0x99, 0x9a, b'1']
        );
    }

    #[test]
    fn ordinal_suffixes_follow_the_options() {
        let s = |n: u8, a: i32, b: i32| {
            let mut v = Vec::new();
            append_ordinal_suffix(&mut v, n, a, b);
            v
        };
        assert_eq!(s(15, 1, 1), b".");
        assert_eq!(s(1, 4, 1), b"st");
        assert_eq!(s(22, 4, 1), b"nd");
        assert_eq!(s(13, 4, 1), b"th");
        assert_eq!(s(20, 4, 1), b"th");
        assert_eq!(s(1, 1, 3), b"re");
        assert_eq!(s(2, 1, 3), b"e");
    }
}
