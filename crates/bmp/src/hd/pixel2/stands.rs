//! Modular stands in panorama coordinates. The camera, ball and pitch stay untouched.
use super::*;
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Roof {
    Wave,
    Membrane,
    Ring,
    Flat,
    Truss,
    Saw,
    Concrete,
    Solar,
    Pylon,
    Timber,
    Arch,
    Sliding,
    Cable,
    Fold,
}
#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Front {
    Track,
    Octagon,
    Rail,
    Glass,
    Fence,
    Stone,
    Stripe,
    Mosaic,
    Mesh,
}
#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Horizon {
    City,
    Forest,
    Ridge,
    Closed,
    Park,
    Industry,
}
#[derive(Deserialize)]
pub(super) struct Stand {
    roof: Roof,
    front: Front,
    horizon: Horizon,
    eave: i32,
    span: i32,
    posts: bool,
}
const INK: Col = [15, 24, 39];
const ICE: Col = [215, 228, 237];
impl Stand {
    pub fn aisle_spacing(&self) -> i32 {
        // Round to the eight-pixel seat grid.
        if self.posts {
            196
        } else if self.eave >= 65 {
            240
        } else {
            144 + self.span / 8 * 8
        }
    }
    pub fn valid(&self) -> bool {
        (20..=94).contains(&self.eave) && (24..=160).contains(&self.span)
    }
    fn lip(&self, x: i32) -> i32 {
        let u = x.rem_euclid(self.span);
        let arc = (x - 640).pow(2) / 24000;
        self.eave
            + match self.roof {
                Roof::Wave => (11. * (x as f32 * std::f32::consts::TAU / 640.).cos()) as i32,
                Roof::Ring | Roof::Arch | Roof::Membrane => arc - 6,
                Roof::Fold => (u - self.span / 2).abs() * 16 / self.span,
                Roof::Saw => u * 8 / self.span,

                _ => 0,
            }
    }
    pub fn available(&self, x: i32, row: i32) -> bool {
        let y = 10 + row * 10;
        y >= self.lip(x) + 5 && row != 4 && !(row == 5 && self.eave < 44)
    }
    pub fn seat(&self, base: Col, key: u32) -> Col {
        if self.front == Front::Mosaic {
            [
                [192, 48, 38],
                [230, 156, 38],
                [34, 105, 159],
                [51, 132, 90],
                [157, 59, 107],
                [189, 191, 197],
            ][key as usize % 6]
        } else {
            base
        }
    }
    fn landscape(&self, d: &mut Canvas, v: Venue) {
        let h = self.eave + 20;
        if self.horizon == Horizon::Closed {
            d.rect(0, 0, 1280, h, INK);
            return;
        }
        v.skyline(d, h);
        if self.horizon == Horizon::City {
            return;
        }
        if self.horizon == Horizon::Industry {
            for x in (0..1280).step_by(173) {
                d.rect(x, 7, 5, h, [111, 77, 68]);
                d.rect(x - 1, 6, 7, 3, [91, 83, 78]);
                for i in 0..4 {
                    d.line(
                        (x + 15 + i * 24, h - 12),
                        (x + 39 + i * 24, h - 32),
                        [66, 75, 82],
                    );
                }
            }
            return;
        }
        for x in 0..1280 {
            let hill = if self.horizon == Horizon::Ridge {
                (12. * (x as f32 / 87.).cos() + 6. * (x as f32 / 36.).sin()) as i32
            } else {
                0
            };
            d.rect(x, 0, 1, h, [119, 172, 209]);
            if v.night() {
                d.rect(x, 0, 1, h, [26, 43, 78]);
            }
            let y = (self.eave - 34 + hill).max(0);
            d.rect(x, y, 1, h - y, [74, 112, 107]);
        }
        for j in 0..2 {
            for x in (0..1296).step_by(8) {
                let r = hash((x + 179 * j) as u32);
                let y = self.eave - 28 + (r % 19) as i32 + j * 8;
                let c = mix([21, 59, 50], [100, 143, 68], (r % 47) as i32);
                for i in 0i32..24 {
                    let w = if self.horizon == Horizon::Park {
                        (100 - (10 - i).pow(2)).max(0) as f32
                    } else {
                        0.
                    };
                    let w = if w > 0. {
                        w.sqrt() as i32
                    } else {
                        i / 3 + i % 3
                    };
                    d.rect(x - w, y + i, 2 * w + 1, 1, mix(c, INK, i * 2))
                }
            }
        }
    }
    pub fn paint(&self, d: &mut Canvas, v: Venue, s: Col, a: Col, b: Col) {
        use Roof::*;
        let old = d.h;
        d.h = self.eave;
        self.landscape(d, v);
        d.h = old;
        let w = self.span;
        let metal = mix(b, ICE, 45);
        let shade = mix(b, INK, 65);
        for x in 0..1280 {
            let y = self.lip(x);
            let u = x % w;
            let top = if self.horizon == Horizon::Closed {
                0
            } else {
                (y - 19).max(0)
            };
            let panel = match self.roof {
                Solar => {
                    if x % 12 == 0 {
                        metal
                    } else {
                        [34, 61, 97]
                    }
                }
                Membrane | Ring | Wave => mix(metal, ICE, 55 - u * 52 / w),
                Timber => mix([107, 65, 41], INK, u % 9 * 4),
                Sliding => {
                    if (455..825).contains(&x) {
                        [95, 139, 180]
                    } else {
                        shade
                    }
                }
                _ => mix(shade, b, 30 + u * 30 / w),
            };
            d.rect(x, top, 1, y - top, panel);
            d.rect(x, top, 1, 2, metal);
            d.rect(x, y - 10, 1, 9, INK);
            d.rect(x, y - 3, 1, 3, b);
            d.put(x, y - 3, metal);
            if x % w < w - 7 && x % 5 != 0 {
                d.rect(
                    x,
                    y - 7,
                    1,
                    2,
                    if v.night() {
                        [255, 252, 205]
                    } else {
                        [136, 158, 168]
                    },
                )
            }
        }
        for x in (0..1280).step_by(w as usize) {
            let y = self.lip(x);
            let end = self.lip(x + w);
            match self.roof {
                Membrane | Wave | Ring | Cable | Arch => {
                    let peak = if self.roof == Ring {
                        x + (x - 640) / 12
                    } else {
                        x + w / 2
                    };
                    d.line((x, y - 9), (peak, 0), shade);
                    d.line((x + w - 1, end - 9), (peak, 0), metal);
                    if self.roof == Cable {
                        d.rect(x - 2, 0, 4, y, metal)
                    }
                }
                Concrete => {
                    for j in 0..15 {
                        d.rect(
                            x - j / 2,
                            y - 17 + j,
                            4 + j,
                            1,
                            mix([198, 194, 174], INK, j * 3),
                        )
                    }
                }
                Solar => {
                    for j in (1..y - 9).step_by(6) {
                        d.rect(x, j, w, 1, metal)
                    }
                }
                Fold | Truss | Sliding | Pylon | Saw => {
                    for k in 0..2 {
                        let u = x + k * w / 2;
                        d.line((u, y - 10), (u + w / 4, y - 18), metal);
                        d.line((u + w / 4, y - 18), (u + w / 2, end - 10), b)
                    }
                }
                _ => {
                    d.rect(x, y - 18, 3, 15, shade);
                    d.line((x, y - 5), (x + 12, y - 17), metal)
                }
            }
        }
        if self.eave < 44 {
            for x in (0..1280).step_by(24) {
                d.rect(x, 48, 24, 14, INK);
                d.rect(x + 1, 49, 22, 6, mix([57, 88, 118], metal, x % 31));
                d.line((x + 3, 54), (x + 9, 49), metal);
                d.rect(x, 56, 24, 4, s);
                d.rect(x, 60, 24, 1, a);
            }
        }
        if self.eave < 44 {
            let spacing = self.aisle_spacing();
            for x in (52..1300).step_by(spacing as usize) {
                d.rect(x - 20, 61, 41, 3, metal);
                for k in [-1, 1] {
                    d.rect(x + k * 18 - 1, 64, 3, 15, s);
                    d.rect(x + k * 17 - 1, 64, 2, 14, a);
                }
            }
        }
        if self.posts {
            for x in (52..1280).step_by(196) {
                let y = self.lip(x);
                d.rect(x - 3, y - 2, 7, 128 - y, shade);
                d.rect(x - 2, y - 1, 3, 126 - y, b);
                for k in [-1, 1] {
                    d.line((x, y + 22), (x + 23 * k, y - 2), metal);
                    d.line((x, y + 23), (x + 23 * k, y - 1), b)
                }
            }
        }
        if self.roof == Pylon {
            for x in [188, 461, 819, 1092] {
                d.rect(x - 5, 0, 11, 101, INK);
                d.rect(x - 3, 0, 7, 99, metal);
                d.rect(x - 1, 0, 3, 97, if v.night() { ICE } else { b });
                for k in [-1, 1] {
                    d.line((x, 1), (x + k * 122, self.eave), ICE)
                }
            }
        }
        for x in 0..1280 {
            let u = x % w;
            match self.front {
                Front::Track | Front::Octagon => {
                    let y = 126
                        - if self.front == Front::Octagon {
                            ((x - 640i32).abs() - 210).max(0).min(186) / 13
                        } else {
                            (x - 640).pow(2) / 57000
                        };
                    d.rect(x, y, 1, 142 - y, [159, 73, 55]);
                    for i in 0..4 {
                        d.put(x, y + 2 + i * 4, [233, 196, 173])
                    }
                }
                Front::Glass => {
                    d.rect(x, 122, 1, 18, if u < 2 { metal } else { [69, 99, 124] });
                    d.rect(x, 125 + u % 12, 1, 2, [99, 135, 156]);
                }
                Front::Stone => {
                    for i in 0..4 {
                        d.rect(
                            x,
                            126 + i * 4,
                            1,
                            3,
                            if (x + i * 6) % 12 == 0 {
                                shade
                            } else {
                                mix(b, INK, (x / 12 + i) % 5 * 6)
                            },
                        )
                    }
                }
                Front::Stripe | Front::Mosaic => {
                    d.rect(x, 128, 1, 12, if u < w / 3 { a } else { s });
                    d.rect(x, 131, 1, 4, shade)
                }
                Front::Rail | Front::Mesh | Front::Fence => {
                    d.rect(x, 131, 1, 10, mix(s, INK, 28));
                    d.put(x, 132, a);
                    if self.front == Front::Mesh {
                        for j in 0..25 {
                            if (j + x) % 8 == 0 || (j - x) % 8 == 0 {
                                d.put(x, 113 + j, [107, 122, 128])
                            }
                        }
                    }
                    if self.front == Front::Fence && x % 7 == 0 {
                        d.rect(x, 114, 1, 25, metal)
                    }
                    if x % 24 == 0 {
                        d.rect(x, 120, 2, 18, b)
                    }
                    d.put(x, 120, metal)
                }
            }
        }
    }
}
