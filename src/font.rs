//! Texto: fonte do próprio sistema (não embute nada no APK) rasterizada com fontdue

use std::collections::HashMap;

use crate::draw::{Surface, blend};

pub struct Font {
    font: fontdue::Font,
    cache: HashMap<(char, u16), (fontdue::Metrics, Vec<u8>)>,
}

const SYSTEM_FONTS: [&str; 4] = [
    "/system/fonts/Roboto-Regular.ttf",
    "/system/fonts/RobotoStatic-Regular.ttf",
    "/system/fonts/NotoSans-Regular.ttf",
    "/system/fonts/DroidSans.ttf",
];

impl Font {
    pub fn load_system() -> Option<Font> {
        let font = SYSTEM_FONTS.iter().find_map(|p| Font::from_file(p));
        if font.is_none() {
            log::warn!("nenhuma fonte do sistema encontrada; sem texto");
        }
        font
    }

    pub fn from_file(path: &str) -> Option<Font> {
        let bytes = std::fs::read(path).ok()?;
        match fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) {
            Ok(font) => {
                log::info!("fonte: {path}");
                Some(Font {
                    font,
                    cache: HashMap::new(),
                })
            }
            Err(e) => {
                log::warn!("fonte {path} inválida: {e}");
                None
            }
        }
    }

    fn glyph(&mut self, c: char, size: u16) -> &(fontdue::Metrics, Vec<u8>) {
        let font = &self.font;
        self.cache
            .entry((c, size))
            .or_insert_with(|| font.rasterize(c, size as f32))
    }

    pub fn width(&mut self, text: &str, size: u16) -> i32 {
        text.chars()
            .map(|c| self.glyph(c, size).0.advance_width)
            .sum::<f32>()
            .round() as i32
    }

    /// Corta o texto com "…" se passar de `max_w` pixels
    pub fn fit(&mut self, text: &str, size: u16, max_w: i32) -> String {
        if self.width(text, size) <= max_w {
            return text.to_string();
        }
        let ell = self.width("…", size);
        let mut out = String::new();
        let mut w = 0.0;
        for c in text.chars() {
            let adv = self.glyph(c, size).0.advance_width;
            if (w + adv).round() as i32 + ell > max_w {
                break;
            }
            w += adv;
            out.push(c);
        }
        out.push('…');
        out
    }

    pub fn draw(
        &mut self,
        s: &mut Surface,
        text: &str,
        x: i32,
        baseline: i32,
        size: u16,
        color: u32,
    ) {
        let mut pen = x as f32;
        for c in text.chars() {
            let (m, bitmap) = self.glyph(c, size);
            let gx = pen.round() as i32 + m.xmin;
            let gy = baseline - m.height as i32 - m.ymin;
            for row in 0..m.height as i32 {
                let dy = gy + row;
                if dy < s.top || dy >= s.bottom {
                    continue;
                }
                for col in 0..m.width as i32 {
                    let dx = gx + col;
                    if dx < 0 || dx >= s.w {
                        continue;
                    }
                    let a = bitmap[(row * m.width as i32 + col) as usize] as u32;
                    if a == 0 {
                        continue;
                    }
                    let i = (dy * s.stride + dx) as usize;
                    s.px[i] = blend(s.px[i], color, a);
                }
            }
            pen += m.advance_width;
        }
    }
}
