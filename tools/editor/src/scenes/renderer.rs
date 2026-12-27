impl Playback {
    pub fn still(&self, n: usize) -> sk::Pixmap {
        self.flow
            .draw(&self.renderer, &self.clip, &self.motion, n, 0., None)
    }
    pub fn tracks(&self) -> &[[Option<usize>; 27]] {
        &self.flow.slots
    }
    // Draw only the moving layer, with the inspected frame's camera.
    pub fn ghost(&self, n: usize, reference: usize) -> sk::Pixmap {
        let mut img = sk::Pixmap::new(728, 384).unwrap();
        let cam = self.motion.frames[reference].cam;
        let mut d = Canvas::new(&mut img, (cam.0.clamp(0, 552), cam.1.clamp(0, 64)));
        let (s, rigs) = self.flow.sample(&self.motion, n, 0.);
        for (k, a) in s.actors.iter().enumerate() {
            if let Some((p, m)) = *a {
                if let Some(r) = rigs[k] {
                    r.paint(&mut d, p, m, &self.renderer.kits, false)
                } else {
                    figures::draw(&mut d, p, m, &self.renderer.kits)
                }
            }
        }
        if s.ball.valid {
            figures::match_ball(&mut d, s.ball, self.renderer.venue)
        }
        img
    }
}

impl Renderer {
    /// Uncropped pitch with the same draw order as a paused scene, without actors.
    pub fn stadium_panorama(&self) -> sk::Pixmap {
        let mut img = self.pitch.clone();
        let mut canvas = Canvas::new(&mut img, (0, 0));
        stadium::crowd(&mut canvas, &self.seats, &self.kits, 0., None, self.venue);
        for front in [false, true] {
            for right in [false, true] {
                stadium::net(&mut canvas, right, front, None);
            }
        }
        self.venue.particles(&mut canvas, 0., (-100, -100));
        img
    }
}

#[cfg(test)]
#[test]
fn editor_stadium_matches_scene_camera() {
    let mut venue = Venue::default();
    venue.fill = 85;
    let renderer = Renderer::at(None, venue);
    let full = renderer.stadium_panorama();
    for cam in [(0, 0), (276, 32), (552, 64)] {
        let mut frame = renderer.background(cam, 0., None);
        let mut canvas = Canvas::new(&mut frame, cam);
        for right in [false, true] {
            stadium::net(&mut canvas, right, true, None);
        }
        for (y, line) in frame.data().chunks_exact(728 * 4).enumerate() {
            let i = ((y + cam.1 as usize) * 1280 + cam.0 as usize) * 4;
            assert!(
                line == &full.data()[i..i + line.len()],
                "camera {cam:?} row {y}"
            );
        }
    }
}
