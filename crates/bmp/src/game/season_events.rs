//! The screens and dialogs of the season loop between the office turns: the "WINTERPAUSE"
//! title, the special dates (Christmas and the programmers' birthdays), the forfeit of a
//! club that cannot field a team and the loans that fall due. Spec:
//! `docs/re/logic/season.md` §3.1, §3.2, §3.5 and `docs/re/logic/finance.md` §3.

use bmp_game::finance::{BANK, FinanceEvent};
use bmp_game::rng::{NumberFormat, format_long_thousands, ldiv};
use bmp_game::season::SpecialDate;
use bmp_game::sponsors::{RenewalOffer, Slot};
use bmp_game::state::GameState;
use bmp_i18n::text;

use super::messages::screen_messages;
use super::office_show_cached_background;
use super::tables::league_names;
use super::widgets::{dialog_okay_auto, dialog_two_choice_on, ui_draw_manager_header};
use super::{currency, text_to_upper_de};
use crate::gfx::{BitmapId, ui_draw_frame, ui_draw_text_centered_shadow, ui_fill_rect};
use crate::host::{Host, LEFT_DOWN, Run};

/// `DS:4c00`.
const WINTER_BREAK: &[u8] = b"WINTERPAUSE";

/// The colour the original puts on pixel (1, 1) of the screen once "WINTERPAUSE" was shown.
const WINTER_BREAK_MARK: u16 = 8;

/// "WINTERPAUSE" once per winter break: the original marks the screen's pixel (1, 1) with
/// colour 8 after the title and shows it again only when that pixel has another colour.
///
/// Origin: BMMAIN.EXE 2a58:3176 (season_main_loop, 2a58:33c8..3438)
pub fn winter_break(host: &mut Host, auto: bool) -> Run<()> {
    let screen = host.screen();
    if host.g.get_pixel(1, 1, screen) == WINTER_BREAK_MARK {
        return Ok(());
    }
    host.screen_fade(0)?;
    super::live_match::matchday_show_title(host, text!(WINTER_BREAK), auto, None)?;
    crate::gfx::Gfx::rastport_set_color(&mut host.rp, WINTER_BREAK_MARK as u8);
    host.g.rastport_put_pixel(&host.rp, 1, 1);
    Ok(())
}

/// `DS:26f0`: the Christmas bonus text.
const CHRISTMAS_LINES: [&[u8]; 5] = [
    b"Ihre Spieler sind }berw{ltigt und",
    b"zu Tr{nen ger}hrt, als sie Ihre",
    b"gro~z}gigen Weihnachtspakete unter",
    b"dem lammettabehangenen Christbaum",
    b"ersp{hen. Was f}r eine Freude !",
];
/// `DS:2704`: the birthday text; line 3 gets the programmer's name.
const BIRTHDAY_LINES: [&[u8]; 8] = [
    b"Sehr geehrte Mitspieler !",
    b"Heute ist ein {u~erst denkw}rdiger Tag.",
    b"Es ist der Geburtstag eines der beiden",
    b"glorreichen Programmierer: ",
    b"La~t uns eine Minute in ehrerbietendem",
    b"Schweigen verharren und dem gedenken,",
    b"ohne den dieses affenstarke Spiel nie",
    b"das Licht der Welt erblickt h{tte...",
];
/// `DS:53af`, `DS:53ba`.
const PROGRAMMERS: [&[u8]; 2] = [b"JENS ONNEN", b"WERNER KRAHE"];

/// Ticks a birthday screen stays (`timer_set_deadline(0x438)`, about a minute).
const BIRTHDAY_TICKS: u16 = 0x438;

/// The bonus line `prefix` + the formatted amount + `suffix`, with separators (`DS:07b2 = 0`).
/// The currency factors `DS:2252 / DS:224e` are equal in the shipped data.
fn bonus_line(fmt: NumberFormat, prefix: &[u8], amount: i32, suffix: &[u8]) -> Vec<u8> {
    let mut line = prefix.to_vec();
    line.extend(format_long_thousands(amount, fmt));
    line.extend_from_slice(suffix);
    line
}

/// The text lines of a Christmas bonus of `bonus` DM: what a Bundesliga club, a 2. Bundesliga
/// club (half) and a third-tier club (a third) paid.
pub fn christmas_bonus_lines(fmt: NumberFormat, bonus: i32, mod2026: bool) -> [Vec<u8>; 2] {
    // MOD2026: the mod's bonuses are in euros.
    let unit = currency(mod2026);
    let (first, second) = if let Some(p) = crate::package::profile::active() {
        (
            [p.leagues[0].short.as_slice(), b": "].concat(),
            [b", ".as_slice(), &p.leagues[1].short, b": "].concat(),
        )
    } else {
        (
            text!(b"BUNDESLIGA: ").to_vec(),
            text!(b", 2.LIGA: ").to_vec(),
        )
    };
    let mut l1 = bonus_line(fmt, &first, bonus, unit);
    l1.extend(bonus_line(fmt, &second, bonus >> 1, unit));
    l1.push(b',');
    // MOD2026: a mod game names its third tier the 3. Liga.
    let third = if mod2026 {
        [text_to_upper_de(text!(league_names()[2])), b": ".to_vec()].concat()
    } else {
        text!(b"AMATEUR-OBERLIGA: ").to_vec()
    };
    let l2 = bonus_line(
        fmt,
        &third,
        ldiv(bonus, 3),
        &[unit, text!(b" (INCL. MWST.)")].concat(),
    );
    [l1, l2]
}

/// The screen of a special date (the logic decided that it happens and paid the Christmas
/// bonus): the picture (`PIC\42.VGA` Christmas, `PIC\41.VGA` the programmer) in a frame, the
/// date, and the Christmas or birthday text. Christmas waits for a click; a birthday waits a
/// minute, and a click before that earns a reprimand.
///
/// Origin: BMMAIN.EXE 2a58:2a06 (special_date_events), the screen
pub fn special_date_screen(
    host: &mut Host,
    state: &GameState,
    date: SpecialDate,
    auto: bool,
) -> Run<()> {
    let birthday = date.idx != 0;
    host.screen_fade(0)?;
    ui_fill_rect(&mut host.g, &mut host.rp, 0, 0, 0x13f, 0xef, 0x10);
    ui_draw_frame(&mut host.g, &mut host.rp, 0, 0, 0x13f, 0xef, 0x13);
    let pic = if birthday { 0x29 } else { 0x2a };
    {
        let bm = host.picture(pic)?;
        let screen = host.screen();
        host.g.blit_bitmap(bm, 0, 0, screen, 0x88, 0x34, 0x30, 0x39);
        ui_draw_frame(&mut host.g, &mut host.rp, 0x86, 0x32, 0xb7, 0x6c, 0x1d);
        host.g.free(bm);
    }
    host.set_font(1);
    let weekday =
        text!(super::office::WEEKDAYS[(state.day_counter.wrapping_add(4)).rem_euclid(7) as usize]);
    let mut line = weekday.to_vec();
    line.extend_from_slice(b", ");
    line.extend(format_long_thousands(
        state.day_of_month,
        host.number_format(),
    ));
    // The original writes a plain ". " here, which is what the German mark gives.
    // i18n: ctx=ordinal-date note="mark after the day of the month in the date of a special day (what follows: a blank and the month's name)"
    super::append_ordinal(
        &mut line,
        state.day_of_month as u8,
        text!("ordinal-date", b"."),
    );
    line.push(b' ');
    line.extend_from_slice(text!(
        super::office::MONTHS[state.month.rem_euclid(12) as usize]
    ));
    centered(host, &line, 8, 0x0b);
    if !birthday {
        centered(host, text!(b"Frohe Weihnachten !"), 0x23, 0x13);
        host.set_font(1);
        if let Some(bonus) = date.christmas_bonus {
            host.number_no_separators = false;
            // i18n: asked CHRISTMAS_LINES
            for (i, &l) in CHRISTMAS_LINES.iter().enumerate() {
                centered(host, text!(l), 0x8c + 11 * i as i16, 0x0b);
            }
            host.set_font(2);
            let [l1, l2] = christmas_bonus_lines(host.number_format(), bonus, host.mod2026);
            centered(host, &l1, 0xde, 0x0b);
            centered(host, &l2, 0xe6, 0x0b);
        }
    } else {
        centered(host, text!(b"Oh happy day !!!"), 0x21, 0x13);
        host.set_font(1);
        // i18n: asked BIRTHDAY_LINES
        for (i, &l) in BIRTHDAY_LINES.iter().enumerate() {
            let mut text = text!(l).to_vec();
            if i == 3 {
                text.extend_from_slice(text!(PROGRAMMERS[usize::from(date.idx != 1)]));
            }
            centered(host, &text, 0x7d + 11 * i as i16, 0x0b);
        }
    }
    host.screen_fade(1)?;
    host.g.timer_set_deadline(BIRTHDAY_TICKS);
    let mut timed_out = false;
    loop {
        if host.g.timer_deadline_reached() {
            timed_out = true;
        }
        host.input_poll_mouse()?;
        if host.button == LEFT_DOWN || auto {
            break;
        }
        if timed_out && birthday {
            break;
        }
    }
    if !timed_out && birthday {
        centered(host, text!(b"Das war keine Minute !"), 0xda, 0x0b);
        centered(host, text!(b"Sch{men Sie Sich !"), 0xe4, 0x0b);
        host.delay_ticks(150)?;
    }
    Ok(())
}

fn centered(host: &mut Host, text: &[u8], y: i16, color: u8) {
    ui_draw_text_centered_shadow(&mut host.g, &mut host.rp, text, 0, 0x13f, y, color, 0);
}

/// Manager `m`'s club cannot field a team: the match counts 0:2 and costs a fine.
///
/// Origin: BMMAIN.EXE 2a58:2051 (match_forfeit_penalty), the dialog
pub fn forfeit_dialog(host: &mut Host, state: &GameState, m: u8, auto: bool) -> Run<()> {
    let name = state.managers[usize::from(m) & 3].name().to_vec();
    dialog_okay_auto(
        host,
        auto,
        &name,
        text!(b"Ihr Spiel wird mit 0:2"),
        text!(b"gewertet. Sie zahlen"),
        &forfeit_fine_line(host.mod2026),
    )?;
    Ok(())
}

/// The fine line of [`forfeit_dialog`], `"200.000 DM Strafe"`.
fn forfeit_fine_line(mod2026: bool) -> Vec<u8> {
    // MOD2026: the mod's fine is in euros.
    [b"200.000", currency(mod2026), text!(b" Strafe")].concat()
}

/// The bitmaps [`ui_draw_manager_header`] takes from: the portraits and the club crests.
#[derive(Clone, Copy, Debug)]
pub struct HeaderBitmaps {
    /// `FAR:2f24`.
    pub portraits: BitmapId,
    /// `FAR:5354`.
    pub crests: BitmapId,
}

/// The screens of manager `m`'s day of finances, in the order of `events`:
///
/// * a construction that finished in the winter break or after the season's last day
///   (`stadium_construction_daily` 1000:20e1, 1000:2295..234c): the message is shown at once
///   in the mail viewer over the office background with the manager's header
///   (`message_post` with `show` set calls `screen_messages`), then the screen goes off and
///   the buttons are removed;
/// * a loan that fell due, shown over the office background with the manager's header
///   ("Ihr Kredit von <lender> wurde heute f{llig.").
///
/// Origin: BMMAIN.EXE 212a:0a6d (finance_daily_processing, 212a:0d1a..0e3e)
pub fn finance_dialogs(
    host: &mut Host,
    state: &GameState,
    m: u8,
    events: &[FinanceEvent],
    bitmaps: HeaderBitmaps,
    auto: bool,
) -> Run<()> {
    let mi = usize::from(m) & 3;
    for e in events {
        let lender = match e {
            FinanceEvent::LoanDue { lender } => *lender,
            FinanceEvent::ConstructionFinished {
                shown: Some((text, count)),
                ..
            } => {
                office_show_cached_background(host)?;
                let name = state.managers[mi].name().to_vec();
                ui_draw_manager_header(host, mi, &name, bitmaps.portraits, bitmaps.crests);
                let inbox = state.messages.get(mi).map_or(&[][..], Vec::as_slice);
                screen_messages(host, inbox, *count, Some(text), auto)?;
                host.screen_fade(0)?;
                host.ui.redraw_buttons(&mut host.g, &mut host.rp, 0x7f, 0);
                continue;
            }
            FinanceEvent::ConstructionFinished { shown: None, .. } => continue,
            // MOD2026: asked by `sponsor_renewal_dialogs` after the day's dialogs.
            FinanceEvent::SponsorRenewal(_) => continue,
        };
        let who = if lender == BANK {
            text!(b"der Bank").to_vec()
        } else {
            state.managers[lender].name().to_vec()
        };
        // copy_protection_penalty: the protection is treated as passed (DS:05ac != 0).
        office_show_cached_background(host)?;
        let name = state.managers[mi].name().to_vec();
        ui_draw_manager_header(host, mi, &name, bitmaps.portraits, bitmaps.crests);
        dialog_okay_auto(
            host,
            auto,
            text!(b"Ihr Kredit von"),
            &who,
            text!(b"wurde heute f{llig."),
            b"",
        )?;
    }
    Ok(())
}

/// MOD2026: the head line of an extension offer for `slot`.
fn renewal_head(slot: Slot) -> &'static [u8] {
    // i18n: font=micro4 box=151 note="first line of the question box of a sponsor's extension offer"
    match slot {
        Slot::Shirt => text!(b"IHR TRIKOTSPONSOR WILL"),
        Slot::Board(_) => text!(b"IHR BANDENPARTNER WILL"),
    }
}

/// MOD2026: the three lines of an extension offer: who, how long, how much per month.
pub(crate) fn renewal_lines(offer: &RenewalOffer, mod2026: bool) -> [Vec<u8>; 3] {
    let years = [
        format_long_thousands(i32::from(offer.years), NumberFormat::default()),
        text!(b" JAHRE VERL[NGERN:").to_vec(),
    ]
    .concat();
    let fmt = NumberFormat {
        pad_width: 1,
        no_separators: false,
        ..Default::default()
    };
    let amount = [
        format_long_thousands(offer.amount, fmt),
        currency(mod2026).to_vec(),
        text!(b" PRO MONAT").to_vec(),
    ]
    .concat();
    [renewal_head(offer.slot).to_vec(), years, amount]
}

/// MOD2026: manager `m`'s answers to the extension offers of the contracts that ran out
/// today, each asked over the office background with the manager's header ("JA" accepts,
/// "NEIN" leaves the partner paying a tenth). Automatic play accepts. Not part of the
/// original.
pub fn sponsor_renewal_dialogs(
    host: &mut Host,
    state: &GameState,
    m: u8,
    offers: &[RenewalOffer],
    bitmaps: HeaderBitmaps,
    auto: bool,
) -> Run<Vec<bool>> {
    let mi = usize::from(m) & 3;
    let mut answers = Vec::with_capacity(offers.len());
    for offer in offers {
        office_show_cached_background(host)?;
        let name = state.managers[mi].name().to_vec();
        ui_draw_manager_header(host, mi, &name, bitmaps.portraits, bitmaps.crests);
        let [l1, l2, l3] = renewal_lines(offer, host.mod2026);
        // The office background is drawn with the screen off: the question switches it on
        // (without that the game waited for the answer on a black screen).
        let r = dialog_two_choice_on(
            host,
            auto,
            &name,
            &l1,
            &l2,
            &l3,
            text!(b"JA"),
            text!(b"NEIN"),
            true,
        )?;
        answers.push(r != 0);
    }
    Ok(answers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::assert_mod_texts_narrower;
    use bmp_game::league_layout::{MOD2026, ORIGINAL, set_layout};

    /// A construction finished in the winter break opens the mail viewer with its message;
    /// a click on the exit button closes it and the screen goes off (1000:2295..234c).
    /// Needs `BMP_DATA`.
    #[test]
    fn a_construction_shown_at_once_waits_in_the_mail_viewer() {
        use crate::host::parse_script;
        let Some(data) = bmp_formats::data_dir() else {
            return;
        };
        let script = parse_script("wait 300\nshot unused\nclick 254 170\nwait 300\n").unwrap();
        let shots = std::env::temp_dir().join(format!("bmp-construction-{}", std::process::id()));
        std::fs::create_dir_all(&shots).unwrap();
        let mut host = Host::with_script(&data, script, &shots, false).unwrap();
        let pics = super::super::start_menu::Pictures::load(&mut host).unwrap();
        let bitmaps = HeaderBitmaps {
            portraits: pics.portraits,
            crests: pics.crest_cache,
        };
        let mut state = GameState::program_start();
        state.manager_count = 1;
        let text = b"Mo 01.12.1993^Die Stadionrenovierung^ist abgeschlossen.^ ^".to_vec();
        let events = [FinanceEvent::ConstructionFinished {
            item: 5,
            shown: Some((text, 1)),
        }];
        finance_dialogs(&mut host, &state, 0, &events, bitmaps, false).unwrap();
        assert_eq!(
            host.script_clicks_left(),
            0,
            "the viewer waited for the click"
        );
        assert!(host.g.blanked, "screen_fade(0) after the viewer");
        std::fs::remove_dir_all(&shots).unwrap();
    }

    /// MOD2026: each extension offer asks once; "JA" accepts, "NEIN" declines. Needs
    /// `BMP_DATA`.
    #[test]
    fn sponsor_renewal_dialogs_ask_each_offer() {
        use crate::host::parse_script;
        use bmp_game::sponsors::renewal_offer;
        let Some(data) = bmp_formats::data_dir() else {
            return;
        };
        let script = parse_script(
            "wait 300\nshot renewal\nclick 117 165\nwait 300\nclick 180 165\nwait 300\n",
        )
        .unwrap();
        let shots = std::env::temp_dir().join(format!("bmp-renewal-{}", std::process::id()));
        std::fs::create_dir_all(&shots).unwrap();
        let mut host = Host::with_script(&data, script, &shots, false).unwrap();
        let pics = super::super::start_menu::Pictures::load(&mut host).unwrap();
        let bitmaps = HeaderBitmaps {
            portraits: pics.portraits,
            crests: pics.crest_cache,
        };
        let mut state = GameState::program_start();
        state.manager_count = 1;
        let offers = [
            renewal_offer(Slot::Shirt, 150_000),
            renewal_offer(Slot::Board(3), 40_000),
        ];
        let answers =
            sponsor_renewal_dialogs(&mut host, &state, 0, &offers, bitmaps, false).unwrap();
        assert_eq!(answers, [true, false]);
        assert_eq!(host.script_clicks_left(), 0);
        assert!(
            !host.g.blanked,
            "the question is asked on a screen that is on"
        );
        std::fs::remove_dir_all(&shots).unwrap();
    }

    /// MOD2026: the lines of an extension offer, in euros.
    #[test]
    fn renewal_lines_name_slot_length_and_amount() {
        let offer = bmp_game::sponsors::renewal_offer(Slot::Board(0), 40_000);
        let [l1, l2, l3] = renewal_lines(&offer, true);
        assert_eq!(l1, b"IHR BANDENPARTNER WILL");
        assert_eq!(l2, b"2 JAHRE VERL[NGERN:");
        assert_eq!(l3, b"44.000 \xd5 PRO MONAT");
    }

    #[test]
    fn special_date_pictures() {
        let Some(data) = bmp_formats::data_dir() else {
            return;
        };
        let export = std::env::var_os("BMP_EXPORT_DATES").map(std::path::PathBuf::from);
        let shots = export.clone().unwrap_or_else(|| {
            std::env::temp_dir().join(format!("bmp-dates-{}", std::process::id()))
        });
        std::fs::create_dir_all(&shots).unwrap();
        for (idx, day, month, name) in [
            (0, 24, 11, "Weihnachten"),
            (1, 12, 10, "Geburtstag"),
            (2, 19, 3, "Geburtstag-Krahe"),
        ] {
            let script=crate::host::parse_script(&format!("wait 500\nshot {name}-Modern\nkey tab\nshot {name}-Classic\nkey tab\nclick 120 100\nwait 20000\n")).unwrap();
            let mut host = Host::with_script(&data, script, &shots, false).unwrap();
            host.load_palette_slots().unwrap();
            host.g.palette_load_slot(0, 0x100);
            let mut state = GameState::program_start();
            state.day_of_month = day;
            state.month = month;
            let date = SpecialDate {
                idx,
                christmas_bonus: (idx == 0).then_some(450_000),
            };
            special_date_screen(&mut host, &state, date, false).unwrap();
            assert_eq!(host.script_clicks_left(), 0);
            let frame =
                |mode: &str| std::fs::read(shots.join(format!("{name}-{mode}.png"))).unwrap();
            assert!(frame("Classic") == frame("Modern"));
        }
        if export.is_none() {
            std::fs::remove_dir_all(shots).unwrap();
        }
    }

    #[test]
    fn the_christmas_bonus_lines_split_the_bonus_by_tier() {
        let fmt = NumberFormat {
            pad_width: 1,
            ..NumberFormat::default()
        };
        let [l1, l2] = christmas_bonus_lines(fmt, 850_000, false);
        assert_eq!(l1, b"BUNDESLIGA: 850.000 DM, 2.LIGA: 425.000 DM,");
        assert_eq!(l2, b"AMATEUR-OBERLIGA: 283.333 DM (INCL. MWST.)");
    }

    /// MOD2026: the Christmas bonus and the forfeit fine in euros, the bonus amounts unchanged.
    #[test]
    fn the_mod_shows_bonus_and_fine_in_euros() {
        let fmt = NumberFormat {
            pad_width: 1,
            ..NumberFormat::default()
        };
        set_layout(&MOD2026);
        let [m1, m2] = christmas_bonus_lines(fmt, 850_000, true);
        set_layout(&ORIGINAL);
        let [l1, l2] = christmas_bonus_lines(fmt, 850_000, false);
        assert_eq!(m1, b"BUNDESLIGA: 850.000 \xd5, 2.LIGA: 425.000 \xd5,");
        assert_eq!(m2, b"3. LIGA: 283.333 \xd5 (INCL. MWST.)");
        assert_eq!(forfeit_fine_line(true), b"200.000 \xd5 Strafe");
        assert_eq!(forfeit_fine_line(false), b"200.000 DM Strafe");
        assert_mod_texts_narrower(&[
            (m1, l1),
            (m2, l2),
            (forfeit_fine_line(true), forfeit_fine_line(false)),
        ]);
    }
}
