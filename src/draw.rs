//! Desenho por software (sem GPU) num buffer de pixels

/// Superfície RGBA_8888 (bytes R,G,B,A na memória)
pub struct Surface<'a> {
    pub px: &'a mut [u32],
    pub w: i32,
    pub h: i32,
    pub stride: i32,
    pub(crate) top: i32,
    pub(crate) bottom: i32,
}

impl<'a> Surface<'a> {
    pub fn new(px: &'a mut [u32], w: i32, h: i32, stride: i32) -> Surface<'a> {
        Surface {
            px,
            w,
            h,
            stride,
            top: 0,
            bottom: h,
        }
    }

    pub fn clip_rows(&mut self, top: i32, bottom: i32) {
        self.top = top.clamp(0, self.h);
        self.bottom = bottom.clamp(self.top, self.h);
    }
}

/// 0xRRGGBB -> pixel RGBA_8888 little-endian
pub const fn rgb(c: u32) -> u32 {
    let r = (c >> 16) & 0xFF;
    let g = (c >> 8) & 0xFF;
    let b = c & 0xFF;
    r | (g << 8) | (b << 16) | 0xFF00_0000
}

/// Pixel ARGB do Android -> (RGBA, alpha)
#[inline]
fn argb(c: u32) -> (u32, u32) {
    let rgba = ((c >> 16) & 0xFF) | (c & 0xFF00) | ((c & 0xFF) << 16) | 0xFF00_0000;
    (rgba, c >> 24)
}

#[inline]
pub(crate) fn blend(dst: u32, src: u32, a: u32) -> u32 {
    if a >= 255 {
        return src;
    }
    let ia = 255 - a;
    let mix = |s: u32| (((src >> s) & 0xFF) * a + ((dst >> s) & 0xFF) * ia) / 255;
    mix(0) | (mix(8) << 8) | (mix(16) << 16) | 0xFF00_0000
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn scale(self, k: f32) -> Rect {
        let (w, h) = (self.w * k, self.h * k);
        Rect::new(
            self.x - (w - self.w) / 2.0,
            self.y - (h - self.h) / 2.0,
            w,
            h,
        )
    }

    pub fn grow(self, t: f32) -> Rect {
        Rect::new(self.x - t, self.y - t, self.w + 2.0 * t, self.h + 2.0 * t)
    }
}

/// Imagem ARGB (0xAARRGGBB, formato do Android)
#[derive(Clone, Copy)]
pub struct Image<'a> {
    pub px: &'a [u32],
    pub w: i32,
    pub h: i32,
}

impl Surface<'_> {
    pub fn fill(&mut self, color: u32) {
        for y in self.top..self.bottom {
            let row = (y * self.stride) as usize;
            self.px[row..row + self.w as usize].fill(color);
        }
    }

    /// Preenche a forma `inside(dx, dy)` (relativa ao centro) com antialiasing 4x
    fn shape(
        &mut self,
        cx: i32,
        cy: i32,
        r: i32,
        color: u32,
        alpha: u32,
        inside: impl Fn(f32, f32) -> bool,
    ) {
        const SAMPLES: [(f32, f32); 4] = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
        for y in (cy - r - 1).max(self.top)..(cy + r + 1).min(self.bottom) {
            for x in (cx - r - 1).max(0)..(cx + r + 1).min(self.w) {
                let hits = SAMPLES
                    .iter()
                    .filter(|(sx, sy)| inside(x as f32 + sx - cx as f32, y as f32 + sy - cy as f32))
                    .count() as u32;
                if hits > 0 {
                    let i = (y * self.stride + x) as usize;
                    self.px[i] = blend(self.px[i], color, hits * alpha / 4);
                }
            }
        }
    }

    pub fn circle(&mut self, cx: i32, cy: i32, r: f32, color: u32, alpha: u32) {
        let rr = r * r;
        self.shape(cx, cy, r.ceil() as i32, color, alpha, |dx, dy| {
            dx * dx + dy * dy <= rr
        });
    }

    pub fn mask(&mut self, alpha: &[u8], size: i32, cx: i32, cy: i32, color: u32, opacity: u32) {
        let (x0, y0) = (cx - size / 2, cy - size / 2);
        for my in 0..size {
            let y = y0 + my;
            if y < self.top || y >= self.bottom {
                continue;
            }
            for mx in 0..size {
                let x = x0 + mx;
                let a = alpha[(my * size + mx) as usize] as u32 * opacity / 255;
                if a == 0 || x < 0 || x >= self.w {
                    continue;
                }
                let i = (y * self.stride + x) as usize;
                self.px[i] = blend(self.px[i], color, a);
            }
        }
    }

    /// Percorre um retângulo arredondado: somente a borda calcula distância (`edge`, dist < 0 é dentro); 
    /// o miolo vai em faixas pro `span`, sem conta. `inset` encolhe o miolo
    fn rounded_walk(
        &mut self,
        rect: Rect,
        r: f32,
        inset: f32,
        mut edge: impl FnMut(&mut u32, f32, i32, i32),
        mut span: impl FnMut(&mut [u32], i32, i32),
    ) {
        let Rect { x, y, w, h } = rect;
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let (hw, hh) = (w / 2.0, h / 2.0);
        let (cx, cy) = (x + hw, y + hh);
        let y0 = ((y - 1.0).floor() as i32).max(self.top);
        let y1 = ((y + h + 1.0).ceil() as i32).min(self.bottom);
        let x0 = ((x - 1.0).floor() as i32).max(0);
        let x1 = ((x + w + 1.0).ceil() as i32).min(self.w);
        if x0 >= x1 {
            return;
        }
        // Cobertura total quando dist <= -(0.5 + inset)
        let lim = r - 0.5 - inset;
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            let qy = (fy - cy).abs() - (hh - r);
            // Meia-largura do miolo nesta linha (None = linha toda é borda)
            let half = if qy > lim {
                None
            } else if qy <= 0.0 {
                Some(hw - r + lim)
            } else {
                Some(hw - r)
            };
            let (ia, ib) = match half {
                Some(hi) if hi >= 0.0 => {
                    let a = ((cx - hi - 0.5).ceil() as i32).max(x0);
                    let b = ((cx + hi - 0.5).floor() as i32 + 1).min(x1);
                    if a < b { (a, b) } else { (x1, x1) }
                }
                _ => (x1, x1),
            };
            let row = (py * self.stride) as usize;
            for px in (x0..ia).chain(ib.max(ia)..x1) {
                let qx = (px as f32 + 0.5 - cx).abs() - (hw - r);
                let dist = match (qx > 0.0, qy > 0.0) {
                    (false, false) => qx.max(qy) - r,
                    (true, false) => qx - r,
                    (false, true) => qy - r,
                    (true, true) => (qx * qx + qy * qy).sqrt() - r,
                };
                edge(&mut self.px[row + px as usize], dist, px, py);
            }
            if ia < ib {
                span(&mut self.px[row + ia as usize..row + ib as usize], ia, py);
            }
        }
    }

    pub fn rounded_rect(&mut self, rect: Rect, r: f32, color: u32, alpha: u32) {
        self.rounded_walk(
            rect,
            r,
            0.0,
            |p, d, _, _| {
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    *p = blend(*p, color, (cov * alpha as f32) as u32);
                }
            },
            |row, _, _| {
                if alpha >= 255 {
                    row.fill(color);
                } else {
                    row.iter_mut().for_each(|p| *p = blend(*p, color, alpha));
                }
            },
        );
    }

    /// Contorno arredondado de espessura `t`, por fora do retângulo
    pub fn rounded_ring(&mut self, rect: Rect, r: f32, t: f32, color: u32, alpha: u32) {
        self.rounded_walk(
            rect.grow(t),
            r + t,
            t + 1.0,
            |p, d, _, _| {
                // d mede a partir da borda externa; o anel vai de -t até 0
                let cov = (0.5 - d).clamp(0.0, 1.0) * (d + t + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    *p = blend(*p, color, (cov * alpha as f32) as u32);
                }
            },
            |_, _, _| {},
        );
    }

    /// Imagem ARGB recortada num retângulo arredondado. No tamanho exato vira cópia direta;
    /// senão, bilinear em inteiros
    pub fn image_rounded(&mut self, img: Image, rect: Rect, r: f32, alpha: u32) {
        let Image {
            px: src,
            w: sw,
            h: sh,
        } = img;
        let exact = rect.w == sw as f32
            && rect.h == sh as f32
            && rect.x.fract() == 0.0
            && rect.y.fract() == 0.0;
        let (ox, oy) = (rect.x as i32, rect.y as i32);
        // Posição na imagem de origem, em ponto fixo (parte inteira, fração 0..256)
        let (kx, ky) = (sw as f32 / rect.w, sh as f32 / rect.h);
        let map = |p: i32, start: f32, k: f32, size: i32| -> (i32, u32) {
            let f = ((p as f32 + 0.5 - start) * k - 0.5).clamp(0.0, (size - 1) as f32);
            (f as i32, ((f - f.floor()) * 256.0) as u32)
        };
        let fetch = |x: i32, y: i32| -> u32 {
            if exact {
                src[((y - oy).clamp(0, sh - 1) * sw + (x - ox).clamp(0, sw - 1)) as usize]
            } else {
                let (sx, tx) = map(x, rect.x, kx, sw);
                let (sy, ty) = map(y, rect.y, ky, sh);
                let (sx1, sy1) = ((sx + 1).min(sw - 1), (sy + 1).min(sh - 1));
                let p = |x: i32, y: i32| src[(y * sw + x) as usize];
                lerp(
                    lerp(p(sx, sy), p(sx1, sy), tx),
                    lerp(p(sx, sy1), p(sx1, sy1), tx),
                    ty,
                )
            }
        };
        // Coluna de origem de cada coluna da tela, calculada uma vez
        let col0 = ((rect.x - 1.0).floor() as i32).max(0);
        let cols: Vec<(usize, usize, u32)> = if exact {
            Vec::new()
        } else {
            let col1 = ((rect.x + rect.w + 1.0).ceil() as i32).min(self.w);
            (col0..col1.max(col0))
                .map(|x| {
                    let (sx, tx) = map(x, rect.x, kx, sw);
                    (sx as usize, (sx + 1).min(sw - 1) as usize, tx)
                })
                .collect()
        };
        let put = |dst: &mut u32, c: u32, a: u32| {
            let (rgba, ca) = argb(c);
            let a = ca * a / 255;
            if a >= 255 {
                *dst = rgba;
            } else if a > 0 {
                *dst = blend(*dst, rgba, a);
            }
        };
        self.rounded_walk(
            rect,
            r,
            0.0,
            |p, d, x, y| {
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    put(p, fetch(x, y), (cov * alpha as f32) as u32);
                }
            },
            |row, x0, y| {
                if exact {
                    let start = ((y - oy).clamp(0, sh - 1) * sw + (x0 - ox)) as usize;
                    let n = row.len();
                    let line = &src[start..start + n];
                    if alpha >= 255 {
                        for (d, &c) in row.iter_mut().zip(line) {
                            if c >> 24 == 0xFF {
                                *d = argb(c).0;
                            } else {
                                put(d, c, 255);
                            }
                        }
                    } else {
                        for (d, &c) in row.iter_mut().zip(line) {
                            put(d, c, alpha);
                        }
                    }
                } else {
                    let (sy, ty) = map(y, rect.y, ky, sh);
                    let sy1 = (sy + 1).min(sh - 1);
                    let (r0, r1) = (&src[(sy * sw) as usize..], &src[(sy1 * sw) as usize..]);
                    let cs = &cols[(x0 - col0) as usize..];
                    for (d, &(sx, sx1, tx)) in row.iter_mut().zip(cs) {
                        let c = lerp(lerp(r0[sx], r0[sx1], tx), lerp(r1[sx], r1[sx1], tx), ty);
                        put(d, c, alpha);
                    }
                }
            },
        );
    }
}

/// Mistura dois pixels de 32 bits (4 canais) com peso `t` 0..256, usando inteiros:
/// dois canais por multiplicação (truque do 0x00FF00FF)
#[inline]
fn lerp(a: u32, b: u32, t: u32) -> u32 {
    let it = 256 - t;
    let rb = (((a & 0x00FF_00FF) * it + (b & 0x00FF_00FF) * t) >> 8) & 0x00FF_00FF;
    let ag = (((a >> 8) & 0x00FF_00FF) * it + ((b >> 8) & 0x00FF_00FF) * t) & 0xFF00_FF00;
    rb | ag
}
