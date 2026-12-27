//! Validate starting slots before writing a Mod 2026 dataset. Never rearrange a save.
use super::GERMAN_CLUB_COUNT;
use crate::league_layout::LeagueLayout;
use serde_json::{Value, json};
use std::collections::HashSet;

pub const BUNDLED: &str = include_str!("../../../../docs/mod2026/data/competitions.json");

fn label<'a>(object: &'a Value, key: &str, path: &str) -> Result<&'a str, String> {
    object[key]
        .as_str()
        .filter(|s| !s.is_empty() && *s == s.trim())
        .ok_or_else(|| format!("competitions.json {path}.{key}: expected non-empty trimmed string"))
}

fn check(object: &Value, path: &str, fields: Value) -> Result<(), String> {
    for (key, expected) in fields.as_object().expect("profile fields") {
        if object[key] != *expected {
            return Err(format!(
                "competitions.json {path}.{key}: expected {expected} for mod2026"
            ));
        }
    }
    Ok(())
}

pub fn validate(source: &str, clubs: &[Value]) -> Result<(), String> {
    parse(source, clubs).map(|_| ())
}

/// v1 lists derived columns explicitly. v2 has a single source per boundary.
pub fn rules(data: &Value) -> Result<LeagueLayout, String> {
    let v2 = match data["formatVersion"].as_u64() {
        Some(1) => false,
        Some(2) => true,
        _ => return Err("competitions.json: invalid formatVersion".into()),
    };
    check(
        data,
        "$",
        json!({"ruleset":"mod2026","points":{"win":3,"draw":1,"loss":0}}),
    )?;
    let leagues = data["leagues"]
        .as_array()
        .filter(|l| l.len() == 3)
        .ok_or("competitions.json leagues: expected three tiers")?;
    let mut teams = [0u8; 3];
    let mut down = [0u8; 3];
    let mut playoff = [false; 3];
    for (i, l) in leagues.iter().enumerate() {
        teams[i] = l["teamCount"]
            .as_u64()
            .filter(|n| matches!(n, 18 | 20))
            .ok_or_else(|| format!("competitions.json leagues[{i}].teamCount: expected 18 or 20"))?
            as u8;
        down[i] = l["directRelegation"]
            .as_u64()
            .filter(|n| *n <= 4)
            .ok_or_else(|| {
                format!("competitions.json leagues[{i}].directRelegation: expected 0..4")
            })? as u8;
        playoff[i] = if v2 {
            l["relegationPlayoff"].as_bool().ok_or_else(|| {
                format!("competitions.json leagues[{i}].relegationPlayoff: expected boolean")
            })?
        } else {
            data["playoffs"]
                .as_array()
                .ok_or("competitions.json playoffs: expected array")?
                .iter()
                .any(|v| v["upperTier"] == i + 1)
        };
    }
    if playoff[2] {
        return Err("competitions.json: no play-off against the unranked pool".into());
    }
    let profile = LeagueLayout::package(teams, down, playoff);
    let mut ties = vec![];
    for (i, l) in leagues.iter().enumerate() {
        let path = format!("leagues[{i}]");
        check(l, &path, json!({"tier":i+1}))?;
        let derived = json!({"firstSlot": profile.first_team[i],"matchdays":profile.round_count[i],
            "directPromotion":if i==0 {0}else{down[i-1]}});
        check_derived(l, &path, derived, v2)?;
        if playoff[i] {
            let (upper, lower) = profile.playoff_positions(i);
            ties.push(
                json!({"upperTier":i+1,"upperPlace":upper+1,"lowerTier":i+2,"lowerPlace":lower+1}),
            );
        }
    }
    check_derived(data, "$", json!({"playoffs":ties}), v2)?;
    let start = usize::from(profile.league_club_count());
    check_derived(
        &data["pool"],
        "pool",
        json!({"firstSlot":start,"teamCount":GERMAN_CLUB_COUNT-start,"directPromotion":down[2]}),
        v2,
    )?;
    Ok(profile)
}
fn check_derived(obj: &Value, path: &str, mut fields: Value, optional: bool) -> Result<(), String> {
    if optional {
        fields
            .as_object_mut()
            .unwrap()
            .retain(|key, _| obj.get(key).is_some());
    }
    check(obj, path, fields)
}
pub fn parse(source: &str, clubs: &[Value]) -> Result<LeagueLayout, String> {
    let data: Value =
        serde_json::from_str(source).map_err(|e| format!("competitions.json: {e}"))?;
    let country = label(&data, "country", "$")?;
    if country.len() != 2 || !country.bytes().all(|c| c.is_ascii_uppercase()) {
        return Err("competitions.json country: expected two uppercase letters".into());
    }
    let profile = rules(&data)?;
    let leagues = data["leagues"].as_array().unwrap();
    let start = usize::from(profile.league_club_count());
    label(&data["nationalCup"], "name", "nationalCup")?;
    check(
        &data["nationalCup"],
        "nationalCup",
        json!({"teamCount":GERMAN_CLUB_COUNT,"includePool":true}),
    )?;
    if clubs.len() != GERMAN_CLUB_COUNT {
        return Err(format!(
            "clubs.json: expected {GERMAN_CLUB_COUNT} domestic clubs"
        ));
    }
    let mut ids = HashSet::new();
    for (i, group) in leagues.iter().chain([&data["pool"]]).enumerate() {
        let path = if i == leagues.len() {
            "pool".into()
        } else {
            format!("leagues[{i}]")
        };
        let id = label(group, "id", &path)?;
        label(group, "name", &path)?;
        if !ids.insert(id) {
            return Err(format!("competitions.json {path}: duplicate id {id}"));
        }
        let range = if i == leagues.len() {
            start..GERMAN_CLUB_COUNT
        } else {
            let first = usize::from(profile.first_team[i]);
            first..first + usize::from(profile.team_count[i])
        };
        for slot in range {
            if clubs[slot]["slot"] != slot
                || ((data["formatVersion"] == 1 || clubs[slot].get("league").is_some())
                    && clubs[slot]["league"] != id)
            {
                return Err(format!("clubs.json[{slot}]: expected slot {slot} in {id}"));
            }
        }
    }
    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Value, Vec<Value>) {
        (
            serde_json::from_str(BUNDLED).unwrap(),
            serde_json::from_str(super::super::CLUBS_JSON).unwrap(),
        )
    }

    #[test]
    fn bundled_and_relabelled_profiles() {
        let (mut data, mut clubs) = fixture();
        validate(BUNDLED, &clubs).unwrap();
        data["country"] = json!("IT");
        data["leagues"][0]["name"] = json!("Serie A");
        data["leagues"][0]["id"] = json!("serie-a");
        for club in &mut clubs[..18] {
            club["league"] = json!("serie-a");
        }
        validate(&data.to_string(), &clubs).unwrap();
    }

    #[test]
    fn league_rules_and_legacy_profiles() {
        let (mut data, clubs) = fixture();
        let base = crate::league_layout::MOD2026;
        assert_eq!(parse(BUNDLED, &clubs).unwrap(), base);
        data["leagues"][2]["relegationPlayoff"] = json!(true);
        assert!(parse(&data.to_string(), &clubs).is_err());
        data["formatVersion"] = json!(1);
        for i in 0..3 {
            let l = &mut data["leagues"][i];
            l.as_object_mut().unwrap().remove("relegationPlayoff");
            l["firstSlot"] = json!(base.first_team[i]);
            l["matchdays"] = json!(base.round_count[i]);
            l["directPromotion"] = json!(if i == 0 { 0 } else { 2 });
        }
        data["pool"] = json!({"id":"regionalliga","name":"Pool","teamCount":8,"firstSlot":56,"directPromotion":4});
        data["playoffs"] = json!([{"upperTier":1,"upperPlace":16,"lowerTier":2,"lowerPlace":3},{"upperTier":2,"upperPlace":16,"lowerTier":3,"lowerPlace":3}]);
        assert_eq!(parse(&data.to_string(), &clubs).unwrap(), base);
        data["playoffs"][0]["upperPlace"] = json!(15);
        assert!(parse(&data.to_string(), &clubs).is_err());
    }

    #[test]
    fn rejects_incompatible_rules() {
        let (data, clubs) = fixture();
        for path in [
            "/leagues/1/teamCount",
            "/leagues/2/directRelegation",
            "/leagues/0/relegationPlayoff",
            "/points/win",
            "/nationalCup/includePool",
        ] {
            let mut changed = data.clone();
            *changed.pointer_mut(path).unwrap() = json!(99);
            assert!(validate(&changed.to_string(), &clubs).is_err(), "{path}");
        }
    }

    #[test]
    fn rejects_ambiguous_or_misplaced_clubs() {
        let (mut data, mut clubs) = fixture();
        data["pool"]["id"] = json!("3-liga");
        assert!(
            validate(&data.to_string(), &clubs)
                .unwrap_err()
                .contains("duplicate")
        );
        assert!(validate(BUNDLED, &clubs[..63]).is_err());
        clubs[56]["league"] = json!("3-liga");
        assert!(validate(BUNDLED, &clubs).is_err());
        clubs[56]["league"] = json!("regionalliga");
        clubs[36]["slot"] = json!(35);
        assert!(validate(BUNDLED, &clubs).is_err());
    }
}
