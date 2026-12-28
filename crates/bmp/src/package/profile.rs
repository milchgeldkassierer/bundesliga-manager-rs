//! Presentation data only. The profile must match the engine's existing rules.
use super::archive::{Files, Result, text};
use bmp_formats::font::encode_cp437;
use serde_json::Value;

pub struct Label {
    pub name: Vec<u8>,
    pub short: Vec<u8>,
    pub icon: String,
    pub victory: [String; 3],
}
pub struct Profile {
    pub leagues: [Label; 3],
    pub cup: Label,
    captions: [[Vec<u8>; 6]; 3],
}
fn label(v: &Value, path: &str) -> Result<Label> {
    let field = |k: &str, limit: usize| -> Result<&str> {
        let s = v[k].as_str().unwrap_or_default();
        if s.trim() != s
            || s.is_empty()
            || s.split('\n').count() > if k == "icon" { 2 } else { 1 }
            || s.split('\n').any(|l| {
                l.is_empty()
                    || encode_cp437(l).contains(&127)
                    || l.chars().count() > limit
                    || l.chars().any(|c| "[]{}|~^".contains(c))
            })
        {
            return Err(format!(
                "competitions.json: invalid {path}.{k} (max {limit} characters per line)"
            )
            .into());
        }
        Ok(s)
    };
    let mut victory: [String; 3] = Default::default();
    for (index, lang) in ["de", "en", "it"].iter().enumerate() {
        let text = v["victory"][*lang]
            .as_str()
            .unwrap_or(field("shortName", 10)?);
        if text.trim().is_empty()
            || text.chars().count() > 26
            || !text.bytes().all(|c| c.is_ascii_graphic() || c == 32)
        {
            return Err(format!("invalid {path}.victory.{lang}").into());
        }
        victory[index] = text.into();
    }
    Ok(Label {
        victory,
        name: encode_cp437(field("name", 18)?),
        short: encode_cp437(field("shortName", 10)?),
        icon: field("icon", 9)?.into(),
    })
}
impl Profile {
    pub fn parse(data: &Files) -> Result<Self> {
        let v: Value = serde_json::from_str(text(data, "competitions.json")?)?;
        if !v["startYear"].as_u64().and_then(|n| u16::try_from(n).ok()).is_some_and(|n| bmp_game::mod2026::PACKAGE_YEARS.contains(&n)) {
            return Err("competitions.json: unsupported startYear for this ruleset".into());
        }
        let league = |i: usize| label(&v["leagues"][i], &format!("leagues[{i}]"));
        let cup = label(&v["nationalCup"], "nationalCup")?;
        let captions = CAPTIONS.map(|lines| {
            lines.map(|line| {
                let (left, right) = line.split_once("{}").expect("cup caption");
                [left.as_bytes(), cup.short.as_slice(), right.as_bytes()].concat()
            })
        });
        Ok(Self {
            captions,
            leagues: [league(0)?, league(1)?, league(2)?],
            cup,
        })
    }
}
impl Label {
    pub fn winner(&self, language: &str) -> &str {
        &self.victory[match language {
            "en" => 1,
            "it" => 2,
            _ => 0,
        }]
    }
}
// Short labels keep the width of the existing fixed-layout screens.
pub enum CupText {
    Games,
    Goals,
    Home,
    Away,
    Draw,
    History,
}
const CAPTIONS: [[&str; 6]; 3] = [
    [
        "ANZAHL DER SPIELE IM {}",
        "ANZAHL DER TORE IM {}",
        "{} ",
        "{} BEI ",
        "SCHAUSPIEL EINER {}-",
        "Sais. Pl.   Liga       {}       Europapokal",
    ],
    [
        "GAMES IN THE {}",
        "GOALS IN THE {}",
        "{} V ",
        "{} AT ",
        "SPECTACLE OF A {}",
        "Yr. Pos.   League  {}       Europe",
    ],
    [
        "PARTITE IN {}",
        "GOL IN {}",
        "{} ",
        "{} FUORI: ",
        "PER LA {},",
        "Stag. Cl.  Lega      {}       Europa",
    ],
];
pub fn caption(which: CupText, fallback: &'static [u8]) -> &'static [u8] {
    let lang = match bmp_i18n::language() {
        "en" => 1,
        "it" => 2,
        _ => 0,
    };
    active().map_or(fallback, |p| &p.captions[lang][which as usize])
}
pub fn active() -> Option<&'static Profile> {
    super::ACTIVE.get()?.profile.as_ref()
}

pub fn icon(index: usize) -> Option<&'static str> {
    let p = active()?;
    match index {
        12..=20 => Some(&p.leagues[index % 3].icon),
        27 if p.cup.icon == "DFB\nPOKAL" => None,
        27 => Some(&p.cup.icon),
        _ => None,
    }
}
pub fn cup(fallback: &'static [u8]) -> &'static [u8] {
    active().map_or(fallback, |p| &p.cup.name)
}
pub fn short_cup(fallback: &'static [u8]) -> &'static [u8] {
    active().map_or(fallback, |p| &p.cup.short)
}
pub fn short_league(i: usize, fallback: &'static [u8]) -> &'static [u8] {
    active()
        .and_then(|p| p.leagues.get(i))
        .map_or(fallback, |l| &l.short)
}

#[test]
fn label_limits_protect_the_fixed_layout() {
    let mut l =
        serde_json::json!({"name":"Coppa Italia","shortName":"COPPA","icon":"COPPA\nITALIA"});
    assert!(label(&l, "cup").is_ok());
    l["icon"] = "A\nB\nC".into();
    assert!(label(&l, "cup").is_err());
    l["icon"] = "COPPA".into();
    l["shortName"] = "12345678901".into();
    assert!(label(&l, "cup").is_err());
}
