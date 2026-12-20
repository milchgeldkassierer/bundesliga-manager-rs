//! Pure presentation decisions. Use the already sorted table and completed finals.
use super::live_match::{managers_of, scene_venue};
use crate::{
    hd::pixel2::{
        Competition,
        movement::flow::title::{Award, Show},
    },
    host::{Host, Run},
};
use bmp_game::{archive::final_decided, league_layout::layout, runtime::Runtime, state::GameState};

pub(super) fn champion(state: &GameState) -> Option<u8> {
    let l = layout();
    let teams = &state.league_teams[0][..usize::from(l.team_count[0])];
    let points = |t: u8| {
        let row = &state.team_tables[usize::from(t)];
        u16::from(row.points[0]) + u16::from(row.points[1])
    };
    let left = |t: u8| {
        let row = &state.team_tables[usize::from(t)];
        l.round_count[0].saturating_sub(row.played[0].saturating_add(row.played[1]))
    };
    let leader = teams[0];
    let complete = teams.iter().all(|&t| left(t) == 0);
    (complete
        || teams[1..].iter().all(|&t| {
            points(leader) > points(t) + u16::from(left(t)) * u16::from(l.points_per_win)
        }))
    .then_some(leader)
}

fn present(
    host: &mut Host,
    state: &GameState,
    rt: &Runtime,
    teams: [u8; 2],
    side: usize,
    comp: u8,
    chance: bool,
) -> Run<()> {
    let team = teams[side];
    if !host.mod2026
        || !host.hd.modern
        || host.hd.classic_scene
        || !host.hd.options.titles
        || host.auto_play
        || managers_of(state, team).next().is_none()
    {
        return Ok(());
    }
    let [home, away] = teams;
    let venue = scene_venue(state, rt, home, away, comp, None, host.hd.options).at_minute(90);
    let cup = venue.competition;
    let triple = matches!(
        cup,
        Competition::Liga | Competition::Dfb | Competition::Champions
    ) && champion(state) == Some(team)
        && (cup == Competition::Dfb || rt.archive.current_winner(0) == Some(team))
        && (cup == Competition::Champions || rt.archive.current_winner(1) == Some(team));
    let seed = bmp_game::scene_gen::seed_of(state.day_counter, teams, comp.into());
    let kits = bmp_game::scene_kits::match_colours(state, home, away);
    let mut show = Show::new(venue, kits, Award { cup, triple }, side, seed, None);
    if !chance {
        show.time = show.whistle + 0.01
    }
    let name = bmp_formats::font::decode_cp437(state.clubs[usize::from(team)].name());
    host.celebrate_title(show, &name)
}

pub(super) fn league(host: &mut Host, state: &GameState, rt: &Runtime) -> Run<()> {
    let Some(team) = champion(state) else {
        return Ok(());
    };
    let Some(round) = state.competition_rounds[0]
        .checked_sub(1)
        .and_then(|n| state.league_results[0].get(n as usize))
    else {
        return Ok(());
    };
    for (i, &pair) in state.matchday_pairings[0]
        .iter()
        .take(layout().team_count[0] as usize / 2)
        .enumerate()
    {
        if let Some(side) = pair.iter().position(|&id| id == team) {
            let score = &round[i * 2..i * 2 + 2];
            if score[0] >= bmp_game::league::NOT_PLAYED
                || pair.contains(&bmp_game::league::NO_MATCH)
            {
                continue;
            }
            return present(
                host,
                state,
                rt,
                pair,
                side,
                0,
                score[side] > score[1 - side],
            );
        }
    }
    // A postponed fixture elsewhere can settle the title without the leader playing.
    if let Some(last) = bmp_game::league_stats::played_matches(state, 0)
        .iter()
        .rev()
        .find(|m| m.home == team || m.away == team)
    {
        return present(
            host,
            state,
            rt,
            [last.home, last.away],
            usize::from(last.away == team),
            0,
            false,
        );
    }
    Ok(())
}

pub(super) fn cups(host: &mut Host, state: &GameState, rt: &Runtime, mask: u8) -> Run<()> {
    for c in 0..4u8 {
        if !final_decided(state, rt, mask, c) {
            continue;
        }
        let index = usize::from(c) * 16;
        let [h, a] = state.cup_results[index];
        if h % 10 == a {
            continue;
        }
        let side = usize::from(a > h % 10);
        present(
            host,
            state,
            rt,
            state.cup_pairings[index],
            side,
            10 + c,
            h < 20,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_title_when_rival_can_still_draw_level() {
        let prev = layout();
        bmp_game::league_layout::set_layout(&bmp_game::league_layout::MOD2026);
        let mut state = GameState::zeroed();
        for t in 0..18 {
            state.league_teams[0][t] = t as u8;
            state.team_tables[t].played = [17, 16, 0, 0];
        }
        state.team_tables[0].points[0] = 63;
        state.team_tables[1].points[0] = 60;
        assert_eq!(champion(&state), None);
        state.team_tables[0].points[0] = 64;
        assert_eq!(champion(&state), Some(0));
        state.team_tables[1].played[1] = 15;
        assert_eq!(champion(&state), None);
        for t in &mut state.team_tables {
            t.played = [17, 17, 0, 0];
        }
        state.team_tables[1].points[0] = 64;
        assert_eq!(champion(&state), Some(0));
        bmp_game::league_layout::set_layout(prev);
    }
}
