//! Optional non-musical match effects. The original voice clock still owns all waits.
use crate::voice::{CROWD, GOAL, INJURY, MISS, WHISTLE};
use std::path::Path;
const RATE: u32 = 24000;
struct Clip {
    pcm: Vec<i16>,
    pos: f64,
}
impl Clip {
    // The local sound pack uses canonical mono PCM16 WAV files.
    fn read(path: &Path) -> Option<Self> {
        let b = std::fs::read(path).ok()?;
        if b.len() < 46
            || b.len() % 2 != 0
            || &b[..4] != b"RIFF"
            || &b[8..16] != b"WAVEfmt "
            || &b[16..24] != b"\x10\0\0\0\x01\0\x01\0"
            || b[24..28] != RATE.to_le_bytes()
            || &b[32..40] != b"\x02\0\x10\0data"
            || b[40..44] != ((b.len() - 44) as u32).to_le_bytes()
        {
            return None;
        }
        let pcm: Vec<_> = b[44..]
            .chunks_exact(2)
            .map(|p| i16::from_le_bytes([p[0], p[1]]))
            .collect();
        Some(Self {
            pos: pcm.len() as f64,
            pcm,
        })
    }
    fn next(&mut self, step: f64, repeat: bool) -> f32 {
        if self.pos >= self.pcm.len() as f64 {
            if !repeat {
                return 0.;
            }
            self.pos %= self.pcm.len() as f64;
        }
        let i = self.pos as usize;
        let a = self.pcm[i] as f32;
        let b = self
            .pcm
            .get(i + 1)
            .copied()
            .unwrap_or(if repeat { self.pcm[0] } else { 0 }) as f32;
        let v = a + (b - a) * self.pos.fract() as f32;
        self.pos += step;
        v
    }
}

// Each sound family has its own shuffle bag, separate from the season RNG.
// The unnumbered file is required. Numbered alternatives are optional.
struct Bank {
    clips: Vec<Clip>,
    order: Vec<usize>,
    left: usize,
    current: usize,
    seed: u64,
    started: bool,
    tail: Option<(usize, f32)>,
}
impl Bank {
    fn load(dir: &Path, name: &str, seed: u64) -> Option<Self> {
        let mut clips = vec![Clip::read(&dir.join(format!("{name}.wav")))?];
        for i in 2..=8 {
            if let Some(clip) = Clip::read(&dir.join(format!("{name}{i}.wav"))) {
                clips.push(clip);
            }
        }
        Some(Self::new(clips, seed))
    }
    fn new(clips: Vec<Clip>, seed: u64) -> Self {
        Self {
            order: (0..clips.len()).collect(),
            clips,
            left: 0,
            current: 0,
            seed,
            started: false,
            tail: None,
        }
    }
    fn done(&self) -> bool {
        let clip = &self.clips[self.current];
        clip.pos >= clip.pcm.len() as f64
    }
    fn trigger(&mut self) {
        if self.left == 0 {
            self.left = self.order.len();
            for i in (1..self.left).rev() {
                self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                self.order.swap(i, ((self.seed >> 32) as usize) % (i + 1));
            }
            if self.left > 1 && self.order[self.left - 1] == self.current && self.started {
                self.order.swap(0, self.left - 1);
            }
        }
        self.started = true;
        self.left -= 1;
        let next = self.order[self.left];
        self.tail = (next != self.current && !self.done()).then_some((self.current, 1.));
        self.current = next;
        self.clips[next].pos = 0.;
    }
    fn stop(&mut self) {
        self.tail = None;
        let clip = &mut self.clips[self.current];
        clip.pos = clip.pcm.len() as f64;
    }
    fn next(&mut self, step: f64, repeat: bool) -> f32 {
        let mut value = self.clips[self.current].next(step, repeat);
        if let Some((old, gain)) = self.tail {
            value += self.clips[old].next(step, false) * gain;
            let gain = gain - step as f32 / (0.04 * RATE as f32);
            self.tail = (gain > 0.).then_some((old, gain));
        }
        value
    }
}
pub struct Stadium {
    pub modern: bool,
    active: bool,
    fade: f32,
    hd: f32,
    crowd: Bank,
    goal: Bank,
    miss: Bank,
    surge: Bank,
    kick: Bank,
    header: Bank,
}
impl Stadium {
    pub fn load(dir: &Path, modern: bool) -> Option<Self> {
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let mut get = |name: &str| {
            seed = seed.wrapping_add(0x9e3779b97f4a7c15);
            Bank::load(dir, name, seed)
        };
        Some(Self {
            modern,
            active: false,
            fade: 0.,
            hd: if modern { 1. } else { 0. },
            crowd: get("crowd")?,
            goal: get("goal")?,
            miss: get("miss")?,
            surge: get("surge")?,
            kick: get("kick")?,
            header: get("header")?,
        })
    }
    pub fn event(&mut self, n: u8) {
        match n {
            CROWD => {
                if !self.active {
                    self.crowd.trigger();
                }
                self.active = true;
            }
            GOAL => self.goal.trigger(),
            MISS => self.miss.trigger(),
            _ => {}
        }
    }
    pub fn contact(&mut self, head: bool, strong: bool) {
        if head {
            self.header.trigger()
        } else {
            self.kick.trigger()
        }
        if strong && self.surge.done() {
            self.surge.trigger();
        }
    }
    pub fn end_period(&mut self) {
        self.active = false;
    }
    pub(crate) fn mix(&mut self, out: &mut [i16], rate: u32, voice: u8) {
        if !self.active && self.fade == 0. {
            self.hd = if self.modern { 1. } else { 0. };
            return;
        }
        let step = RATE as f64 / rate as f64;
        let blend = 1. / (rate as f32 * 0.04);
        let ramp = 1. / (rate as f32 * 0.12);
        for dst in out {
            self.hd = (self.hd + if self.modern { blend } else { -blend }).clamp(0., 1.);
            self.fade = (self.fade + if self.active { ramp } else { -ramp }).clamp(0., 1.);
            if self.fade == 0. {
                for clip in [
                    &mut self.goal,
                    &mut self.miss,
                    &mut self.surge,
                    &mut self.kick,
                    &mut self.header,
                ] {
                    clip.stop();
                }
                break;
            }
            let bed = self.crowd.next(step, true);
            let reaction = self.goal.next(step, false) + self.miss.next(step, false);
            let detail = self.kick.next(step, false)
                + self.header.next(step, false)
                + self.surge.next(step, false);
            let original = *dst as f32;
            let whistle = if matches!(voice, WHISTLE | INJURY) {
                original * 0.75
            } else {
                0.
            };
            let hd = (bed + reaction + detail + whistle) * self.fade;
            let safe = hd.signum()
                * (hd.abs().min(24000.)
                    + 8000. * (1. - 1. / (1. + (hd.abs() - 24000.).max(0.) / 8000.)));
            *dst = (original + (safe - original) * self.hd) as i16;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exhausts_each_bank_before_repeating() {
        for count in 1..=5 {
            let mut bank = Bank::new(
                (0..count)
                    .map(|_| Clip {
                        pcm: vec![1200; 32],
                        pos: 32.,
                    })
                    .collect(),
                13,
            );
            let mut last = None;
            for _ in 0..50 {
                let mut seen = vec![false; count];
                for _ in 0..count {
                    bank.trigger();
                    if count > 1 {
                        assert_ne!(last, Some(bank.current));
                    }
                    assert!(!seen[bank.current]);
                    seen[bank.current] = true;
                    last = Some(bank.current);
                    assert!(bank.next(0.5, false) > 0.);
                }
                bank.stop();
                assert_eq!(bank.next(0.5, false), 0.);
            }
        }
    }

    #[test]
    fn stadium_comparison() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../HD/sound");
        let Some(mut s) = Stadium::load(&dir, false) else {
            assert!(!dir.exists());
            return;
        };
        s.event(CROWD);
        let mut original = [947; 4800];
        s.mix(&mut original, 48000, CROWD);
        assert!(original.iter().all(|v| *v == 947));
        s.modern = true;
        let mut demo = vec![0; 48000 * 44];
        for (i, buf) in demo.chunks_mut(4800).enumerate() {
            match i {
                13 | 126 | 226 | 326 => s.contact(false, false),
                26 | 137 | 237 | 337 => s.contact(true, false),
                37 | 87 | 150 | 188 | 248 | 281 | 347 | 374 => s.contact(false, true),
                42 | 154 | 252 | 351 => s.event(MISS),
                94 | 193 | 286 | 379 => s.event(GOAL),
                436 => s.end_period(),
                _ => {}
            }
            s.mix(buf, 48000, CROWD);
        }
        assert!(demo.iter().any(|v| v.unsigned_abs() > 8000));
        assert!(demo.iter().all(|v| v.unsigned_abs() <= 32000));
        assert!(demo[48000 * 44 - 8000..].iter().all(|v| *v == 0));
        if let Some(path) = std::env::var_os("BMP_STADIUM_DEMO") {
            let raw: Vec<u8> = demo.iter().flat_map(|x| x.to_le_bytes()).collect();
            std::fs::write(path, raw).unwrap();
        }
    }
}
