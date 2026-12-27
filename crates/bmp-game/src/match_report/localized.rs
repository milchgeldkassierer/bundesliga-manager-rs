//! Localise the situation already selected by the German writer. Never draw again.
use super::{Facts, Pool, Values, capitals, fill_with};
use bmp_i18n::Catalog;

fn source(pool: Pool) -> &'static str {
    use Pool::*;
    match pool {
        WinBig => "{a} überrollte {b} mit {e}.",
        WinClear => "{a} siegte gegen {b} klar mit {e}.",
        WinNarrow => "{a} schlug {b} knapp mit {e}.",
        WinComeback => "{a} drehte das Spiel gegen {b} und siegte {e}.",
        DrawNil => "{a} und {b} blieben torlos.",
        DrawComeback => "{a} erkämpfte gegen {b} ein {e}.",
        DrawBlown => "{a} gab die Führung gegen {b} noch her. Endstand {e}.",
        LossNarrow => "{a} unterlag {b} knapp mit {e}.",
        LossBlown => "Trotz Führung verlor {a} gegen {b} mit {e}.",
        LossClear => "{a} verlor gegen {b} mit {e}.",
        LossBig => "{a} kassierte gegen {b} eine {e}-Pleite.",
        OpponentTop => "{b} war als Spitzenreiter angetreten.",
        OpponentBottom => "{b} stand vor Anpfiff im Tabellenkeller.",
        QuietStart => "Lange blieb es torlos.",
        OwnOpenEarly | OppOpenEarly => "{sc} traf früh zum {r} ({min}.).",
        OwnOpen | OppOpen => "{sc} eröffnete den Torreigen ({min}., {r}).",
        OwnEqual | OppEqual => "{sc} glich zum {r} aus ({min}.).",
        OwnEqualLate | OppEqualLate => "{sc} rettete das {r} ({min}.).",
        OwnLead | OppLead => "{sc} traf zur Führung ({min}., {r}).",
        OwnLate | OppLate => "{sc} entschied das Spiel ({min}., {r}).",
        OwnTwo | OppTwo => "{sc} erhöhte auf {r} ({min}.).",
        OwnMore | OppMore => "{sc} legte das {r} nach ({min}.).",
        OwnReduce | OppReduce => "{sc} verkürzte auf {r} ({min}.).",
        OwnConsole | OppConsole => "{sc} gelang nur das Ehrentor zum {r} ({min}.).",
        OwnQuick | OppQuick => "{sc} legte sofort nach ({min}., {r}).",
        OwnReply | OppReply => "{sc} antwortete umgehend ({min}., {r}).",
        OwnSecond => "{sc} schnürte einen Doppelpack ({min}., {r}).",
        OwnThird => "{sc} traf erneut ({min}., {r}).",
        OwnJoker => "Joker {sc} stach ({min}., {r}).",
        OwnRun | OppRun => "{side} traf mehrfach zum {r} ({times}).",
        OwnMiss => "{who} vergab eine Chance ({min}.).",
        OwnMissLevel => "{who} verpasste die Führung ({min}.).",
        OwnMissBehind => "{who} vergab eine gute Gelegenheit ({min}.).",
        OwnMissAhead => "{who} hätte erhöhen können ({min}.).",
        OppMiss => "{b} ließ eine Chance aus ({min}.).",
        HalfNil => "Torlos ging es in die Kabinen.",
        HalfLevel => "Zur Pause stand es {hz}.",
        HalfAhead => "{a} führte zur Pause mit {hf}.",
        HalfBehind => "{b} führte zur Pause mit {hf}.",
        RedOwn => "Rot für {who} ({min}.).",
        YellowRedOwn => "Gelb-Rot für {who} ({min}.).",
        RedOpponent => "Platzverweis für {b} ({min}.).",
        Injury => "Verletzung bei {a} ({min}., {who}).",
        CardsHard => "Der Schiedsrichter musste oft Gelb zeigen.",
        CardsFair => "{a} blieb ohne Karte.",
        WinDeserved => "Der Sieg war verdient.",
        WinEven => "Ein Spiel auf Augenhöhe.",
        WinLucky => "{a} hatte das Glück auf seiner Seite.",
        LossDeserved => "{b} war die bessere Mannschaft.",
        LossEven => "Das Spiel hätte auch anders ausgehen können.",
        LossUnlucky => "{a} fehlte das Glück im Abschluss.",
        DrawAhead => "{a} ließ zwei Punkte liegen.",
        DrawEven => "Das Remis ging in Ordnung.",
        DrawBehind => "Ein glücklicher Punkt für {a}.",
        Hero => "{x} ragte heraus.",
        Loser => "{x} erwischte einen schwachen Tag.",
        QuoteWin => "{t} lobte die Mannschaft.",
        QuoteNarrow => "{t} atmete auf.",
        QuoteDraw => "{t} konnte mit dem Punkt leben.",
        QuoteDrawAngry => "{t} ärgerte sich über den Ausgleich.",
        QuoteLoss => "{t} forderte eine Reaktion.",
        QuoteDebacle => "{t} fand deutliche Worte.",
        CrowdWin => "{n} Zuschauer sahen einen Heimsieg.",
        CrowdDraw => "{n} Zuschauer sahen ein Remis.",
        CrowdLoss => "Enttäuschung bei den {n} Zuschauern.",
        SoldOut => "Das Stadion war ausverkauft.",
        AwayWin => "Die Gästefans feierten.",
        AwayDraw => "Die Gäste nahmen einen Punkt mit.",
        AwayLoss => "Die Gäste fuhren ohne Punkte heim.",
        TableTop => "{a} steht an der Spitze.",
        TableHigh => "{a} steht jetzt auf Rang {p}.",
        TableMid => "{a} belegt Platz {p}.",
        TableLow => "{a} steckt auf Platz {p} im Tabellenkeller.",
        HeadWinBig => "KANTERSIEG",
        HeadWin => "SIEG",
        HeadWinNarrow => "KNAPPER SIEG",
        HeadWinComeback => "SPIEL GEDREHT",
        HeadWinLate => "SPÄTER SIEG",
        HeadWinLucky => "MIT GLÜCK",
        HeadStar => "TORJÄGER",
        HeadDrawNil => "KEINE TORE",
        HeadDraw => "REMIS",
        HeadDrawComeback => "PUNKT GERETTET",
        HeadDrawBlown => "SIEG AUS DER HAND",
        HeadLossNarrow => "KNAPP VERLOREN",
        HeadLoss => "NIEDERLAGE",
        HeadLossBig => "DEBAKEL",
        HeadLossBlown => "SIEG VERSPIELT",
        HeadLossLate => "SPÄTES AUS",
        HeadLossUnlucky => "PECH GEHABT",
        HeadLossRed => "ROT UND AUS",
        HeadHoldRed => "TROTZ ROT",
        HeadGoals => "TORFEST",
        HeadBeatTop => "ERSTER BESIEGT",
        HeadLoseBottom => "BLAMAGE",
        HeadSoldOut => "AUSVERKAUFT",
        HeadLeader => "SPITZENREITER",
        EndChampion => "{a} ist Meister!",
        EndLowerChampion => "{a} steigt als Meister auf.",
        EndPromoted => "{a} steigt auf!",
        EndChampionsLeague => "{a} spielt in der Champions League.",
        EndEuropaLeague => "{a} spielt in der Europa League.",
        EndConferenceLeague => "{a} spielt in der Conference League.",
        EndPlayoffUp => "{a} spielt um den Aufstieg.",
        EndPlayoffDown => "{a} spielt um den Klassenerhalt.",
        EndRelegated => "{a} steigt ab.",
        EndSaved => "{a} bleibt in der Liga.",
        QuoteEndTitle => "{t} widmete den Titel dem Team.",
        QuoteEndPromoted => "{t} feierte mit den Spielern.",
        QuoteEndEurope => "{t} freut sich auf Europa.",
        QuoteEndPlayoff => "{t} blickt schon auf die Relegation.",
        QuoteEndRelegated => "{t} war am Boden zerstört.",
        QuoteEndSaved => "{t} war die Erleichterung anzusehen.",
        FansEndTitle => "Die Fans feierten den Titel.",
        FansEndJoy => "Die Fans jubelten nach Abpfiff.",
        FansEndPlayoff => "Die Fans müssen weiter zittern.",
        FansEndRelegated => "Tränen auf den Rängen.",
        HeadEndChampion => "MEISTER!",
        HeadEndLowerChampion => "MEISTER UND AUFSTIEG!",
        HeadEndPromoted => "AUFSTIEG!",
        HeadEndChampionsLeague => "KÖNIGSKLASSE",
        HeadEndEuropaLeague => "EUROPA LEAGUE",
        HeadEndConferenceLeague => "CONFERENCE",
        HeadEndPlayoffUp => "AUFSTIEGSSPIEL",
        HeadEndPlayoffDown => "RELEGATION",
        HeadEndRelegated => "ABSTIEG",
        HeadEndSaved => "GERETTET!",
    }
}
const ASSIST: &str = "Vorlage von {v}.";
const CHANCES: &str = "Chancen {ch}.";

pub fn headline(
    c: &Catalog,
    pool: Pool,
    f: &Facts<'_>,
    fits: &dyn Fn(&[u8]) -> bool,
) -> [Vec<u8>; 2] {
    let score = f.board([f.record.goals_own, f.record.goals_opp]);
    let first = if fits(&f.own) {
        f.own.clone()
    } else {
        score.clone()
    };
    let title = capitals(c.get("mod2026.report", source(pool)).unwrap_or(""));
    let base = match f.diff().signum() {
        1 => Pool::HeadWin,
        -1 => Pool::HeadLoss,
        _ => Pool::HeadDraw,
    };
    let short = capitals(c.get("mod2026.report", source(base)).unwrap_or(""));
    let second = [title, short, score]
        .into_iter()
        .find(|t| !t.is_empty() && fits(t))
        .unwrap_or_default();
    [first, second]
}

pub fn sentence(c: &Catalog, pool: Pool, extra: &Values, common: &Values) -> Option<Vec<u8>> {
    let value = |key: &str| {
        extra
            .iter()
            .chain(common)
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    };
    let opponent = matches!(
        pool,
        Pool::OppOpenEarly
            | Pool::OppOpen
            | Pool::OppEqual
            | Pool::OppEqualLate
            | Pool::OppLead
            | Pool::OppLate
            | Pool::OppTwo
            | Pool::OppMore
            | Pool::OppReduce
            | Pool::OppConsole
            | Pool::OppQuick
            | Pool::OppReply
            | Pool::OppRun
    );
    let side = value(if opponent { "b" } else { "a" })?;
    let mut fields = vec![
        ("side", side.clone()),
        ("sc", value("s").unwrap_or(side).clone()),
        ("who", value("x").unwrap_or(side).clone()),
    ];
    if let Some(m) = value("m") {
        fields.push(("min", m.strip_suffix(b".").unwrap_or(m).to_vec()));
    }
    if let Some(times) = value("when") {
        let mut minutes = times
            .split(|ch| !ch.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .map(|m| [m, b"'"].concat())
            .collect::<Vec<_>>()
            .join(&b", "[..]);
        if let Some(list) = value("list") {
            minutes = bmp_formats::font::encode_cp437(
                &bmp_formats::font::decode_cp437(list)
                    .replace(" UND ", if c.code() == "it" { " E " } else { " AND " })
                    .replace(".)", "')")
                    .replace(".,", "',"),
            );
        }
        fields.push(("times", minutes));
    }
    fill_with(
        c.get("mod2026.report", source(pool))?,
        &[&fields, extra, common],
        |s| bmp_i18n::encode::encode(&s.to_uppercase(), c.code(), true).0,
    )
}
pub fn detail(c: &Catalog, assist: bool, values: &Values) -> Option<Vec<u8>> {
    fill_with(
        c.get("mod2026.report", if assist { ASSIST } else { CHANCES })?,
        &[values],
        |s| bmp_i18n::encode::encode(&s.to_uppercase(), c.code(), true).0,
    )
}

#[test]
fn all_situations_translated() {
    for (lang, po) in [
        ("en", include_str!("../../../../translations/en.po")),
        ("it", include_str!("../../../../translations/it.po")),
    ] {
        let c = Catalog::from_po(lang, &[po]).unwrap();
        for key in Pool::ALL
            .iter()
            .copied()
            .map(source)
            .chain([ASSIST, CHANCES])
        {
            let translation = c.get("mod2026.report", key).expect(key);
            assert!(!translation.is_empty());
            for slot in key.split('{').skip(1).map(|s| s.split_once('}').unwrap().0) {
                assert!(
                    translation.contains(&format!("{{{slot}}}")),
                    "{translation}"
                );
            }
        }
    }
}
