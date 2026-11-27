//! Animações e a faixa da tela que cada quadro mudou

use super::{BAR_CIRCLE_R, BAR_Y, CARD_H, H, ROW_STEP, ROW0_Y, STEP, State};

/// Constante de tempo (ease-out): ~95% do caminho em 3x isso (~170 ms)
const TAU_MS: f32 = 55.0;

const BAR_BAND: (i32, i32) = (0, BAR_Y + BAR_CIRCLE_R + 48);

#[derive(Default)]
pub(super) struct Anim {
    /// Deslocamento de cada fileira, em px
    pub scroll: [f32; 2],
    /// (índice em `apps`, foco 0..1)
    pub grow: Vec<(usize, f32)>,
    /// Foco de cada item da barra, 0..1
    pub bar: [f32; 4],
    /// Linhas mudadas no último `tick`; vazio se top >= bottom
    band: (i32, i32),
}

impl Anim {
    fn touch(&mut self, (top, bottom): (i32, i32)) {
        self.band = if self.band.0 >= self.band.1 {
            (top, bottom)
        } else {
            (self.band.0.min(top), self.band.1.max(bottom))
        };
    }
}

/// Aproxima `v` de `target` (fração `k` do caminho). Retorna true se ainda não chegou
fn approach(v: &mut f32, target: f32, k: f32, eps: f32) -> bool {
    *v += (target - *v) * k;
    if (target - *v).abs() < eps {
        *v = target;
        false
    } else {
        true
    }
}

impl State {
    pub fn snap(&mut self) {
        for (s, row) in self.anim.scroll.iter_mut().zip(&self.rows) {
            *s = row.scroll as f32 * STEP;
        }
        self.anim.grow = self.focused_app().map(|i| (i, 1.0)).into_iter().collect();
        for (i, b) in self.anim.bar.iter_mut().enumerate() {
            *b = if self.bar_sel == Some(i) { 1.0 } else { 0.0 };
        }
    }

    /// Avança as animações em `dt_ms`. Retorna true enquanto alguma ainda se mexe
    pub fn tick(&mut self, dt_ms: f32) -> bool {
        if self.anim_scale <= 0.0 {
            self.snap();
            self.anim.band = (0, H);
            return false;
        }
        let k = 1.0 - (-dt_ms / (TAU_MS * self.anim_scale)).exp();
        let mut moving = false;
        self.anim.band = (0, 0);

        for r in 0..self.rows.len() {
            let target = self.rows[r].scroll as f32 * STEP;
            let before = self.anim.scroll[r];
            moving |= approach(&mut self.anim.scroll[r], target, k, 0.5);
            if self.anim.scroll[r] != before {
                let band = self.row_band(r);
                self.anim.touch(band);
            }
        }

        let focus = self.focused_app();
        if let Some(f) = focus
            && !self.anim.grow.iter().any(|g| g.0 == f)
        {
            self.anim.grow.push((f, 0.0));
        }
        let mut changed = Vec::new();
        for g in &mut self.anim.grow {
            let target = if Some(g.0) == focus { 1.0 } else { 0.0 };
            let before = g.1;
            moving |= approach(&mut g.1, target, k, 0.01);
            if g.1 != before {
                changed.push(g.0);
            }
        }
        for app in changed {
            if let Some(r) = (0..self.rows.len()).find(|&r| self.rows[r].items.contains(&app)) {
                let band = self.row_band(r);
                self.anim.touch(band);
            }
        }
        self.anim.grow.retain(|g| g.1 > 0.0 || Some(g.0) == focus);

        for i in 0..self.bar.len() {
            let target = if self.bar_sel == Some(i) { 1.0 } else { 0.0 };
            let before = self.anim.bar[i];
            moving |= approach(&mut self.anim.bar[i], target, k, 0.01);
            if self.anim.bar[i] != before {
                self.anim.touch(BAR_BAND);
            }
        }
        moving
    }

    pub fn anim_band(&self) -> (i32, i32) {
        self.anim.band
    }

    fn row_band(&self, r: usize) -> (i32, i32) {
        let y = (ROW0_Y + self.screen_row(r) as f32 * ROW_STEP) as i32;
        (y - 50, y + CARD_H as i32 + 70)
    }

    pub(super) fn grow_of(&self, app: usize) -> f32 {
        self.anim
            .grow
            .iter()
            .find(|g| g.0 == app)
            .map_or(0.0, |g| g.1)
    }
}
