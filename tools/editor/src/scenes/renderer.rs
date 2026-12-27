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
