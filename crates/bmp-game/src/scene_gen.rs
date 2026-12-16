//! MOD2026 (PRD R38): goal scenes the port makes itself. The original ships 42 scenes of a
//! goal and 42 of a miss; a season shows each of them many times. A mod game plays, for a
//! part of its chances, a scene put together from building blocks instead: a way to the
//! shot (a run, a through pass, a cross, a corner, a free kick, a long shot, a pass back
//! from the goal line, a lob, a rebound, a keeper's mistake) and an end (goal, save, wide,
//! over, post). Not part of the original.
//!
//! A made scene is an ordinary [`Scene`]: all 22 players, the referee, the ball with its
//! shadow and the two goals in every frame, in the cells and the order of the shipped
//! scenes, with the red side attacking the right goal. The scene player mirrors it for the
//! away side and plays it like a file. The measures (running two pixels a frame, the run
//! cycles, the ball's offsets, the keeper's dives, the camera) are those of the shipped
//! scenes (`docs/mod2026/CHANGES.md`).
//!
//! The random numbers come from a generator of this module that the caller seeds: the
//! game's own random numbers are not touched.

use bmp_formats::tore::{Frame, OBJECTS_PER_FRAME, PITCH_TOP, Scene, SceneObject};

/// A point of the pitch: where a player's feet or the ball touch the ground. `x` is the
/// column of the pitch picture, `y` the row below the top of the scene's strip.
#[derive(Clone, Copy, Debug, PartialEq)]
struct P {
    x: f32,
    y: f32,
}

const fn p(x: f32, y: f32) -> P {
    P { x, y }
}

impl P {
    fn add(self, dx: f32, dy: f32) -> P {
        p(self.x + dx, self.y + dy)
    }

    /// The point at share `t` of the way to `to`.
    fn towards(self, to: P, t: f32) -> P {
        p(self.x + (to.x - self.x) * t, self.y + (to.y - self.y) * t)
    }
}

/// The way from `a` to `b` as a player runs it: the pitch is seen from the side, a row is
/// twice as far as a column.
fn way(a: P, b: P) -> f32 {
    ((a.x - b.x).powi(2) + (2.0 * (a.y - b.y)).powi(2)).sqrt()
}

/// The posts of the right goal on the ground, the upper and the lower one. The goal line
/// runs through them, half a row down per column.
const POST_UP: P = p(294.0, 28.0);
const POST_DOWN: P = p(314.0, 38.0);
/// The last column of the pitch picture a ball in the net lies in.
const NET_END: f32 = 316.0;
/// Where the keeper of the blue side stands, and the one of the red side.
const KEEPER_SPOT: P = p(304.0, 34.0);
const OWN_KEEPER_SPOT: P = p(17.0, 42.0);
/// The corner of the pitch above the right goal.
const CORNER: P = p(258.0, 10.5);
/// The rows of the pitch a player may stand in.
const TOP: f32 = 11.0;
const BOTTOM: f32 = 75.0;
/// The widest view: the window is 182 of the 320 columns and 96 of the 112 rows.
const CAMERA_X_MAX: i32 = 138;
const CAMERA_Y_MAX: i32 = 16;
/// The columns and rows of the window the camera keeps the ball's cell in: while the ball is
/// between them the camera has no reason to move. The shipped scenes let it run from column
/// 47 to column 147 of the window and mostly between the rows 51 and 75.
const VIEW_COLUMNS: (i32, i32) = (47, 147);
const VIEW_ROWS: (i32, i32) = (51, 75);
/// The column of the window the ball starts in, and the way to the goal that is too short for
/// a move of the camera: it then stands at the goal from the start, as in 8 of the shipped
/// scenes.
const VIEW_START: i32 = 100;
const SHORT_WAY: i32 = 14;
/// The fastest the camera moves, in pixels a frame, along the pitch and across it.
const CAMERA_FASTEST: (i32, i32) = (6, 2);

/// The speeds, in pixels a frame.
const RUN: f32 = 2.2;
const SPRINT: f32 = 2.7;
const JOG: f32 = 1.4;
const PASS: f32 = 4.5;
const SHOT: f32 = 6.5;

/// The cells of the sheet. A pose is the same figure for both sides; the blue side's cell is
/// the pose plus [`SIDE_CELLS`].
const SIDE_CELLS: u16 = 59;
const STAND_RIGHT: u16 = 0;
const STAND_LEFT: u16 = 58;
const RUN_RIGHT: [u16; 3] = [5, 4, 3];
const RUN_RIGHT_DOWN: [u16; 3] = [8, 7, 6];
const RUN_RIGHT_UP: [u16; 3] = [2, 1, 0];
const RUN_LEFT: [u16; 3] = [53, 54, 55];
const RUN_LEFT_DOWN: [u16; 3] = [50, 51, 52];
const RUN_LEFT_UP: [u16; 3] = [56, 57, 58];
const RUN_UP: [u16; 3] = [28, 29, 30];
const RUN_DOWN: [u16; 3] = [31, 32, 33];
/// The header of a player who faces right: the jump and the hang.
const HEADER: [u16; 2] = [19, 20];
/// The arms thrown up.
const CHEER: u16 = 27;
/// The blue keeper's dive towards the upper post and towards the lower post; the last pose
/// lies on the ground.
const DIVE_UP: [u16; 3] = [46, 45, 44];
const DIVE_DOWN: [u16; 3] = [12, 13, 14];
/// The referee: standing, and his run to the right.
const REFEREE_STAND: u16 = 118;
const REFEREE_RUN: [u16; 3] = [121, 122, 123];
/// The ball's three turns and its shadow.
const BALL: [u16; 3] = [142, 143, 144];
const SHADOW: u16 = 145;
const LEFT_GOAL: u16 = 1000;
const RIGHT_GOAL: u16 = 1024;
/// The row the two goals take in a frame's order: players above it are drawn behind them.
const GOAL_ORDER_ROW: u8 = 28;

/// The players of a side by their place in [`Play::actors`]: keeper, four defenders, three
/// midfielders, three forwards; then the same for the blue side, then the referee.
const RED: usize = 0;
const BLUE: usize = 11;
const REFEREE: usize = 22;
const KEEPER: usize = BLUE;

/// The name the right click in the live match shows for a made scene.
const AUTHOR: &[u8] = b"MOD 2026\0";

/// The module's random numbers (xorshift): cheap, repeatable, and apart from the game's.
struct Dice(u32);

impl Dice {
    /// The generator for `seed`; seeds that differ by a little give streams that differ
    /// by a lot.
    fn seeded(seed: u32) -> Dice {
        // The finalizer of MurmurHash3; xorshift must not start at 0.
        let mut x = seed ^ 0x9e37_79b9;
        x ^= x >> 16;
        x = x.wrapping_mul(0x85eb_ca6b);
        x ^= x >> 13;
        x = x.wrapping_mul(0xc2b2_ae35);
        x ^= x >> 16;
        Dice(x | 1)
    }

    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// A number below `n`.
    fn below(&mut self, n: u32) -> u32 {
        (self.next() >> 8) % n.max(1)
    }

    /// A number between `lo` and `hi`.
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * (self.below(1001) as f32 / 1000.0)
    }

    fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent
    }

    fn either(&mut self) -> bool {
        self.chance(50)
    }
}

/// One player or the referee: where he is at which frame, and the poses that are not those
/// of his running.
struct Actor {
    /// 0 the red side, 1 the blue side, 2 the referee.
    side: u8,
    /// The frames at which he is at a point, in order; between two he moves evenly.
    keys: Vec<(i32, P)>,
    /// Poses for the frames `from..to`.
    poses: Vec<(i32, i32, u16)>,
}

impl Actor {
    fn new(side: u8, at: P) -> Actor {
        Actor {
            side,
            keys: vec![(0, at)],
            poses: Vec::new(),
        }
    }

    fn last(&self) -> (i32, P) {
        self.keys[self.keys.len() - 1]
    }

    fn at(&self, f: i32) -> P {
        let mut before = self.keys[0];
        for &key in &self.keys {
            if key.0 >= f {
                if key.0 == before.0 || f <= before.0 {
                    return if f <= before.0 { before.1 } else { key.1 };
                }
                let t = (f - before.0) as f32 / (key.0 - before.0) as f32;
                return before.1.towards(key.1, t);
            }
            before = key;
        }
        before.1
    }

    /// Puts him somewhere else from the first frame on.
    fn place(&mut self, at: P) {
        self.keys = vec![(0, at)];
    }

    /// Stays where he is until frame `f`.
    fn wait(&mut self, f: i32) {
        let (last, at) = self.last();
        if f > last {
            self.keys.push((f, at));
        }
    }

    /// Runs on to `to` at `speed`; returns the frame he arrives at.
    fn run(&mut self, to: P, speed: f32) -> i32 {
        let (last, at) = self.last();
        let frames = (way(at, to) / speed).ceil().max(1.0) as i32;
        self.keys.push((last + frames, to));
        last + frames
    }

    /// Runs on to `to` so that he arrives at frame `f` (at once, where that is too late).
    fn arrive(&mut self, to: P, f: i32) -> i32 {
        let (last, _) = self.last();
        let f = f.max(last + 1);
        self.keys.push((f, to));
        f
    }

    fn pose(&mut self, from: i32, to: i32, pose: u16) {
        self.poses.push((from, to, pose));
    }
}

/// A stretch of the ball's way.
enum Ball {
    /// At the feet of actor `actor` from frame `from` on.
    Carried { actor: usize, from: i32 },
    /// From `a` (at height `rise`) at frame `from` to `b` (on the ground, or at height
    /// `fall`) at frame `to`, `apex` high in between.
    Fly {
        from: i32,
        to: i32,
        a: P,
        b: P,
        rise: f32,
        fall: f32,
        apex: f32,
    },
}

/// A scene in the making.
struct Play {
    actors: Vec<Actor>,
    ball: Vec<Ball>,
    /// The frame of the goal's cheer and the frame of the miss's groan.
    cheer: Option<i32>,
    groan: Option<i32>,
    /// The last frame.
    end: i32,
}

/// How a chance that is no goal ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Goal,
    Saved,
    Wide,
    Over,
    Post,
}

/// The ways to the shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Solo,
    ThroughPass,
    Cross,
    Corner,
    FreeKick,
    LongShot,
    CutBack,
    Lob,
    Rebound,
    KeeperError,
}

impl Kind {
    /// The kind of this name, for the preview tool.
    pub fn named(name: &str) -> Option<Kind> {
        KINDS
            .into_iter()
            .find(|k| format!("{k:?}").eq_ignore_ascii_case(name))
    }
}

/// All kinds, for the draw and the tests.
pub const KINDS: [Kind; 10] = [
    Kind::Solo,
    Kind::ThroughPass,
    Kind::Cross,
    Kind::Corner,
    Kind::FreeKick,
    Kind::LongShot,
    Kind::CutBack,
    Kind::Lob,
    Kind::Rebound,
    Kind::KeeperError,
];

impl Play {
    /// The 22 players at their places and the referee, a little different every time.
    fn lineup(dice: &mut Dice) -> Play {
        let mut actors = Vec::with_capacity(REFEREE + 1);
        let mut put = |side: u8, x: f32, y: f32, dice: &mut Dice| {
            let at = p(
                x + dice.range(-9.0, 9.0),
                (y + dice.range(-4.0, 4.0)).clamp(TOP + 1.0, BOTTOM - 1.0),
            );
            actors.push(Actor::new(side, at));
        };
        // The red side: keeper, defenders, midfield, forwards.
        put(0, 0.0, 0.0, dice);
        for y in [20.0, 34.0, 52.0, 66.0] {
            put(0, 95.0, y, dice);
        }
        for y in [24.0, 45.0, 64.0] {
            put(0, 178.0, y, dice);
        }
        for y in [27.0, 44.0, 60.0] {
            put(0, 232.0, y, dice);
        }
        // The blue side.
        put(1, 0.0, 0.0, dice);
        for y in [24.0, 36.0, 50.0, 64.0] {
            put(1, 256.0, y, dice);
        }
        for y in [22.0, 42.0, 62.0] {
            put(1, 214.0, y, dice);
        }
        for y in [28.0, 46.0, 62.0] {
            put(1, 140.0, y, dice);
        }
        put(2, 196.0, 56.0, dice);
        // The keepers stand on their spots.
        actors[RED].place(OWN_KEEPER_SPOT);
        actors[KEEPER].place(KEEPER_SPOT);
        Play {
            actors,
            ball: Vec::new(),
            cheer: None,
            groan: None,
            end: 0,
        }
    }

    fn carry(&mut self, actor: usize, from: i32) {
        self.ball.push(Ball::Carried { actor, from });
    }

    /// The ball flies from `a` at frame `from` to `b` at `speed`; returns its arrival.
    #[allow(clippy::too_many_arguments)]
    fn fly(&mut self, from: i32, a: P, b: P, speed: f32, rise: f32, fall: f32, apex: f32) -> i32 {
        let frames = ((a.x - b.x).hypot(a.y - b.y) / speed).ceil().max(1.0) as i32;
        self.ball.push(Ball::Fly {
            from,
            to: from + frames,
            a,
            b,
            rise,
            fall,
            apex,
        });
        from + frames
    }

    /// Where the ball is at frame `f`: its point on the ground and its height.
    fn ball_at(&self, f: i32) -> (P, f32) {
        let mut now = None;
        for stretch in &self.ball {
            let from = match stretch {
                Ball::Carried { from, .. } | Ball::Fly { from, .. } => *from,
            };
            if from <= f || now.is_none() {
                now = Some(stretch);
            }
        }
        match now {
            Some(&Ball::Carried { actor, .. }) => {
                let at = self.actors[actor].at(f);
                let step = self.actors[actor].at(f + 1).x - at.x;
                let back = at.x - self.actors[actor].at(f - 1).x;
                let left = if step != 0.0 { step < 0.0 } else { back < 0.0 };
                // The ball runs a little ahead of the feet and is pushed on every third frame.
                let lead = 3.0 + (f.rem_euclid(3)) as f32 * 1.5;
                (at.add(if left { -lead } else { lead }, 0.0), 0.0)
            }
            Some(&Ball::Fly {
                from,
                to,
                a,
                b,
                rise,
                fall,
                apex,
            }) => {
                let t = ((f - from) as f32 / (to - from).max(1) as f32).clamp(0.0, 1.0);
                let height = rise + (fall - rise) * t + apex * 4.0 * t * (1.0 - t);
                (a.towards(b, t), height.max(0.0))
            }
            None => (p(160.0, 44.0), 0.0),
        }
    }

    /// The point of the goal line at share `t` between the posts (0 the upper, 1 the lower
    /// one; outside 0..1 beside the goal).
    fn line(t: f32) -> P {
        POST_UP.towards(POST_DOWN, t)
    }

    /// Where a ball that crossed the line at `at` comes to rest in the net: `depth` columns
    /// behind the line, as far as the picture reaches.
    fn net(at: P, depth: f32) -> P {
        p((at.x + depth).min(NET_END), at.y - 1.0)
    }

    /// The shot at frame `f` from `from` (the ball `rise` high) with its `end`, and what the
    /// blue keeper makes of it. Returns the frame the ball is at the goal line.
    fn shoot(&mut self, dice: &mut Dice, f: i32, from: P, rise: f32, speed: f32, end: End) -> i32 {
        let keeper = self.actors[KEEPER].at(f);
        let up = dice.either();
        let corner = if up {
            dice.range(0.12, 0.3)
        } else {
            dice.range(0.7, 0.88)
        };
        let (target, apex, fall) = match end {
            End::Goal => (
                Play::line(corner),
                dice.range(0.0, 3.0),
                dice.range(0.0, 3.0),
            ),
            // The keeper gets to it in front of the line.
            End::Saved => (
                Play::line(if up {
                    dice.range(0.2, 0.4)
                } else {
                    dice.range(0.6, 0.8)
                })
                .add(-4.0, 0.0),
                dice.range(0.0, 2.0),
                dice.range(0.0, 3.0),
            ),
            End::Wide => (
                Play::line(if up {
                    dice.range(-0.5, -0.2)
                } else {
                    dice.range(1.2, 1.5)
                }),
                dice.range(0.0, 3.0),
                dice.range(0.0, 2.0),
            ),
            End::Over => (
                Play::line(dice.range(0.2, 0.8)),
                3.0,
                dice.range(13.0, 17.0),
            ),
            End::Post => (
                if up { POST_UP } else { POST_DOWN }.add(-1.0, 0.0),
                0.0,
                dice.range(1.0, 4.0),
            ),
        };
        let at_line = self.fly(f, from, target, speed, rise, fall, apex);
        // The keeper's dive: towards the ball, or (a goal only) the wrong way; it starts a
        // few frames before the ball is there and ends lying on the ground.
        let wrong = end == End::Goal && dice.chance(30);
        let dive_up = up != wrong;
        let reach = match end {
            End::Saved => 1.0,
            End::Goal | End::Post => dice.range(0.45, 0.7),
            End::Wide | End::Over => dice.range(0.2, 0.5),
        };
        let aim = if dive_up {
            target.towards(POST_UP, 0.0)
        } else {
            target.towards(POST_DOWN, 0.0)
        };
        let aim = if wrong {
            Play::line(if dive_up { 0.2 } else { 0.8 })
        } else {
            aim
        };
        let lands = keeper.towards(p(aim.x - 3.0, aim.y), reach);
        let start = (at_line - 4).max(f + 1);
        let k = &mut self.actors[KEEPER];
        k.wait(start);
        k.arrive(lands, at_line.max(start + 2));
        let poses = if dive_up { DIVE_UP } else { DIVE_DOWN };
        k.pose(start, start + 1, poses[0]);
        k.pose(start + 1, start + 3, poses[1]);
        k.pose(start + 3, i32::MAX, poses[2]);
        match end {
            End::Goal => {
                // Into the net: a few columns behind the line, and there it lies.
                let rest = self.fly(
                    at_line,
                    target,
                    Play::net(target, dice.range(5.0, 8.0)),
                    3.0,
                    fall,
                    0.0,
                    0.0,
                );
                self.cheer = Some(at_line);
                self.end = rest + dice.below(4) as i32 + 11;
            }
            End::Saved => {
                // Held, or pushed back into the pitch.
                if dice.chance(45) {
                    let away = target.add(dice.range(-34.0, -20.0), dice.range(-12.0, 12.0));
                    self.fly(at_line, target, away, 3.5, fall, 0.0, dice.range(2.0, 6.0));
                }
                self.groan = Some(at_line);
                self.end = at_line + 10;
            }
            End::Wide | End::Over => {
                let beyond = target.add(if end == End::Over { 30.0 } else { 16.0 }, 0.0);
                self.fly(at_line, target, beyond, speed, fall, fall * 0.4, 0.0);
                self.groan = Some(at_line);
                self.end = at_line + 9;
            }
            End::Post => {
                let back = target.add(dice.range(-30.0, -16.0), dice.range(-9.0, 9.0));
                self.fly(at_line, target, back, 4.0, fall, 0.0, dice.range(3.0, 7.0));
                self.groan = Some(at_line);
                self.end = at_line + 11;
            }
        }
        at_line
    }

    /// After a goal at frame `f`: the scorer throws his arms up, two team mates run to him.
    fn celebrate(&mut self, scorer: usize, f: i32) {
        let at = self.actors[scorer].at(f + 2);
        let s = &mut self.actors[scorer];
        s.wait(f + 2);
        s.pose(f + 2, i32::MAX, CHEER);
        let mut mates: Vec<usize> = (RED + 5..RED + 11).filter(|&m| m != scorer).collect();
        mates.sort_by(|&a, &b| {
            way(self.actors[a].at(f), at).total_cmp(&way(self.actors[b].at(f), at))
        });
        for (n, &m) in mates.iter().take(2).enumerate() {
            let mate = &mut self.actors[m];
            let (last, _) = mate.last();
            mate.wait(last.max(f + 1));
            let there = mate.run(
                at.add(-7.0 - 6.0 * n as f32, if n == 0 { 3.0 } else { -3.0 }),
                RUN,
            );
            mate.pose(there, i32::MAX, CHEER);
        }
    }

    /// The players without a part move a little with the play, towards `focus`.
    fn drift(&mut self, dice: &mut Dice, busy: &[usize], focus: P) {
        for i in 0..REFEREE {
            if busy.contains(&i) || i == RED || i == KEEPER || self.actors[i].keys.len() > 1 {
                continue;
            }
            if !dice.chance(65) {
                continue;
            }
            let at = self.actors[i].at(0);
            let share = dice.range(0.08, 0.3);
            let to = at.towards(focus, share);
            let to = p(to.x.min(at.x + 26.0), to.y.clamp(TOP + 1.0, BOTTOM - 1.0));
            let a = &mut self.actors[i];
            a.wait(dice.below(12) as i32);
            a.run(to, dice.range(JOG, RUN));
        }
        // The referee follows the play.
        let r = &mut self.actors[REFEREE];
        if r.keys.len() == 1 {
            let at = r.at(0);
            r.wait(dice.below(6) as i32);
            r.run(p((focus.x - 62.0).max(at.x), at.y), JOG);
        }
    }
}

/// The frame `f` of the play as a frame of a scene file.
fn frame_of(play: &Play, f: i32, camera: (i32, i32)) -> Frame {
    let (ball, height) = play.ball_at(f);
    let moving = play.ball_at(f + 1).0 != ball || play.ball_at(f - 1).0 != ball;
    // (order row, tie, object)
    let mut objects: Vec<(f32, u8, SceneObject)> = Vec::with_capacity(OBJECTS_PER_FRAME);
    let object = |x: f32, y: f32, sprite: u16| SceneObject {
        x: x.round().clamp(0.0, 316.0) as u16,
        y: y.round().clamp(0.0, 66.0) as u8,
        y_high: 0,
        sprite,
    };
    for (i, actor) in play.actors.iter().enumerate() {
        let at = actor.at(f);
        let pose = pose_of(actor, i, f, ball);
        let sprite = match actor.side {
            1 => pose + SIDE_CELLS,
            _ => pose,
        };
        // A cell is 12 wide and 11 high; the feet are in its last row, in the middle.
        objects.push((at.y - 10.0, 1, object(at.x - 6.0, at.y - 10.0, sprite)));
    }
    // The ball's picture sits in the middle rows of its cell: 6 rows above the ground point;
    // the shadow one row lower. In the order of a frame it comes right after the players
    // that stand above it.
    let row = ball.y - 10.0;
    objects.push((row, 2, object(ball.x - 2.0, ball.y - 5.0, SHADOW)));
    let turn = if moving {
        BALL[f.rem_euclid(3) as usize]
    } else {
        BALL[2]
    };
    objects.push((row, 3, object(ball.x - 2.0, ball.y - 6.0 - height, turn)));
    let ball_x = (ball.x - 2.0).round().clamp(0.0, 316.0) as u16;
    for sprite in [LEFT_GOAL, RIGHT_GOAL] {
        let goal = SceneObject {
            x: ball_x,
            y: GOAL_ORDER_ROW,
            y_high: 0,
            sprite,
        };
        objects.push((f32::from(GOAL_ORDER_ROW), 4, goal));
    }
    objects.sort_by(|a, b| a.0.round().total_cmp(&b.0.round()).then(a.1.cmp(&b.1)));
    let mut frame = Frame {
        camera_x: camera.0 as u8,
        camera_y: camera.1 as u8,
        objects: [SceneObject::default(); OBJECTS_PER_FRAME],
    };
    for (slot, (_, _, o)) in frame.objects.iter_mut().zip(objects) {
        *slot = o;
    }
    frame
}

/// The pose of `actor` at frame `f`: a set pose, the run cycle of his direction, or
/// standing with the face to the ball.
fn pose_of(actor: &Actor, index: usize, f: i32, ball: P) -> u16 {
    if let Some(&(_, _, pose)) = actor
        .poses
        .iter()
        .rev()
        .find(|&&(from, to, _)| from <= f && f < to)
    {
        return pose;
    }
    let at = actor.at(f);
    let before = actor.at(f - 1);
    let after = actor.at(f + 1);
    let (dx, dy) = if after != at {
        (after.x - at.x, after.y - at.y)
    } else {
        (at.x - before.x, at.y - before.y)
    };
    let turn = f.rem_euclid(3) as usize;
    if actor.side == 2 {
        return if dx.abs() + dy.abs() < 0.3 {
            REFEREE_STAND
        } else {
            REFEREE_RUN[turn]
        };
    }
    if dx.abs() + 2.0 * dy.abs() < 0.3 {
        // The keepers look into the pitch, everybody else at the ball.
        let left = match index {
            RED => false,
            KEEPER => true,
            _ => ball.x < at.x,
        };
        return if left { STAND_LEFT } else { STAND_RIGHT };
    }
    let (ax, ay) = (dx.abs(), 2.0 * dy.abs());
    let cycle = if ay > 2.2 * ax {
        if dy < 0.0 { RUN_UP } else { RUN_DOWN }
    } else if ay > 0.5 * ax {
        match (dx < 0.0, dy < 0.0) {
            (false, false) => RUN_RIGHT_DOWN,
            (false, true) => RUN_RIGHT_UP,
            (true, false) => RUN_LEFT_DOWN,
            (true, true) => RUN_LEFT_UP,
        }
    } else if dx < 0.0 {
        RUN_LEFT
    } else {
        RUN_RIGHT
    };
    cycle[turn]
}

/// One axis of the camera's way through a scene: the position in every frame, from `start`
/// on, between 0 and `max`. `zones` holds for every frame the positions that show the ball
/// well, `speeds` the slowest and the fastest step (a negative one goes back).
///
/// The whole way is known before the first frame, so the track is planned as a whole: of all
/// tracks whose step changes by one pixel a frame at most it is the one that best weighs few
/// changes of the step against staying in the zones. It is made of whole pixels, so nothing is
/// left to round.
fn glide(zones: &[(i32, i32)], start: i32, max: i32, speeds: (i32, i32)) -> Vec<i32> {
    /// What a change of the step costs, against the squared pixels outside of a zone.
    const CHANGE: u32 = 2;
    const NEVER: u32 = u32::MAX;
    let (slowest, fastest) = speeds;
    let steps = (fastest - slowest + 1) as usize;
    let state = |at: i32, step: i32| at as usize * steps + (step - slowest) as usize;
    let states = (max as usize + 1) * steps;
    let outside = |f: usize, at: i32| {
        let (lo, hi) = zones[f];
        let miss = (lo - at).max(at - hi).max(0) as u32;
        miss * miss
    };
    // The cheapest way to be at a place with a step, and the step before it, frame by frame.
    let mut cost = vec![NEVER; states];
    cost[state(start, 0)] = 0;
    let mut before: Vec<Vec<i32>> = Vec::with_capacity(zones.len());
    for f in 1..zones.len() {
        let mut next = vec![NEVER; states];
        let mut from = vec![0; states];
        for at in 0..=max {
            for old in slowest..=fastest {
                let so_far = cost[state(at, old)];
                if so_far == NEVER {
                    continue;
                }
                for step in (old - 1).max(slowest)..=(old + 1).min(fastest) {
                    let to = at + step;
                    if !(0..=max).contains(&to) {
                        continue;
                    }
                    let change = if step == old { 0 } else { CHANGE };
                    let sum = so_far + change + outside(f, to);
                    let s = state(to, step);
                    if sum < next[s] {
                        next[s] = sum;
                        from[s] = old;
                    }
                }
            }
        }
        cost = next;
        before.push(from);
    }
    // Back from the cheapest end.
    let end = (0..states).min_by_key(|&s| cost[s]).unwrap_or(0);
    let mut at = (end / steps) as i32;
    let mut step = (end % steps) as i32 + slowest;
    let mut track = vec![at];
    for from in before.iter().rev() {
        let old = from[state(at, step)];
        at -= step;
        step = old;
        track.push(at);
    }
    track.reverse();
    track
}

/// The camera of the play in every frame up to `end`: the column and the row of the pitch
/// picture at the window's upper left corner. It does not hang on the ball, which hops at the
/// feet of a player, but glides to the goal and is there when the ball is.
fn camera_of(play: &Play, end: i32) -> Vec<(i32, i32)> {
    let clamp = |v: i32, max: i32| v.clamp(0, max);
    // It stands at the goal a moment before the ball crosses the line.
    let at_goal = play.cheer.or(play.groan).unwrap_or(end) - 2;
    // The ball's cell on the ground: the camera leaves a high ball to fly.
    let cells: Vec<(i32, i32)> = (0..=end)
        .map(|f| {
            let (ball, _) = play.ball_at(f);
            (
                (ball.x - 2.0).round() as i32,
                (ball.y - 6.0).round() as i32 + i32::from(PITCH_TOP),
            )
        })
        .collect();
    let zone = |cell: i32, view: (i32, i32), max: i32| {
        (clamp(cell - view.1, max), clamp(cell - view.0, max))
    };
    let columns: Vec<(i32, i32)> = (0..)
        .zip(&cells)
        .map(|(f, &(x, _))| {
            if f < at_goal {
                zone(x, VIEW_COLUMNS, CAMERA_X_MAX)
            } else {
                (CAMERA_X_MAX, CAMERA_X_MAX)
            }
        })
        .collect();
    let rows: Vec<(i32, i32)> = cells
        .iter()
        .map(|&(_, y)| zone(y, VIEW_ROWS, CAMERA_Y_MAX))
        .collect();
    let mut x = clamp(cells[0].0 - VIEW_START, CAMERA_X_MAX);
    if CAMERA_X_MAX - x <= SHORT_WAY {
        x = CAMERA_X_MAX;
    }
    let (along, across) = CAMERA_FASTEST;
    let x = glide(&columns, x, CAMERA_X_MAX, (0, along));
    let y = glide(&rows, rows[0].0, CAMERA_Y_MAX, (-across, across));
    x.into_iter().zip(y).collect()
}

/// The finished play as a scene.
fn scene_of(play: &Play) -> Scene {
    let end = play.end.clamp(12, 120);
    let frames = (0..)
        .zip(camera_of(play, end))
        .map(|(f, camera)| frame_of(play, f, camera))
        .collect();
    let sound = |f: Option<i32>| f.map_or(0xff, |f| f.clamp(0, end) as u8);
    Scene {
        // Sound 2 is the cheer of a goal, sound 5 the groan of a miss.
        sound_frames: [sound(play.cheer), 0xff, 0xff, sound(play.groan)],
        last_frame: end as u8,
        frames,
        author: AUTHOR.to_vec(),
        trailing: Vec::new(),
    }
}

/// The end of a chance that is no goal, as fits the way to the shot.
fn miss(dice: &mut Dice, kind: Kind) -> End {
    let ends: &[End] = match kind {
        Kind::Lob => &[End::Over, End::Over, End::Wide],
        Kind::Cross | Kind::Corner => &[End::Over, End::Wide, End::Saved, End::Post],
        Kind::FreeKick => &[End::Over, End::Saved, End::Post, End::Wide],
        _ => &[End::Saved, End::Saved, End::Wide, End::Post, End::Over],
    };
    ends[dice.below(ends.len() as u32) as usize]
}

/// Makes a scene of kind `kind` from the random numbers of `seed`: a goal, or a chance that
/// is none. A keeper's mistake is always a goal: as a miss it is a long shot.
pub fn scene(kind: Kind, goal: bool, seed: u32) -> Scene {
    let mut dice = Dice::seeded(seed);
    let kind = if kind == Kind::KeeperError && !goal {
        Kind::LongShot
    } else {
        kind
    };
    let end = if goal {
        End::Goal
    } else {
        miss(&mut dice, kind)
    };
    let mut play = Play::lineup(&mut dice);
    let dice = &mut dice;
    let scorer;
    let mut busy: Vec<usize> = Vec::new();
    match kind {
        Kind::Solo | Kind::LongShot | Kind::KeeperError => {
            // A run with the ball and a shot: from close to the goal, or from far out.
            let far = kind != Kind::Solo;
            let runner = if far { RED + 6 } else { RED + 9 };
            let start = p(dice.range(178.0, 196.0), dice.range(30.0, 56.0));
            let to = if far {
                p(dice.range(222.0, 234.0), start.y + dice.range(-6.0, 6.0))
            } else {
                p(dice.range(256.0, 266.0), dice.range(36.0, 50.0))
            };
            play.actors[runner].place(start);
            let there = play.actors[runner].run(to, RUN);
            play.carry(runner, 0);
            // A defender runs after him and comes too late.
            let chaser = BLUE + 2;
            play.actors[chaser].place(start.add(dice.range(14.0, 24.0), dice.range(-14.0, 14.0)));
            play.actors[chaser].wait(2);
            play.actors[chaser].arrive(to.add(-9.0, dice.range(-3.0, 3.0)), there + 3);
            if kind == Kind::KeeperError {
                // A harmless ball along the ground; the keeper goes down early and it
                // rolls past him.
                let at_line =
                    play.fly(there, to.add(4.0, 0.0), Play::line(0.5), 3.4, 0.0, 0.0, 0.0);
                let up = dice.either();
                let k = &mut play.actors[KEEPER];
                k.wait(at_line - 7);
                k.arrive(
                    KEEPER_SPOT.add(-4.0, if up { -3.0 } else { 3.0 }),
                    at_line - 3,
                );
                let poses = if up { DIVE_UP } else { DIVE_DOWN };
                k.pose(at_line - 7, at_line - 6, poses[0]);
                k.pose(at_line - 6, at_line - 4, poses[1]);
                k.pose(at_line - 4, i32::MAX, poses[2]);
                let rest = play.fly(
                    at_line,
                    Play::line(0.5),
                    Play::net(Play::line(0.5), 6.0),
                    2.0,
                    0.0,
                    0.0,
                    0.0,
                );
                play.cheer = Some(at_line);
                play.end = rest + 12;
            } else {
                let (speed, rise) = if far { (7.5, 0.0) } else { (SHOT, 0.0) };
                play.shoot(dice, there, to.add(4.0, 0.0), rise, speed, end);
            }
            scorer = runner;
            busy.extend([runner, chaser]);
        }
        Kind::ThroughPass | Kind::Lob => {
            // A pass into the run of a forward, who shoots at once (or lifts the ball over
            // the keeper, who has come out).
            let (passer, striker) = (RED + 6, RED + 9);
            let from = p(dice.range(192.0, 210.0), dice.range(26.0, 60.0));
            let meet = p(dice.range(250.0, 260.0), dice.range(34.0, 48.0));
            play.actors[passer].place(from);
            play.actors[passer].run(from.add(8.0, 0.0), RUN);
            play.carry(passer, 0);
            let kick = 4;
            let arrives = play.fly(
                kick,
                from.add(12.0, 0.0),
                meet.add(3.0, 0.0),
                PASS,
                0.0,
                0.0,
                0.0,
            );
            let s = &mut play.actors[striker];
            s.place(p(
                meet.x - dice.range(22.0, 32.0),
                meet.y + dice.range(-10.0, 10.0),
            ));
            s.wait(1);
            s.arrive(meet, arrives);
            let marker = BLUE + 2;
            play.actors[marker].place(meet.add(dice.range(-20.0, -8.0), dice.range(8.0, 14.0)));
            play.actors[marker].wait(3);
            play.actors[marker].arrive(meet.add(-8.0, 4.0), arrives + 2);
            if kind == Kind::Lob {
                let out = p(dice.range(280.0, 286.0), meet.y.clamp(33.0, 40.0));
                let k = &mut play.actors[KEEPER];
                k.wait((arrives - 8).max(1));
                k.arrive(out, arrives);
                let target = Play::line(dice.range(0.3, 0.7));
                let (fall, target) = match end {
                    End::Goal => (0.0, target),
                    End::Wide => (0.0, Play::line(if dice.either() { -0.3 } else { 1.3 })),
                    _ => (15.0, target),
                };
                let at_line = play.fly(
                    arrives,
                    meet.add(3.0, 0.0),
                    target,
                    3.6,
                    0.0,
                    fall,
                    17.0 - fall * 0.5,
                );
                if end == End::Goal {
                    let rest =
                        play.fly(at_line, target, Play::net(target, 6.0), 2.5, 0.0, 0.0, 0.0);
                    play.cheer = Some(at_line);
                    play.end = rest + 13;
                } else {
                    play.fly(
                        at_line,
                        target,
                        target.add(30.0, 0.0),
                        3.6,
                        fall,
                        fall * 0.3,
                        0.0,
                    );
                    play.groan = Some(at_line);
                    play.end = at_line + 9;
                }
            } else {
                play.shoot(dice, arrives, meet.add(3.0, 0.0), 0.0, SHOT, end);
            }
            scorer = striker;
            busy.extend([passer, striker, marker]);
        }
        Kind::Cross | Kind::Corner => {
            // A high ball from the wing or from the corner, and a header.
            let (winger, striker) = (RED + 8, RED + 9);
            let spot = p(dice.range(274.0, 284.0), dice.range(37.0, 44.0));
            let (kick, from) = if kind == Kind::Corner {
                play.actors[winger].place(CORNER.add(-6.0, 0.5));
                play.actors[winger].wait(4);
                let kick = play.actors[winger].run(CORNER.add(-3.0, 0.5), JOG);
                play.ball.push(Ball::Fly {
                    from: 0,
                    to: 1,
                    a: CORNER,
                    b: CORNER,
                    rise: 0.0,
                    fall: 0.0,
                    apex: 0.0,
                });
                // The box is full.
                let crowd = [
                    (RED + 10, -10.0, -6.0),
                    (RED + 7, -18.0, 5.0),
                    (BLUE + 1, 4.0, -7.0),
                    (BLUE + 2, 7.0, 4.0),
                    (BLUE + 3, -7.0, 8.0),
                    (BLUE + 4, -14.0, -3.0),
                ];
                for (who, dx, dy) in crowd {
                    play.actors[who]
                        .place(spot.add(dx + dice.range(-3.0, 3.0), dy + dice.range(-2.0, 2.0)));
                    busy.push(who);
                }
                (kick, CORNER)
            } else {
                let top = dice.either();
                let row = if top {
                    dice.range(14.0, 17.0)
                } else {
                    dice.range(68.0, 72.0)
                };
                let start = p(dice.range(210.0, 222.0), row);
                let to = p(
                    if top {
                        dice.range(246.0, 252.0)
                    } else {
                        dice.range(262.0, 272.0)
                    },
                    row,
                );
                play.actors[winger].place(start);
                let kick = play.actors[winger].run(to, SPRINT);
                play.carry(winger, 0);
                let back = BLUE + if top { 1 } else { 4 };
                play.actors[back]
                    .place(start.add(dice.range(16.0, 24.0), if top { 6.0 } else { -6.0 }));
                play.actors[back].wait(2);
                play.actors[back].arrive(to.add(-7.0, if top { 4.0 } else { -4.0 }), kick + 2);
                busy.push(back);
                (kick, to.add(4.0, 0.0))
            };
            let lands = play.fly(
                kick,
                from,
                spot.add(3.0, 0.0),
                PASS,
                0.0,
                8.0,
                dice.range(9.0, 13.0),
            );
            let s = &mut play.actors[striker];
            s.place(p(
                spot.x - dice.range(16.0, 26.0),
                spot.y + dice.range(4.0, 10.0),
            ));
            s.wait((lands - 9).max(1));
            s.arrive(spot, lands - 1);
            s.pose(lands - 1, lands, HEADER[0]);
            s.pose(lands, lands + 3, HEADER[1]);
            let marker = BLUE + 3;
            if kind == Kind::Cross {
                play.actors[marker].place(spot.add(dice.range(4.0, 8.0), dice.range(2.0, 5.0)));
            }
            busy.push(marker);
            play.shoot(dice, lands, spot.add(3.0, 0.0), 8.0, 5.5, end);
            scorer = striker;
            busy.extend([winger, striker]);
        }
        Kind::FreeKick => {
            // The ball lies, a wall stands, the shot goes over it.
            let taker = RED + 6;
            let ball = p(dice.range(228.0, 240.0), dice.range(36.0, 52.0));
            let goal = Play::line(0.5);
            let wall = ball.towards(goal, 0.3);
            for (n, who) in [BLUE + 5, BLUE + 6, BLUE + 7].into_iter().enumerate() {
                let k = n as f32 - 1.0;
                play.actors[who].place(wall.add(2.5 * k, 5.0 * k));
                busy.push(who);
            }
            play.actors[taker].place(ball.add(-15.0, dice.range(-3.0, 3.0)));
            play.actors[taker].wait(5);
            let kick = play.actors[taker].run(ball.add(-4.0, 0.0), SPRINT);
            play.ball.push(Ball::Fly {
                from: 0,
                to: 1,
                a: ball,
                b: ball,
                rise: 0.0,
                fall: 0.0,
                apex: 0.0,
            });
            // `shoot` flies low; the free kick is lifted over the wall first.
            let over = ball.towards(goal, 0.36);
            let up = play.fly(kick, ball, over, 6.0, 0.0, 9.0, 2.0);
            play.shoot(dice, up, over, 9.0, 6.0, end);
            scorer = taker;
            busy.push(taker);
        }
        Kind::CutBack => {
            // Down the side to the goal line, a pass back, and a shot from close up.
            let (winger, striker) = (RED + 10, RED + 9);
            let start = p(dice.range(244.0, 254.0), dice.range(58.0, 64.0));
            let to = p(dice.range(288.0, 296.0), dice.range(52.0, 57.0));
            play.actors[winger].place(start);
            let there = play.actors[winger].run(to, SPRINT);
            play.carry(winger, 0);
            let back = BLUE + 4;
            play.actors[back].place(start.add(dice.range(10.0, 18.0), -8.0));
            play.actors[back].wait(2);
            play.actors[back].arrive(to.add(-9.0, -4.0), there + 2);
            // The keeper covers the near post.
            let k = &mut play.actors[KEEPER];
            k.wait((there - 6).max(1));
            k.arrive(Play::line(0.78).add(-2.0, 0.0), there);
            let meet = p(dice.range(272.0, 280.0), dice.range(42.0, 47.0));
            let arrives = play.fly(
                there,
                to.add(-4.0, 0.0),
                meet.add(3.0, 0.0),
                PASS,
                0.0,
                0.0,
                0.0,
            );
            let s = &mut play.actors[striker];
            s.place(meet.add(dice.range(-24.0, -16.0), dice.range(-4.0, 4.0)));
            s.wait((arrives - 9).max(1));
            s.arrive(meet, arrives);
            play.shoot(dice, arrives, meet.add(3.0, 0.0), 0.0, 5.0, end);
            scorer = striker;
            busy.extend([winger, striker, back]);
        }
        Kind::Rebound => {
            // A first shot is pushed away by the keeper, a second player shoots.
            let (first, second) = (RED + 9, RED + 10);
            let start = p(dice.range(206.0, 218.0), dice.range(32.0, 50.0));
            let to = p(dice.range(246.0, 256.0), start.y + dice.range(-4.0, 4.0));
            play.actors[first].place(start);
            let there = play.actors[first].run(to, RUN);
            play.carry(first, 0);
            let up = dice.either();
            let target = Play::line(if up { 0.3 } else { 0.7 });
            let at_line = play.fly(
                there,
                to.add(4.0, 0.0),
                target.add(-3.0, 0.0),
                SHOT,
                0.0,
                2.0,
                1.0,
            );
            let k = &mut play.actors[KEEPER];
            k.wait(at_line - 4);
            k.arrive(target.add(-5.0, 0.0), at_line);
            let poses = if up { DIVE_UP } else { DIVE_DOWN };
            k.pose(at_line - 4, at_line - 3, poses[0]);
            k.pose(at_line - 3, at_line - 1, poses[1]);
            k.pose(at_line - 1, i32::MAX, poses[2]);
            let loose = p(dice.range(270.0, 278.0), dice.range(36.0, 46.0));
            let lands = play.fly(
                at_line,
                target.add(-3.0, 0.0),
                loose.add(3.0, 0.0),
                3.5,
                2.0,
                0.0,
                5.0,
            );
            let s = &mut play.actors[second];
            s.place(loose.add(dice.range(-30.0, -22.0), dice.range(-8.0, 8.0)));
            s.wait((lands - 11).max(1));
            s.arrive(loose, lands);
            // The keeper lies: the goal is empty, the second shot goes in or over.
            let aim = Play::line(if up { 0.72 } else { 0.28 });
            if end == End::Goal {
                let in_goal = play.fly(lands, loose.add(3.0, 0.0), aim, 5.5, 0.0, 0.0, 1.0);
                let rest = play.fly(in_goal, aim, Play::net(aim, 6.0), 3.0, 0.0, 0.0, 0.0);
                play.cheer = Some(in_goal);
                play.end = rest + 12;
            } else {
                let over = play.fly(lands, loose.add(3.0, 0.0), aim, 5.5, 0.0, 15.0, 3.0);
                play.fly(over, aim, aim.add(30.0, 0.0), 5.5, 15.0, 6.0, 0.0);
                play.groan = Some(over);
                play.end = over + 9;
            }
            scorer = second;
            busy.extend([first, second]);
        }
    }
    if let Some(f) = play.cheer {
        play.celebrate(scorer, f);
    }
    let focus = play.ball_at(play.end / 2).0;
    play.drift(dice, &busy, focus);
    scene_of(&play)
}

/// The kinds of the last made scenes: none of them comes again at once.
#[derive(Clone, Copy, Debug, Default)]
pub struct RecentKinds([Option<Kind>; 3]);

impl RecentKinds {
    fn note(&mut self, kind: Kind) {
        self.0.rotate_right(1);
        self.0[0] = Some(kind);
    }
}

/// The kind of a made scene for a chance, drawn from `seed`: every kind that is not among
/// the `recent` ones is as likely as the others. A keeper's mistake is only a goal.
pub fn kind_of(goal: bool, seed: u32, recent: &RecentKinds) -> Kind {
    let mut dice = Dice::seeded(seed.rotate_left(13));
    let kinds: Vec<Kind> = KINDS
        .into_iter()
        .filter(|&k| (goal || k != Kind::KeeperError) && !recent.0.contains(&Some(k)))
        .collect();
    kinds[dice.below(kinds.len() as u32) as usize]
}

/// Of 100 chances of a mod game, so many are shown as a made scene; the others as a scene
/// of the original's files. The penalty and joke scenes the game draws (about 5 of 100) take
/// the place of both.
pub const MADE_PERCENT: u32 = 90;

/// The seed of the `count`th chance a session shows, on game day `day` between `teams`.
pub fn seed_of(day: i32, teams: [u8; 2], count: u32) -> u32 {
    (day as u32)
        .wrapping_mul(0x0100_0193)
        .wrapping_add(u32::from(teams[0]) << 8 | u32::from(teams[1]))
        .wrapping_mul(0x0100_0193)
        .wrapping_add(count)
}

/// The made scene for a chance, or `None` where the chance is shown from a file. Its kind is
/// none of the `recent` ones and is noted there.
pub fn for_chance(goal: bool, seed: u32, recent: &mut RecentKinds) -> Option<Scene> {
    let mut dice = Dice::seeded(seed.rotate_left(7));
    dice.chance(MADE_PERCENT).then(|| {
        let kind = kind_of(goal, seed, recent);
        recent.note(kind);
        scene(kind, goal, seed)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ball's cell on the ground and its height over its shadow.
    fn ball_of(frame: &Frame) -> (u16, u8, u8) {
        let find = |cells: &[u16]| {
            frame
                .objects
                .iter()
                .find(|o| cells.contains(&o.sprite))
                .expect("a ball and a shadow in every frame")
        };
        let (ball, shadow) = (find(&BALL), find(&[SHADOW]));
        (ball.x, shadow.y - 1, shadow.y - 1 - ball.y)
    }

    /// Every made scene is a whole scene file: 22 players, the referee, the ball, its
    /// shadow and the two goals in every frame, ordered by row, the camera inside the pitch,
    /// and the same seed makes the same scene.
    #[test]
    fn a_made_scene_is_a_whole_scene() {
        for kind in KINDS {
            for goal in [true, false] {
                for seed in 1..40u32 {
                    let made = scene(kind, goal, seed * 7919);
                    assert_eq!(made, scene(kind, goal, seed * 7919), "{kind:?} repeats");
                    assert_eq!(made.frames.len(), usize::from(made.last_frame) + 1);
                    assert!((20..=120).contains(&made.frames.len()), "{kind:?} {seed}");
                    for frame in &made.frames {
                        let count = |from: u16, to: u16| {
                            frame
                                .objects
                                .iter()
                                .filter(|o| (from..to).contains(&o.sprite))
                                .count()
                        };
                        assert_eq!(count(0, 59), 11, "{kind:?} {seed}");
                        assert_eq!(count(59, 118), 11);
                        assert_eq!(count(118, 142), 1);
                        assert_eq!(count(142, 145), 1);
                        assert_eq!(count(145, 146), 1);
                        assert_eq!(count(1000, 1025), 2);
                        assert!(i32::from(frame.camera_x) <= CAMERA_X_MAX);
                        assert!(i32::from(frame.camera_y) <= CAMERA_Y_MAX);
                        let rows: Vec<u8> = frame
                            .objects
                            .iter()
                            .filter(|o| o.sprite < 142)
                            .map(|o| o.y)
                            .collect();
                        assert!(rows.is_sorted(), "{kind:?} {seed}: {rows:?}");
                    }
                    // It is a file the scene reader takes.
                    let read = bmp_formats::tore::parse_scene(&made.to_bytes()).unwrap();
                    assert_eq!(read.frames, made.frames);
                    assert_eq!(read.author_text(), b"MOD 2026");
                }
            }
        }
    }

    /// How restless the camera of some scenes is: the steps from frame to frame, and per axis
    /// the changes of the step, the turns back and the steps that differ from two equal ones
    /// around them.
    #[derive(Debug, Default)]
    struct Unrest {
        scenes: u32,
        steps: u32,
        changes: [u32; 2],
        turns: [u32; 2],
        stutters: [u32; 2],
    }

    impl Unrest {
        fn add(&mut self, scene: &Scene) {
            self.scenes += 1;
            self.steps += u32::from(scene.last_frame);
            let axes: [fn(&Frame) -> u8; 2] = [|f| f.camera_x, |f| f.camera_y];
            for (axis, of) in axes.into_iter().enumerate() {
                let steps: Vec<i32> = scene
                    .frames
                    .windows(2)
                    .map(|w| i32::from(of(&w[1])) - i32::from(of(&w[0])))
                    .collect();
                let count = |it: &mut dyn Iterator<Item = bool>| it.filter(|&b| b).count() as u32;
                self.changes[axis] += count(&mut steps.windows(2).map(|w| w[0] != w[1]));
                self.stutters[axis] +=
                    count(&mut steps.windows(3).map(|w| w[0] == w[2] && w[0] != w[1]));
                let moves: Vec<i32> = steps.into_iter().filter(|&s| s != 0).collect();
                self.turns[axis] += count(&mut moves.windows(2).map(|w| w[0] * w[1] < 0));
            }
        }

        /// Changes and stutters in 1000 steps, turns in 1000 scenes: along, then across.
        fn rates(&self) -> [u32; 6] {
            let steps = |n: u32| n * 1000 / self.steps;
            let scenes = |n: u32| n * 1000 / self.scenes;
            [
                steps(self.changes[0]),
                steps(self.changes[1]),
                steps(self.stutters[0]),
                steps(self.stutters[1]),
                scenes(self.turns[0]),
                scenes(self.turns[1]),
            ]
        }
    }

    /// What [`Unrest::rates`] gives for the 84 plain scenes of the original.
    const SHIPPED_UNREST: [u32; 6] = [113, 82, 4, 10, 119, 476];

    /// The camera of every kind of made scene is at least as calm as that of the shipped
    /// scenes, and no single scene shakes.
    #[test]
    fn the_camera_is_as_calm_as_in_the_shipped_scenes() {
        for kind in KINDS {
            let mut unrest = Unrest::default();
            for seed in 1..60u32 {
                for goal in [true, false] {
                    let made = scene(kind, goal, seed * 7919);
                    let mut one = Unrest::default();
                    one.add(&made);
                    assert_eq!(one.turns[0], 0, "{kind:?} {seed}: turns back");
                    assert!(one.turns[1] <= 1, "{kind:?} {seed}: {one:?}");
                    unrest.add(&made);
                }
            }
            let rates = unrest.rates();
            assert!(
                rates.iter().zip(SHIPPED_UNREST).all(|(&r, s)| r <= s),
                "{kind:?}: {rates:?} against {SHIPPED_UNREST:?}"
            );
        }
    }

    /// [`SHIPPED_UNREST`] is what the original's files give. Needs `BMP_DATA`.
    #[test]
    fn the_shipped_scenes_are_as_calm_as_noted() {
        let Some(data) = bmp_formats::data_dir() else {
            return;
        };
        let mut unrest = Unrest::default();
        for n in 2..=43 {
            for end in ["T", "V"] {
                let file = data.join("TORE").join(format!("{n}.{end}"));
                unrest.add(&bmp_formats::tore::parse_scene(&std::fs::read(file).unwrap()).unwrap());
            }
        }
        assert_eq!(unrest.rates(), SHIPPED_UNREST);
    }

    /// The ball is in the picture in every frame, and the camera stands at the goal from the
    /// moment the ball is there.
    #[test]
    fn the_camera_shows_the_ball_and_the_goal() {
        use bmp_formats::tore::{VIEW_HEIGHT, VIEW_WIDTH};
        for kind in KINDS {
            for goal in [true, false] {
                for seed in 1..100u32 {
                    let made = scene(kind, goal, seed * 7919);
                    let at_goal = made.sound_frames[0].min(made.sound_frames[3]);
                    for (f, frame) in made.frames.iter().enumerate() {
                        let ball = frame.objects.iter().find(|o| BALL.contains(&o.sprite));
                        let ball = ball.expect("a ball in every frame");
                        let x = i32::from(ball.x) - i32::from(frame.camera_x);
                        let y =
                            i32::from(ball.y) + i32::from(PITCH_TOP) - i32::from(frame.camera_y);
                        // The ball's picture fills the rows 3 to 5 of its 4 columns wide cell.
                        assert!(
                            (0..=i32::from(VIEW_WIDTH) - 4).contains(&x)
                                && (-3..=i32::from(VIEW_HEIGHT) - 6).contains(&y),
                            "{kind:?} {goal} {seed}: the ball at ({x}, {y}) in frame {f}"
                        );
                        if f >= usize::from(at_goal) {
                            assert_eq!(i32::from(frame.camera_x), CAMERA_X_MAX, "{kind:?} {seed}");
                        }
                    }
                }
            }
        }
    }

    /// A goal ends with the ball in the net behind the goal line and plays the cheer; a
    /// miss ends with the ball anywhere else and plays the groan.
    #[test]
    fn a_goal_ends_in_the_net_and_a_miss_does_not() {
        let in_net = |(x, y, height): (u16, u8, u8)| {
            // The ground point of the ball, against the goal line through the posts.
            let (gx, gy) = (f32::from(x) + 2.0, f32::from(y) + 6.0);
            let line_x = POST_UP.x + (gy - POST_UP.y) * 2.0;
            height <= 3
                && (POST_UP.y - 1.5..=POST_DOWN.y + 1.5).contains(&gy)
                && gx > line_x + 1.0
                && gx <= NET_END + 1.0
        };
        for kind in KINDS {
            for seed in 1..60u32 {
                let goal = scene(kind, true, seed * 104_729);
                let ball = ball_of(&goal.frames[goal.frames.len() - 1]);
                assert!(in_net(ball), "{kind:?} {seed}: the ball rests at {ball:?}");
                assert_ne!(goal.sound_frames[0], 0xff);
                assert_eq!(goal.sound_frames[3], 0xff);
                let miss = scene(kind, false, seed * 104_729);
                let ball = ball_of(&miss.frames[miss.frames.len() - 1]);
                assert!(
                    !in_net(ball),
                    "{kind:?} {seed}: a miss rests in the net at {ball:?}"
                );
                assert_eq!(miss.sound_frames[0], 0xff);
                assert_ne!(miss.sound_frames[3], 0xff);
            }
        }
    }

    /// Nobody jumps: from frame to frame a player moves a few pixels at most.
    #[test]
    fn nobody_jumps() {
        for kind in KINDS {
            for seed in 1..40u32 {
                let made = scene(kind, seed % 2 == 0, seed * 31_337);
                for pair in made.frames.windows(2) {
                    for side in 0..2u16 {
                        let of = |f: &Frame| -> Vec<(i32, i32)> {
                            let mut v: Vec<(i32, i32)> = f
                                .objects
                                .iter()
                                .filter(|o| o.sprite / SIDE_CELLS == side && o.sprite < 118)
                                .map(|o| (i32::from(o.x), i32::from(o.y)))
                                .collect();
                            v.sort_unstable();
                            v
                        };
                        let (a, b) = (of(&pair[0]), of(&pair[1]));
                        // The sum of the positions moves by what the players moved.
                        let sum = |v: &[(i32, i32)]| v.iter().map(|p| p.0 + p.1).sum::<i32>();
                        assert!((sum(&a) - sum(&b)).abs() <= 11 * 5, "{kind:?} {seed}");
                    }
                }
            }
        }
    }

    /// Nine of ten chances are made scenes, and the chances of a match differ.
    #[test]
    fn most_of_the_chances_are_made() {
        let mut recent = RecentKinds::default();
        let made: Vec<Option<Scene>> = (1..=1000)
            .map(|count| for_chance(count % 3 == 0, seed_of(120, [7, 31], count), &mut recent))
            .collect();
        let count = made.iter().flatten().count();
        assert!((870..930).contains(&count), "{count}");
        let mut scenes: Vec<&Scene> = made.iter().flatten().collect();
        scenes.dedup();
        assert_eq!(
            scenes.len(),
            count,
            "two chances in a row show the same scene"
        );
    }

    /// Every kind comes as often as the others, a keeper's mistake only as a goal, and no
    /// kind comes again within the next three made scenes.
    #[test]
    fn the_kinds_come_evenly_and_none_comes_again_at_once() {
        for goal in [true, false] {
            let mut recent = RecentKinds::default();
            let mut drawn = Vec::new();
            for count in 1..=9000 {
                let kind = kind_of(goal, seed_of(120, [7, 31], count), &recent);
                recent.note(kind);
                drawn.push(kind);
            }
            for kinds in drawn.windows(4) {
                assert!(!kinds[1..].contains(&kinds[0]), "{kinds:?}");
            }
            let seen = KINDS.map(|k| drawn.iter().filter(|&&d| d == k).count());
            if goal {
                assert!(seen.iter().all(|n| (800..1000).contains(n)), "{seen:?}");
            } else {
                assert!(
                    seen[..9].iter().all(|n| (900..1100).contains(n)),
                    "{seen:?}"
                );
                assert_eq!(seen[9], 0, "a keeper's mistake is a goal");
            }
        }
    }
}
