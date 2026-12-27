//! Mixes the FM music and the digitised voice into one mono stream at the
//! output device's rate (the Sound Blaster mixes both on the card).

use crate::music::Music;
use crate::opl::NATIVE_RATE;
use crate::voice::Voices;

/// The sound card.
pub struct Mixer {
    pub music: Option<Music>,
    pub voices: Option<Voices>,
    pub stadium: Option<crate::stadium::Stadium>,
    rate: u32,
    /// Position between the last two native music samples, 0..1.
    frac: f64,
    prev: i16,
    next: i16,
    /// Native samples owed by [`Mixer::advance`] (fractional part).
    owed: f64,
    /// Quiet native samples in a row since the tune's driver stopped.
    silent: u32,
}

/// Quiet native samples after which a stopped tune is dropped (one second): its chip
/// would otherwise be emulated for the rest of the run.
const SILENCE_ENDS_MUSIC: u32 = NATIVE_RATE as u32;
/// A sample below this level counts as quiet. The stopped title tune does not fade to
/// zero: operators that never release leave a tone of level 11 (-69 dB), which is cut.
const QUIET: u16 = 32;

impl Mixer {
    pub fn new(rate: u32) -> Self {
        Self {
            music: None,
            voices: None,
            stadium: None,
            rate: rate.max(1),
            frac: 0.0,
            prev: 0,
            next: 0,
            owed: 0.0,
            silent: 0,
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Fills `out` (mono samples at the device rate).
    pub fn fill(&mut self, out: &mut [i16]) {
        let step = NATIVE_RATE / f64::from(self.rate);
        match &mut self.music {
            Some(m) => {
                let mut one = [0i16; 1];
                for o in out.iter_mut() {
                    self.frac += step;
                    while self.frac >= 1.0 {
                        self.frac -= 1.0;
                        self.prev = self.next;
                        m.render(&mut one);
                        self.next = one[0];
                        self.silent = if one[0].unsigned_abs() < QUIET && !m.drv.playing() {
                            self.silent + 1
                        } else {
                            0
                        };
                    }
                    let a = f64::from(self.prev);
                    let b = f64::from(self.next);
                    *o = (a + (b - a) * self.frac) as i16;
                }
            }
            None => out.fill(0),
        }
        // The stopped tune has faded out: from here on it adds nothing but zeros.
        if self.silent >= SILENCE_ENDS_MUSIC {
            self.music = None;
            self.silent = 0;
        }
        if let Some(v) = &mut self.voices {
            v.mix(out, self.rate);
        }
        // The standalone HD package has stadium effects without a DOS voice bank.
        if let Some(s) = &mut self.stadium {
            s.mix(out, self.rate, self.voices.as_ref().map_or(0, |v| v.current));
        }
    }

    /// Advances by `samples` device samples without producing sound.
    pub fn advance(&mut self, samples: u64) {
        if let Some(m) = &mut self.music {
            self.owed += samples as f64 * NATIVE_RATE / f64::from(self.rate);
            let whole = self.owed.floor();
            self.owed -= whole;
            m.advance(whole as u64);
        }
        if let Some(v) = &mut self.voices {
            v.advance(samples, self.rate);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stopped tune is dropped once it has faded out, and not while it plays.
    #[test]
    fn a_stopped_tune_is_dropped_after_its_silence() {
        let Some(dir) = bmp_formats::data_dir() else {
            return;
        };
        let bytes = std::fs::read(dir.join("SOUND/BM2TITLE.CMF")).unwrap();
        let cmf = bmp_formats::cmf::Cmf::parse(&bytes).unwrap();
        let mut mixer = Mixer::new(44100);
        mixer.music = Some(Music::start(&cmf));
        let mut second = vec![0i16; 44100];
        for _ in 0..3 {
            mixer.fill(&mut second);
        }
        assert!(mixer.music.is_some());
        assert!(second.iter().any(|&s| s != 0));

        mixer.music.as_mut().unwrap().stop();
        let mut seconds = 0;
        while mixer.music.is_some() {
            mixer.fill(&mut second);
            seconds += 1;
            assert!(seconds < 20, "the stopped tune never falls silent");
        }
        mixer.fill(&mut second);
        assert!(second.iter().all(|&s| s == 0));
    }
}
