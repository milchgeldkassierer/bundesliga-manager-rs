//! A stable admission order per half. Capacity is the number of drawable
//! seats, excluding stairs, tunnels and tiers covered by the architecture.
use super::*;

pub(super) struct Seats {
    taken: [[bool; 160]; 12],
    pub moving: Vec<(i32, i32, u32)>,
}
impl Seats {
    pub fn occupied(&self, x: i32, row: i32) -> bool {
        self.taken[row as usize][(x / 8).clamp(0, 159) as usize]
    }
    fn available(v: Venue, x: i32, row: i32) -> bool {
        let y = 10 + row * 10;
        let profile = v.profile();
        let spacing = profile
            .as_deref()
            .and_then(|p| p.stand.as_ref())
            .map_or(196, |g| g.aisle_spacing());
        let aisle = (x - 52)
            .rem_euclid(spacing)
            .min((52 - x).rem_euclid(spacing));
        if y >= 60 && aisle < if y <= 80 { 23 } else { 18 } {
            return false;
        }
        if let Some(g) = profile.as_deref().and_then(|p| p.stand.as_ref()) {
            return g.available(x, row);
        }
        if v.club.is_some() || v.arena().is_some() {
            return matches!(row, 3 | 6..=11);
        }
        match v.size {
            0 => y >= 110,
            1 => y >= 90 && x % 160 >= 8,
            2 => y <= 40 || y >= 70,
            _ => y <= 30 || (y >= 80 && x % 98 >= 9),
        }
    }
    pub fn new(v: Venue) -> Self {
        let mut seats = Self {
            taken: [[false; 160]; 12],
            moving: Vec::new(),
        };
        for side in 0..2 {
            let mut list = Vec::new();
            for row in 0..12 {
                for col in side * 80..side * 80 + 80 {
                    let x = col * 8 + 4;
                    if !Self::available(v, x, row) {
                        continue;
                    }
                    let local = if side == 0 { col } else { 159 - col };
                    let group = hash((local / 5 + row / 2 * 47 + side * 1009) as u32);
                    let seed = hash((col + row * 271 + 18) as u32);
                    // Fan ends and front rows first. Groups occupy neighbouring
                    // seats, with a little variation along their edges.
                    let score = if row < 5 { 1000 } else { 0 }
                        + local * 3
                        + (11 - row) * 14
                        + (group % 156) as i32
                        + (seed % 34) as i32;
                    list.push((score, col, row, seed));
                }
            }
            list.sort_unstable();
            let count = (list.len() * v.fill.min(100) as usize + 50) / 100;
            for &(_, col, row, q) in &list[..count] {
                seats.taken[row as usize][col as usize] = true;
                let x = col * 8 + 4;
                let y = 10 + row * 10;
                if y >= 90
                    && hash(q) % 100
                        < if v.final_match {
                            32
                        } else if v.derby {
                            27
                        } else {
                            17
                        }
                {
                    seats.moving.push((x, y, q));
                }
            }
        }
        if v.supporter_blocks {
            seats.moving.sort_unstable_by_key(|&(_,y,_)| y);
        }
        seats
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_groups_and_empty_decks() {
        for size in 0..4 {
            for competition in Competition::ALL {
                let mut v = Venue {
                    size,
                    competition,
                    final_match: competition != Competition::Liga,
                    fill: 0,
                    ..Default::default()
                };
                let mut old = Seats::new(v);
                assert!(old.moving.is_empty());
                let capacity = Seats::new(Venue { fill: 100, ..v })
                    .taken
                    .iter()
                    .flatten()
                    .filter(|&&b| b)
                    .count();
                assert!(capacity > 100);
                for fill in [1, 25, 50, 75, 99, 100] {
                    v.fill = fill;
                    let new = Seats::new(v);
                    let mut sides = [0i32; 2];
                    for (r, row) in new.taken.iter().enumerate() {
                        for (i, &now) in row.iter().enumerate() {
                            assert!(!old.taken[r][i] || now);
                            if fill <= 50 && r < 5 {
                                assert!(!now);
                            }
                            sides[i / 80] += now as i32;
                        }
                    }
                    assert!(
                        ((sides[0] + sides[1]) * 100 - capacity as i32 * fill as i32).abs() <= 100
                    );
                    if v.final_match {
                        assert!(sides[0] == sides[1]);
                    }
                    for &(x, y, _) in &new.moving {
                        assert!(new.occupied(x, y / 10 - 1));
                    }
                    old = new;
                }
            }
        }
    }
}
