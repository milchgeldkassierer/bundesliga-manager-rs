//! Source cell -> orientation, shape and gait. All points live INSIDE
//! the original 12 x 11 cell at 4x. They cannot move the scene anchor.
use super::*;

pub(super) fn decode(id: u16, role: usize) -> Man {
    let v = motion::base(id);
    let left = if id < 118 {
        id % 59 >= 34
    } else {
        (132..=139).contains(&id)
    };
    let face = match v {
        1 | 2 => 7,
        6..=9 => 1,
        26 | 27 | 31..=33 => 2,
        28..=30 => 6,
        _ => 0,
    };
    let act = match v {
        1..=9 | 28..=33 => Action::Run,
        15..=18 => Action::Kick,
        10 | 11 => Action::Slide,
        12..=14 | 22..=24 => Action::Dive,
        19 | 20 => Action::Header,
        26 => Action::Arms,
        27 => Action::Cheer,
        _ => Action::Stand,
    };
    let phase = match v {
        0..=8 => 2 - v % 3,
        28..=33 => (v - 28) % 3,
        _ => 0,
    };
    Man {
        id,
        role,
        act,
        face: if left { (12 - face) % 8 } else { face },
        phase: phase as f32,
        ..Man::default()
    }
}

pub(super) fn marker(m: Man) -> Option<&'static str> {
    Some(match m.act {
        Action::Kick => "Beinpose",
        Action::Header => "Sprungpose",
        Action::Dive => "Flug-/Bodenpose",
        Action::Slide => "Grätschpose",
        Action::Arms => "Arme seitlich",
        Action::Cheer => "Arme oben",
        _ => return None,
    })
}
pub(super) fn prepare(m: &mut Man, prev: Option<&Key>, next: Option<&Key>) {
    let v = motion::base(m.id);
    // Cell zero is both the standing player and the last diagonal step.
    // Only the two neighbouring diagonal cells can disambiguate it.
    if v == 0
        && [prev, next].into_iter().flatten().any(|k| {
            matches!(motion::base(k.id), 1 | 2) && figures::flip(k.man) == figures::flip(*m)
        })
    {
        m.act = Action::Run;
        m.face = if figures::flip(*m) { 5 } else { 7 };
    }
    m.moving = m.act == Action::Run;
}

// Some hand-edited scenes play the same set of three run cells in
// ascending order, others in descending order. The middle cell shows
// the widest split in both. Anchor the stance there and select the leg
// order from the observed cycle, without retiming any source cell.
#[derive(Clone, Copy, Default)]
pub(super) struct Stride {
    pub phase: usize,
    pub near: bool,
    reach: i32,
}
pub(super) fn stride(k: &Key, prev: Option<&Key>, next: Option<&Key>) -> Stride {
    let m = k.man;
    if !m.moving {
        return Stride::default();
    }
    let same = |p: &&Key| p.man.moving && p.man.face == m.face;
    let prev = prev.filter(same);
    if let Some(p) = prev.filter(|p| p.id == k.id) {
        return p.stride;
    }
    let next = next.filter(|p| p.man.act == Action::Run && p.man.face == m.face);
    let cell = m.phase as usize;
    let other = prev.map(|p| p.man.phase as usize);
    let phase = if cell == 1 || motion::base(k.id) == 9 {
        0
    } else if other == Some(1) {
        1
    } else if other.is_some() || next.is_some_and(|p| p.man.phase == 1.) {
        2
    } else {
        1
    };
    let near = prev.is_some_and(|p| p.stride.near ^ (phase == 0 && p.stride.phase != 0));
    // For slow runs shorten only the local stride. No correction of the
    // scene position and no extension towards the ball. A held key stays put.
    let reach = if phase == 0 {
        next.or(prev)
            .map_or(10, |p| (distance(k.at, p.at) as f32).sqrt().round() as i32)
            .clamp(5, 12)
    } else {
        prev.map_or(9, |p| p.stride.reach)
    };
    Stride { phase, near, reach }
}

pub(super) fn compatible(a: Man, b: Man) -> bool {
    if a.face != b.face || a.role != b.role || a.act != b.act {
        return false;
    }
    let (u, v) = (motion::base(a.id), motion::base(b.id));
    match a.act {
        Action::Run => u != v,
        Action::Dive | Action::Header | Action::Slide | Action::Kick => u.abs_diff(v) == 1,
        _ => false,
    }
}

fn run(m: Man, stride: Stride) -> Pose {
    // Landing, support and push-off with the opposite arm forward. The
    // shoulders rotate across the hips, with at most two pixels of bounce.
    let phase = stride.phase;
    let (lateral, depth) = match m.face {
        2 => (0, 4),
        6 => (0, -4),
        1 | 3 => (3, 3),
        5 | 7 => (3, -3),
        _ => (4, 0),
    };
    let bob = [0, 1, -1][phase];
    let lean = if lateral == 0 { 0 } else { 3 };
    let mut b = Pose {
        hip: (23, 23 + bob),
        neck: (23 + lean, 11 + bob),
        head: (23 + lean + lateral / 3, 6 + bob),
        ..Pose::default()
    };
    let forward = usize::from(stride.near);
    let point = |k: usize, (x, y): Pt, spread: i32| {
        let sign = 2 * k as i32 - 1;
        (
            23 + x * lateral / 4 + sign * spread,
            (y + x * depth / 12).clamp(2, 40),
        )
    };
    for k in 0..2 {
        let front = k == forward;
        let gap = if lateral == 4 { 1 } else { 4 };
        let (knee, foot, elbow, hand) = if front {
            [
                (
                    (4 + stride.reach / 3, 30),
                    (stride.reach, 40),
                    (-4, 19),
                    (-1, 25),
                ),
                ((4, 32), (0, 40), (-1, 20), (5, 23)),
                ((0, 30), (-stride.reach.min(9), 37), (6, 18), (11, 14)),
            ][phase]
        } else {
            [
                ((-4, 30), (-12, 33), (9, 18), (14, 12)),
                ((2, 30), (-7, 28), (6, 20), (11, 18)),
                ((8, 26), (4, 33), (-3, 18), (0, 24)),
            ][phase]
        };
        b.feet[k] = point(k, foot, gap);
        b.knees[k] = point(k, knee, gap);
        b.elbows[k] = point(k, elbow, gap + 2);
        b.hands[k] = point(k, hand, gap + 1);
        if lateral == 0 {
            // The receding foot is foreshortened in the end-on views.
            b.feet[k].1 = if front { [39, 40, 37] } else { [34, 31, 34] }[phase]
                + depth.signum() * if front { 1 } else { -1 };
            b.hands[k].1 = if front { [24, 22, 17] } else { [16, 19, 24] }[phase];
        }
    }
    b
}
// Both prone sequences have explicit launch, flight and ground images.
// They never acquire a ball target or an inferred catch.
fn low(v: u16) -> Pose {
    let mut b = match v {
        10 => Pose {
            hip: (21, 29),
            neck: (28, 19),
            head: (31, 14),
            knees: [(14, 32), (30, 33)],
            feet: [(6, 29), (39, 39)],
            elbows: [(19, 15), (35, 22)],
            hands: [(21, 8), (42, 20)],
            prone: false,
        },
        11 => Pose {
            hip: (18, 33),
            neck: (19, 21),
            head: (22, 16),
            knees: [(12, 31), (28, 36)],
            feet: [(5, 32), (39, 39)],
            elbows: [(14, 15), (24, 30)],
            hands: [(11, 8), (26, 37)],
            prone: false,
        },
        12 | 22 => Pose {
            hip: (19, 26),
            neck: (28, 16),
            head: (32, 12),
            knees: [(12, 33), (22, 32)],
            feet: [(6, 39), (16, 39)],
            elbows: [(24, 9), (35, 19)],
            hands: [(21, 4), (40, 22)],
            prone: false,
        },
        13 | 23 => Pose {
            hip: (19, 27),
            neck: (31, 23),
            head: (36, 22),
            knees: [(13, 23), (11, 30)],
            feet: [(4, 26), (5, 36)],
            elbows: [(29, 14), (36, 31)],
            hands: [(32, 8), (43, 30)],
            prone: true,
        },
        _ => Pose {
            hip: (19, 35),
            neck: (31, 35),
            head: (37, 36),
            knees: [(12, 33), (11, 37)],
            feet: [(4, 30), (4, 39)],
            elbows: [(34, 30), (36, 40)],
            hands: [(42, 32), (42, 39)],
            prone: true,
        },
    };
    match v {
        22 => {
            b.elbows = [(20, 14), (32, 24)];
            b.hands = [(14, 11), (34, 31)];
        }
        23 => {
            b.feet = [(7, 12), (5, 31)];
            b.knees = [(11, 20), (12, 31)];
            b.elbows = [(29, 17), (33, 33)];
            b.hands = [(29, 11), (33, 40)];
        }
        24 => {
            b.elbows = [(34, 31), (34, 39)];
            b.hands = [(41, 28), (41, 36)];
        }
        _ => {}
    }
    b
}
pub(super) fn body(m: Man, stride: Stride) -> Pose {
    let v = motion::base(m.id);
    if m.act == Action::Run {
        return run(m, stride);
    }
    if matches!(v,10..=14|22..=24) {
        return low(v);
    }
    let mut b = figures::pose(Man {
        act: Action::Stand,
        ..m
    });
    match v {
        15..=18 => {
            let j = (v - 15) as usize;
            b.hip = (23, 23);
            b.neck = ([(24, 11), (25, 12), (21, 11), (23, 11)])[j];
            b.head = add(b.neck, (1, -5));
            b.knees = [
                [(21, 32), (26, 31)],
                [(19, 31), (26, 32)],
                [(19, 31), (31, 28)],
                [(23, 32), (31, 27)],
            ][j];
            b.feet = [
                [(20, 40), (27, 40)],
                [(14, 37), (26, 40)],
                [(15, 40), (39, 35)],
                [(21, 40), (24, 33)],
            ][j];
            b.elbows = [(18, 18), (30, 17)];
            b.hands = if j == 0 {
                [(19, 24), (30, 24)]
            } else {
                [(13, 23), (36, 20)]
            };
        }
        19 | 20 => {
            b.hip = (22, 21);
            b.neck = (24, 10);
            b.head = if v == 19 { (25, 5) } else { (27, 5) };
            b.elbows = [(15, 14), (31, 15)];
            b.hands = [(11, 18), (33, 21)];
            b.knees = [(19, 29), (27, 28)];
            b.feet = if v == 19 {
                [(16, 36), (26, 37)]
            } else {
                [(18, 37), (23, 34)]
            };
        }
        26 | 27 => b = figures::pose(m),
        _ => {}
    }
    b
}

pub(super) fn between(a: Pose, b: Pose, t: f32) -> Pose {
    let pair = |u: [Pt; 2], v: [Pt; 2]| std::array::from_fn(|j| lerp(u[j], v[j], t));
    Pose {
        hip: lerp(a.hip, b.hip, t),
        neck: lerp(a.neck, b.neck, t),
        head: lerp(a.head, b.head, t),
        feet: pair(a.feet, b.feet),
        knees: pair(a.knees, b.knees),
        hands: pair(a.hands, b.hands),
        elbows: pair(a.elbows, b.elbows),
        prone: if t < 0.5 { a.prone } else { b.prone },
    }
}
pub(super) fn overlay(dst: &mut Canvas, k: Key) {
    let b = k.pose;
    let at = |(x, y): Pt| add(k.at, (if figures::flip(k.man) { 47 - x } else { x }, y));
    let color = if k.next.is_some() {
        [98, 249, 230]
    } else {
        [255, 195, 82]
    };
    let mut bone = |p, q| dst.line(at(p), at(q), color);
    bone(b.head, b.neck);
    bone(b.neck, b.hip);
    for j in 0..2 {
        bone(b.neck, b.elbows[j]);
        bone(b.elbows[j], b.hands[j]);
        bone(b.hip, b.knees[j]);
        bone(b.knees[j], b.feet[j]);
    }
    for p in [b.head, b.hip, b.feet[0], b.feet[1], b.hands[0], b.hands[1]] {
        let (x, y) = at(p);
        dst.rect(x - 1, y - 1, 3, 3, [255, 249, 214]);
    }
}
