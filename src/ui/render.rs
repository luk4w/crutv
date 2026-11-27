//! Desenho da tela

use super::{
    BANNER_H, BANNER_W, BAR_CIRCLE_R, BAR_LABEL_SIZE, BAR_X, BAR_Y, BG, CARD_H, CARD_R, CARD_W,
    CLOCK_SIZE, FOCUS_SCALE, H, ICON_DARK, LABEL_SIZE, LEFT, PANEL_BG, PANEL_ITEM_H, PANEL_W,
    PANEL_X, PANEL_Y, PanelKind, ROW_STEP, ROW_TITLE_SIZE, ROW0_Y, STEP, State, TEXT, TEXT_DIM,
    TILE, TILE_TEXT_SIZE, VISIBLE, W, WHITE,
};
use crate::draw::{Image, Rect, Surface};

impl State {
    pub fn render(&mut self, s: &mut Surface) {
        s.fill(BG);
        self.draw_bar(s);
        self.draw_rows(s);
        self.draw_panel(s);
    }

    fn text_size(&self, base: f32) -> u16 {
        (base * self.font_scale.clamp(0.85, 1.4)).round() as u16
    }

    fn draw_rows(&mut self, s: &mut Surface) {
        let title_size = self.text_size(ROW_TITLE_SIZE);
        let focus = self.focused_app();

        for (n, r) in self.visible_rows().into_iter().enumerate() {
            let y = ROW0_Y + n as f32 * ROW_STEP;
            let row_focused = self.bar_sel.is_none() && r == self.row;

            let title = if r == 0 {
                self.text.apps
            } else {
                self.text.other_apps
            };
            if let Some(f) = self.font.as_mut() {
                let color = if row_focused { TEXT } else { TEXT_DIM };
                f.draw(s, title, LEFT as i32, y as i32 - 18, title_size, color);
            }

            // Cards com foco por último, do menor pro maior (o focado fica por cima)
            let off = self.anim.scroll[r];
            let first = (off / STEP).floor().max(0.0) as usize;
            let end = (first + VISIBLE + 2).min(self.rows[r].items.len());
            let mut growing = Vec::new();
            for k in first..end {
                let app = self.rows[r].items[k];
                // Posição inteira: o banner é copiado direto, sem interpolar
                let x = (LEFT + k as f32 * STEP - off).round();
                let alpha = ((x - (LEFT - STEP)) / STEP).clamp(0.0, 1.0);
                let rect = Rect::new(x, y, CARD_W, CARD_H);
                match self.grow_of(app) {
                    g if g > 0.0 => growing.push((g, app, rect, alpha)),
                    _ => self.draw_card(s, app, rect, 0.0, alpha, false),
                }
            }
            growing.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (g, app, rect, alpha) in growing {
                self.draw_card(s, app, rect, g, alpha, Some(app) == focus);
            }
        }
    }

    /// `grow` 0..1 = foco (cresce e ganha borda); `label` = nome embaixo
    fn draw_card(
        &mut self,
        s: &mut Surface,
        i: usize,
        rect: Rect,
        grow: f32,
        alpha: f32,
        label: bool,
    ) {
        if alpha <= 0.0 {
            return;
        }
        let tile_size = self.text_size(TILE_TEXT_SIZE);
        let label_size = self.text_size(LABEL_SIZE);
        let r = if grow > 0.0 {
            rect.scale(1.0 + (FOCUS_SCALE - 1.0) * grow)
        } else {
            rect
        };
        let a = (alpha * 255.0) as u32;

        let app = &self.apps[i];
        match &app.banner {
            Some(px) => s.image_rounded(
                Image {
                    px,
                    w: BANNER_W,
                    h: BANNER_H,
                },
                r,
                CARD_R,
                a,
            ),
            None => {
                s.rounded_rect(r, CARD_R, TILE, a);
                if let Some(f) = self.font.as_mut().filter(|_| alpha > 0.8) {
                    let t = f.fit(&app.label, tile_size, r.w as i32 - 20);
                    let tw = f.width(&t, tile_size);
                    let baseline = (r.y + r.h / 2.0) as i32 + tile_size as i32 / 3;
                    let x = (r.x + (r.w - tw as f32) / 2.0) as i32;
                    f.draw(s, &t, x, baseline, tile_size, TEXT);
                }
            }
        }

        if grow > 0.0 {
            s.rounded_ring(r, CARD_R, 2.0, WHITE, (grow * alpha * 255.0) as u32);
        }
        if label
            && grow > 0.5
            && let Some(f) = self.font.as_mut()
        {
            let t = f.fit(&app.label, label_size, (CARD_W * 1.6) as i32);
            let baseline = (r.y + r.h) as i32 + 12 + label_size as i32;
            f.draw(s, &t, r.x as i32, baseline, label_size, TEXT);
        }
    }

    fn draw_bar(&mut self, s: &mut Surface) {
        let label_size = self.text_size(BAR_LABEL_SIZE);
        for (i, item) in self.bar.iter().enumerate() {
            let (x, m) = (BAR_X[i], &item.icon);
            let g = self.anim.bar[i];
            if g > 0.0 {
                let radius = BAR_CIRCLE_R as f32 * (0.7 + 0.3 * g);
                s.circle(x, BAR_Y, radius, WHITE, (g * 255.0) as u32);
                s.mask(&m.alpha, m.size, x, BAR_Y, ICON_DARK, (g * 255.0) as u32);
            }
            if g < 1.0 {
                let a = (215.0 * (1.0 - g)) as u32;
                s.mask(&m.alpha, m.size, x, BAR_Y, WHITE, a);
            }
            // Nome embaixo (com o painel aberto, o título dele já diz)
            if self.bar_sel == Some(i)
                && g > 0.5
                && self.panel.is_none()
                && let Some(f) = self.font.as_mut()
            {
                let t = &item.app.label;
                let tw = f.width(t, label_size);
                let tx = (x - tw / 2).clamp(16, W - 16 - tw);
                let baseline = BAR_Y + BAR_CIRCLE_R + 10 + label_size as i32;
                f.draw(s, t, tx, baseline, label_size, TEXT);
            }
        }

        let size = self.text_size(CLOCK_SIZE);
        if !self.clock.is_empty()
            && let Some(f) = self.font.as_mut()
        {
            let tw = f.width(&self.clock, size);
            let baseline = BAR_Y + size as i32 * 7 / 20;
            f.draw(s, &self.clock, W - LEFT as i32 - tw, baseline, size, TEXT);
        }
    }

    fn draw_panel(&mut self, s: &mut Surface) {
        let Some(p) = self.panel else { return };
        let size = self.text_size(LABEL_SIZE);
        let title_size = self.text_size(ROW_TITLE_SIZE);
        let head = 46;
        let items: Vec<String> = self
            .panel_items(p.kind)
            .into_iter()
            .map(str::to_string)
            .collect();
        let h = head + items.len() as i32 * PANEL_ITEM_H + 10;
        let (title, x, y) = match p.kind {
            PanelKind::Inputs => (self.text.inputs.to_string(), PANEL_X, PANEL_Y),
            PanelKind::App => {
                let label = self.target().map(|a| a.label.clone()).unwrap_or_default();
                let (cx, cy) = self.focused_card_pos();
                let below = cy + (CARD_H * FOCUS_SCALE) as i32 + 8;
                let y = if below + h <= H - 16 {
                    below
                } else {
                    cy - h - 16
                };
                (label, cx.clamp(16, W - 16 - PANEL_W), y)
            }
        };
        s.rounded_rect(
            Rect::new(x as f32, y as f32, PANEL_W as f32, h as f32),
            10.0,
            PANEL_BG,
            255,
        );

        let Some(f) = self.font.as_mut() else { return };
        let t = f.fit(&title, title_size, PANEL_W - 40);
        f.draw(s, &t, x + 20, y + 32, title_size, TEXT_DIM);
        for (i, item) in items.iter().enumerate() {
            let iy = y + head + i as i32 * PANEL_ITEM_H;
            let focused = i == p.sel;
            if focused {
                let r = Rect::new(
                    (x + 8) as f32,
                    iy as f32,
                    (PANEL_W - 16) as f32,
                    (PANEL_ITEM_H - 4) as f32,
                );
                s.rounded_rect(r, 8.0, WHITE, 255);
            }
            let t = f.fit(item, size, PANEL_W - 48);
            let color = if focused { ICON_DARK } else { TEXT };
            let baseline = iy + (PANEL_ITEM_H - 4) / 2 + size as i32 / 3;
            f.draw(s, &t, x + 24, baseline, size, color);
        }
    }

    fn focused_card_pos(&self) -> (i32, i32) {
        let row = &self.rows[self.row];
        let rect = Rect::new(
            LEFT + (row.sel - row.scroll) as f32 * STEP,
            ROW0_Y + self.screen_row(self.row) as f32 * ROW_STEP,
            CARD_W,
            CARD_H,
        )
        .scale(FOCUS_SCALE);
        (rect.x as i32, rect.y as i32)
    }
}
