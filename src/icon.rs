//! Ícones vetoriais (paths SVG) rasterizados em Rust
//! Subconjunto de SVG: comandos M L H V C S Z, regra nonzero

// Material Icons (Apache 2.0), viewBox 24x24
const SETTINGS: &str = "M19.14,12.94c0.04-0.3,0.06-0.61,0.06-0.94c0-0.32-0.02-0.64-0.07-0.94l2.03-1.58\
c0.18-0.14,0.23-0.41,0.12-0.61l-1.92-3.32c-0.12-0.22-0.37-0.29-0.59-0.22l-2.39,0.96\
c-0.5-0.38-1.03-0.7-1.62-0.94L14.4,2.81c-0.04-0.24-0.24-0.41-0.48-0.41h-3.84\
c-0.24,0-0.43,0.17-0.47,0.41L9.25,5.35C8.66,5.59,8.12,5.92,7.63,6.29L5.24,5.33\
c-0.22-0.08-0.47,0-0.59,0.22L2.74,8.87C2.62,9.08,2.66,9.34,2.86,9.48l2.03,1.58\
C4.84,11.36,4.8,11.69,4.8,12s0.02,0.64,0.07,0.94l-2.03,1.58c-0.18,0.14-0.23,0.41-0.12,0.61\
l1.92,3.32c0.12,0.22,0.37,0.29,0.59,0.22l2.39-0.96c0.5,0.38,1.03,0.7,1.62,0.94l0.36,2.54\
c0.05,0.24,0.24,0.41,0.48,0.41h3.84c0.24,0,0.44-0.17,0.47-0.41l0.36-2.54\
c0.59-0.24,1.13-0.56,1.62-0.94l2.39,0.96c0.22,0.08,0.47,0,0.59-0.22l1.92-3.32\
c0.12-0.22,0.07-0.47-0.12-0.61L19.14,12.94z\
M12,15.6c-1.98,0-3.6-1.62-3.6-3.6s1.62-3.6,3.6-3.6s3.6,1.62,3.6,3.6S13.98,15.6,12,15.6z";

const MIC: &str = "M12 14c1.66 0 2.99-1.34 2.99-3L15 5c0-1.66-1.34-3-3-3S9 3.34 9 5v6c0 1.66 1.34 3 3 3z\
m5.3-3c0 3-2.54 5.1-5.3 5.1S6.7 14 6.7 11H5c0 3.41 2.72 6.23 6 6.72V21h2v-3.28c3.28-.48 6-3.3 6-6.72h-1.7z";

const KEYBOARD: &str = "M20 5H4c-1.1 0-1.99.9-1.99 2L2 17c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V7c0-1.1-.9-2-2-2z\
m-9 3h2v2h-2V8zm0 3h2v2h-2v-2zM8 8h2v2H8V8zm0 3h2v2H8v-2zm-1 2H5v-2h2v2zm0-3H5V8h2v2z\
m9 7H8v-2h8v2zm0-4h-2v-2h2v2zm0-3h-2V8h2v2zm3 3h-2v-2h2v2zm0-3h-2V8h2v2z";

const INPUT: &str = "M21 3.01H3c-1.1 0-2 .9-2 2V9h2V4.99h18v14.03H3V15H1v4.01c0 1.1.9 1.98 2 1.98h18\
c1.1 0 2-.88 2-1.98v-14c0-1.11-.9-2-2-2zM11 16l4-4-4-4v3H1v2h10v3z";

pub struct Mask {
    pub size: i32,
    pub alpha: Vec<u8>,
}

pub fn mic(size: i32) -> Mask {
    material(MIC, size)
}

pub fn keyboard(size: i32) -> Mask {
    material(KEYBOARD, size)
}

pub fn input(size: i32) -> Mask {
    material(INPUT, size)
}

pub fn settings(size: i32) -> Mask {
    material(SETTINGS, size)
}

fn material(path: &str, size: i32) -> Mask {
    rasterize(&flatten(path), 24.0, size)
}

fn flatten(path: &str) -> Vec<Vec<(f32, f32)>> {
    let mut polys: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur = (0.0f32, 0.0f32);
    let mut start = cur;
    let mut last_ctrl: Option<(f32, f32)> = None;
    let mut cmd = 'M';
    let mut toks = Tokens::new(path);

    while let Some(t) = toks.peek() {
        if let Tok::Cmd(c) = t {
            cmd = c;
            toks.next();
            if c == 'z' || c == 'Z' {
                if let Some(p) = polys.last_mut() {
                    p.push(start);
                }
                cur = start;
                last_ctrl = None;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { cur } else { (0.0, 0.0) };
        let pt = |toks: &mut Tokens| -> (f32, f32) { (toks.num() + base.0, toks.num() + base.1) };
        match cmd.to_ascii_uppercase() {
            'M' => {
                cur = pt(&mut toks);
                start = cur;
                polys.push(vec![cur]);
                // Pares seguintes ao M viram L
                cmd = if rel { 'l' } else { 'L' };
                last_ctrl = None;
            }
            'L' => {
                cur = pt(&mut toks);
                polys.last_mut().unwrap().push(cur);
                last_ctrl = None;
            }
            'H' => {
                cur.0 = toks.num() + if rel { cur.0 } else { 0.0 };
                polys.last_mut().unwrap().push(cur);
                last_ctrl = None;
            }
            'V' => {
                cur.1 = toks.num() + if rel { cur.1 } else { 0.0 };
                polys.last_mut().unwrap().push(cur);
                last_ctrl = None;
            }
            'C' | 'S' => {
                let c1 = if cmd.eq_ignore_ascii_case(&'C') {
                    pt(&mut toks)
                } else {
                    // S: primeiro controle é o reflexo do último
                    last_ctrl.map_or(cur, |(x, y)| (2.0 * cur.0 - x, 2.0 * cur.1 - y))
                };
                let c2 = pt(&mut toks);
                let end = pt(&mut toks);
                let poly = polys.last_mut().unwrap();
                const STEPS: usize = 8;
                for i in 1..=STEPS {
                    let t = i as f32 / STEPS as f32;
                    let u = 1.0 - t;
                    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    poly.push((
                        a * cur.0 + b * c1.0 + c * c2.0 + d * end.0,
                        a * cur.1 + b * c1.1 + c * c2.1 + d * end.1,
                    ));
                }
                last_ctrl = Some(c2);
                cur = end;
            }
            other => panic!("comando SVG não suportado: {other}"),
        }
    }
    polys
}

fn rasterize(polys: &[Vec<(f32, f32)>], view: f32, size: i32) -> Mask {
    const SUB: usize = 4;
    let k = size as f32 / view;
    let mut acc = vec![0f32; (size * size) as usize];
    let mut hits: Vec<(f32, i32)> = Vec::new();

    for py in 0..size {
        for sy in 0..SUB {
            let y = (py as f32 + (sy as f32 + 0.5) / SUB as f32) / k;
            hits.clear();
            for poly in polys {
                for w in poly.windows(2) {
                    let ((x0, y0), (x1, y1)) = (w[0], w[1]);
                    if (y0 <= y) != (y1 <= y) {
                        let x = x0 + (y - y0) / (y1 - y0) * (x1 - x0);
                        hits.push((x * k, if y1 > y0 { 1 } else { -1 }));
                    }
                }
            }
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut winding = 0;
            for i in 0..hits.len() {
                winding += hits[i].1;
                if winding != 0 && i + 1 < hits.len() {
                    add_span(
                        &mut acc,
                        py,
                        size,
                        hits[i].0,
                        hits[i + 1].0,
                        1.0 / SUB as f32,
                    );
                }
            }
        }
    }
    let alpha = acc
        .iter()
        .map(|&c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
        .collect();
    Mask { size, alpha }
}

fn add_span(acc: &mut [f32], py: i32, size: i32, x0: f32, x1: f32, w: f32) {
    let (x0, x1) = (x0.max(0.0), x1.min(size as f32));
    if x1 <= x0 {
        return;
    }
    let row = (py * size) as usize;
    let (first, last) = (x0.floor() as i32, (x1.ceil() as i32 - 1).min(size - 1));
    for px in first..=last {
        let overlap = (x1.min(px as f32 + 1.0) - x0.max(px as f32)).max(0.0);
        acc[row + px as usize] += overlap * w;
    }
}

#[derive(Clone, Copy)]
enum Tok {
    Cmd(char),
    Num(f32),
}

struct Tokens<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Tokens<'a> {
    fn new(s: &'a str) -> Self {
        Tokens {
            s: s.as_bytes(),
            i: 0,
        }
    }

    fn skip_sep(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b',' | b' ' | b'\n' | b'\t') {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<Tok> {
        let save = self.i;
        let t = self.next();
        self.i = save;
        t
    }

    fn next(&mut self) -> Option<Tok> {
        self.skip_sep();
        let c = *self.s.get(self.i)?;
        if c.is_ascii_alphabetic() {
            self.i += 1;
            return Some(Tok::Cmd(c as char));
        }
        // Sinal, dígitos e no máximo um ponto (outro ponto começa outro número)
        let start = self.i;
        if c == b'-' || c == b'+' {
            self.i += 1;
        }
        let mut dot = false;
        while let Some(&d) = self.s.get(self.i) {
            if d.is_ascii_digit() {
                self.i += 1;
            } else if d == b'.' && !dot {
                dot = true;
                self.i += 1;
            } else {
                break;
            }
        }
        let text = std::str::from_utf8(&self.s[start..self.i]).ok()?;
        text.parse().ok().map(Tok::Num)
    }

    fn num(&mut self) -> f32 {
        match self.next() {
            Some(Tok::Num(n)) => n,
            _ => panic!("número esperado no path SVG"),
        }
    }
}
