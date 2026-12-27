use crate::league_layout::set_layout;
use crate::newgame::{
    CupDraws, GameOptions, MODE_ENDLESS, ManagerChoice, MenuChoices, new_game, startup,
};
use bmp_formats::mana::ManaDat;
use serde_json::json;
use std::{env, fs, io::Write};

fn emit(value: serde_json::Value) {
    writeln!(
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(env::var("QA_TRACE").unwrap())
            .unwrap(),
        "{}",
        value.to_string()
    )
    .unwrap();
}
fn checkpoint(kind: &str, s: &GameState, r: Option<&Rng>) {
    let tables: Vec<_> = s
        .team_tables
        .iter()
        .enumerate()
        .map(|(i, t)| {
            (
                crate::reputation::club_identity(s, i as u8),
                t.played,
                t.points,
                t.wins,
                t.losses,
                t.goals_for,
                t.goals_against,
            )
        })
        .collect();
    let players: Vec<_> = s
        .players
        .iter()
        .map(|p| (p.team, p.owner_manager, p.age, p.skills, p.counters))
        .collect();
    let squads: Vec<Vec<_>> = s
        .squads
        .iter()
        .map(|team| {
            team.iter()
                .map(|p| {
                    (
                        p.player_id,
                        p.contract_years,
                        p.market_value,
                        p.injury,
                        p.suspended,
                        p.skills,
                        p.cards,
                        p.appearances,
                        p.goals,
                        p.status,
                        p.value_terms,
                    )
                })
                .collect()
        })
        .collect();
    let managers:Vec<_>=s.active_managers().iter().map(|m|json!({"team":m.team,"league":m.league,"balance":m.balance,"titles":m.titles,"cups":m.cup_wins,"career":m.career_stats,"loans":m.credits.iter().flatten().map(|c|(c.principal,c.interest_payment)).collect::<Vec<_>>()})).collect();
    let leagues: Vec<Vec<_>> = s
        .league_teams
        .iter()
        .enumerate()
        .map(|(i, t)| {
            t[..layout().team_count[i] as usize]
                .iter()
                .map(|&c| crate::reputation::club_identity(s, c))
                .collect()
        })
        .collect();
    let results: Vec<_> = s.league_results.iter().map(|l| &l[..]).collect();
    let bytes = s.to_savegame().to_bytes().unwrap();
    // The full save is additional evidence. Keep it out of the semantic comparison.
    let mut raw = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(env::var("QA_RAW").unwrap())
        .unwrap();
    raw.write_all(&(bytes.len() as u32).to_le_bytes()).unwrap();
    raw.write_all(&bytes).unwrap();
    if kind == "office" && (10..=18).contains(&s.competition_rounds[1]) {
        let path = env::var("QA_SAVE").unwrap();
        if !std::path::Path::new(&path).exists() {
            assert_eq!(
                GameState::from_savegame(&SaveGame::parse(&bytes).unwrap())
                    .unwrap()
                    .to_savegame()
                    .to_bytes()
                    .unwrap(),
                bytes
            );
            fs::write(path, bytes).unwrap();
        }
    }
    emit(
        json!({"event":kind,"year":s.start_year,"day":s.day_counter,"round":s.competition_rounds,"manager":s.current_manager,"rng":r.map(Rng::state),"tables":tables,"leagues":leagues,"results":results,"pairings":&s.cup_pairings[..],"cups":&s.cup_results[..],"first_leg":&s.cup_first_leg_goals[..],"slots":&s.competition_slots[..],"contracts":s.manager_contracts,"managers":managers,"players":players,"squads":squads}),
    );
}

pub fn run(mana: &ManaDat) {
    set_layout(super::qa_layout());
    {
        let seed = env::var("QA_SEED").unwrap().parse::<i32>().unwrap();
        let count = env::var("QA_MANAGERS").unwrap().parse::<u8>().unwrap();
        let n = env::var("QA_YEARS").unwrap().parse::<u32>().unwrap();
        let teams = [2, 20];
        let choices = MenuChoices {
            managers: std::array::from_fn(|m| ManagerChoice {
                name: if m < count as usize {
                    format!("MANAGER {m}").into_bytes()
                } else {
                    vec![]
                },
                team: if m < count as usize {
                    teams[m]
                } else {
                    crate::state::NO_TEAM
                },
                slot: m as u8 + 1,
            }),
            count,
            carousel_pos: 3,
            options: GameOptions {
                level: 2,
                mode_flags: MODE_ENDLESS,
            },
        };
        let mut rt = Runtime::default();
        let mut rng = Rng::default();
        let mut draws = CupDraws(|_| false);
        let mut state = startup(mana, &mut rt, &mut rng, 45817 + seed, &mut draws);
        let load = env::var("QA_LOAD").ok();
        if let Some(ref path) = load {
            let bytes = fs::read(path).unwrap();
            state = GameState::from_savegame(&SaveGame::parse(&bytes).unwrap()).unwrap();
            assert_eq!(state.to_savegame().to_bytes().unwrap(), bytes);
            rt = Runtime::default();
            rng = Rng::new(0x2026 + seed as u16);
        } else {
            new_game(
                &mut state,
                &mut rt,
                &mut rng,
                mana,
                &choices,
                45841 + seed,
                &mut draws,
            );
        }
        let names: Vec<_> = mana
            .clubs
            .iter()
            .map(|c| {
                bmp_formats::font::decode_cp437(&c.name)
                    .trim_end_matches([char::from(0), '_', ' '])
                    .to_string()
            })
            .collect();
        let roster: Vec<_> = state.players.iter().map(|p| p.name.to_vec()).collect();
        emit(
            json!({"event":"data","clubs":names,"strength":&mana.strength[..],"roster":roster,"squads":mana.clubs.iter().map(|c|c.players.clone()).collect::<Vec<_>>()}),
        );
        checkpoint("start", &state, Some(&rng));
        let mut ui = Headless::new(&state);
        ui.more_seasons = n - 1;
        ui.stop_at = 1000 * n;
        ui.keep_contracts = true;
        let end = season_main_loop(&mut state, &mut rt, &mut rng, &mut ui, load.is_some());
        checkpoint("end", &state, Some(&rng));
        // Archive identifiers follow insertion order, not MANA.DAT club numbers.
        let archive_names: Vec<_> = (0..u8::MAX)
            .map(|i| {
                bmp_formats::font::decode_cp437(rt.archive.club_name(i))
                    .trim_end_matches(['_', ' '])
                    .to_string()
            })
            .collect();
        emit(json!({"event":"archive_names","clubs":archive_names}));
        for a in rt.archive.seasons() {
            let finals: Vec<_> = (0..4).map(|c| a.cup_winner(c)).collect();
            let tables: Vec<Vec<_>> = a
                .tables
                .iter()
                .map(|t| {
                    t.iter()
                        .map(|r| {
                            (
                                r.club,
                                r.played,
                                r.won,
                                r.drawn,
                                r.lost,
                                r.goals_for,
                                r.goals_against,
                                r.points,
                            )
                        })
                        .collect()
                })
                .collect();
            emit(
                json!({"event":"archive","year":a.year,"champion":a.champion(),"winners":finals,"tables":tables,"transfers":a.transfers.iter().map(|t|(t.career,t.from,t.to,t.fee,t.loan)).collect::<Vec<_>>(),"euro":format!("{:?}",a.euro),"dfb":format!("{:?}",a.dfb)}),
            );
        }
        emit(
            json!({"event":"summary","seasons":ui.final_rows.len(),"turns":ui.turns,"game_over":ui.game_over,"end":format!("{end:?}"),"finances":format!("{:?}",ui.finance),"transitions":ui.season_end}),
        );
    }
}
