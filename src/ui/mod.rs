//! Tela e navegação, sem depender de Android. Layout no estilo da tela inicial do
//! Android TV: barra no topo e fileiras de banners

mod anim;
mod render;

use std::collections::HashMap;

use crate::draw::rgb;
use crate::font::Font;
use crate::icon::{self, Mask};
use crate::model::{App, Component, Input};
use crate::text::{self, Text};
use anim::Anim;

pub const W: i32 = 1280;
pub const H: i32 = 720;

/// Banner em RAM no tamanho do card sem foco: é copiado direto, sem redimensionar
pub const BANNER_W: i32 = CARD_W as i32;
pub const BANNER_H: i32 = CARD_H as i32;

// Cards
const CARD_W: f32 = 212.0;
const CARD_H: f32 = 119.0;
const CARD_R: f32 = 6.0;
const FOCUS_SCALE: f32 = 1.12;
const GAP: f32 = 16.0;
const LEFT: f32 = 56.0;
const STEP: f32 = CARD_W + GAP;
/// Cards inteiros que cabem numa fileira (o próximo aparece cortado na borda)
const VISIBLE: usize = ((W as f32 - LEFT) / STEP) as usize;

// Fileiras
const ROW0_Y: f32 = 172.0;
const ROW_STEP: f32 = CARD_H + 118.0;

// Barra do topo
const BAR_Y: i32 = 62;
const BAR_ICON: i32 = 30;
const BAR_CIRCLE_R: i32 = 26;
const BAR_STEP: i32 = 2 * BAR_CIRCLE_R + 14;
/// Espaço do relógio (cabe "12:59 PM")
const CLOCK_W: i32 = 92;
/// Centro de cada item: voz, teclado | entradas, configurações
const BAR_X: [i32; 4] = [
    LEFT as i32 + BAR_CIRCLE_R,
    LEFT as i32 + BAR_CIRCLE_R + BAR_STEP,
    W - LEFT as i32 - CLOCK_W - 18 - BAR_CIRCLE_R - BAR_STEP,
    W - LEFT as i32 - CLOCK_W - 18 - BAR_CIRCLE_R,
];
const BAR_INPUTS: usize = 2;
const BAR_SETTINGS: usize = 3;

// Painel de entradas
const PANEL_W: i32 = 340;
const PANEL_ITEM_H: i32 = 52;
const PANEL_X: i32 = W - LEFT as i32 - PANEL_W;
const PANEL_Y: i32 = 112;

// Cores
const BG: u32 = rgb(0x121214);
const TILE: u32 = rgb(0x2A2A30);
const TEXT: u32 = rgb(0xF5F5F7);
const TEXT_DIM: u32 = rgb(0xA8A8B0); // ~7.5:1 sobre o fundo (WCAG AAA)
const WHITE: u32 = rgb(0xFFFFFF);
const ICON_DARK: u32 = rgb(0x202124);
const PANEL_BG: u32 = rgb(0x26262B);

// Tamanhos de texto (px em 720p), antes da escala de fonte do sistema
const ROW_TITLE_SIZE: f32 = 19.0;
const LABEL_SIZE: f32 = 21.0;
const TILE_TEXT_SIZE: f32 = 22.0;
const BAR_LABEL_SIZE: f32 = 18.0;
const CLOCK_SIZE: f32 = 26.0;

#[derive(Clone, Copy)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Ok,
    Back,
    /// Menu ou OK segurado
    Menu,
}

pub enum Action {
    None,
    Redraw,
    Launch,
    Input(usize),
    AppInfo,
    Uninstall,
}

#[derive(Clone, Copy, PartialEq)]
enum PanelKind {
    /// Entradas da TV (se ela não tem painel próprio)
    Inputs,
    App,
}

#[derive(Clone, Copy)]
struct Panel {
    kind: PanelKind,
    sel: usize,
}

#[derive(Default)]
struct Row {
    /// Índices em `State::apps`
    items: Vec<usize>,
    sel: usize,
    /// Primeiro item visível
    scroll: usize,
}

impl Row {
    fn clamp(&mut self) {
        self.sel = self.sel.min(self.items.len().saturating_sub(1));
        if self.sel < self.scroll {
            self.scroll = self.sel;
        } else if self.sel >= self.scroll + VISIBLE {
            self.scroll = self.sel + 1 - VISIBLE;
        }
    }
}

struct BarItem {
    app: App,
    icon: Mask,
}

impl BarItem {
    fn new(actions: &'static [&'static str], icon: Mask) -> BarItem {
        BarItem {
            app: App::shortcut(actions),
            icon,
        }
    }
}

pub struct State {
    pub apps: Vec<App>,
    rows: [Row; 2],
    row: usize,
    /// Item da barra do topo em foco (`None` = foco nas fileiras)
    bar_sel: Option<usize>,
    bar: [BarItem; 4],
    pub inputs: Vec<Input>,
    panel: Option<Panel>,
    text: &'static Text,
    /// Vazio = sem relógio
    pub clock: String,
    font: Option<Font>,
    pub font_scale: f32,
    anim: Anim,
    /// 0 = sem animações
    pub anim_scale: f32,
}

impl State {
    pub fn new(font: Option<Font>) -> State {
        let mut st = State {
            apps: Vec::new(),
            rows: Default::default(),
            row: 0,
            bar_sel: None,
            bar: [
                BarItem::new(
                    &[
                        "android.intent.action.ASSIST",
                        "android.speech.action.WEB_SEARCH",
                    ],
                    icon::mic(BAR_ICON),
                ),
                BarItem::new(
                    &[
                        "android.search.action.GLOBAL_SEARCH",
                        "android.intent.action.WEB_SEARCH",
                    ],
                    icon::keyboard(BAR_ICON),
                ),
                // Painel da TV; se não tiver, `open_input_panel`
                BarItem::new(
                    &["com.android.tv.action.VIEW_INPUTS"],
                    icon::input(BAR_ICON),
                ),
                BarItem::new(&["android.settings.SETTINGS"], icon::settings(BAR_ICON)),
            ],
            inputs: Vec::new(),
            panel: None,
            text: text::for_lang("en"),
            clock: String::new(),
            font,
            font_scale: 1.0,
            anim: Anim::default(),
            anim_scale: 1.0,
        };
        st.set_language("en");
        st
    }

    pub fn set_language(&mut self, lang: &str) {
        let t = text::for_lang(lang);
        self.text = t;
        for (item, label) in self
            .bar
            .iter_mut()
            .zip([t.voice, t.search, t.inputs, t.settings])
        {
            item.app.label = label.to_string();
        }
    }

    pub fn focus_label(&self) -> Option<&str> {
        match self.panel {
            Some(p) => self.panel_items(p.kind).get(p.sel).copied(),
            None => self.target().map(|a| a.label.as_str()),
        }
    }

    pub fn target(&self) -> Option<&App> {
        match self.bar_sel {
            Some(b) => Some(&self.bar[b].app),
            None => self.focused_app().map(|i| &self.apps[i]),
        }
    }

    pub fn focus_key(&self) -> Option<Component> {
        self.target().map(|a| (a.package.clone(), a.class.clone()))
    }

    /// Refaz as fileiras e foca `focused` (pego com `focus_key` antes de trocar `apps`)
    pub fn clamp_to(&mut self, focused: Option<Component>) {
        for (r, row) in self.rows.iter_mut().enumerate() {
            let want_tv = r == 0;
            row.items = (0..self.apps.len())
                .filter(|&i| self.apps[i].tv == want_tv)
                .collect();
            if let Some(c) = &focused
                && let Some(pos) = row.items.iter().position(|&i| self.apps[i].is(c))
            {
                row.sel = pos;
            }
            row.clamp();
        }
        let vis = self.visible_rows();
        if vis.is_empty() {
            self.bar_sel.get_or_insert(BAR_SETTINGS);
        } else if !vis.contains(&self.row) {
            self.row = vis[0];
        }
    }

    /// Mais recentes primeiro (`last[pacote]` em ms); nunca usados no fim
    pub fn sort_recent(&mut self, last: &HashMap<String, i64>) {
        self.apps
            .sort_by_key(|a| std::cmp::Reverse(last.get(&a.package).copied().unwrap_or(0)));
    }

    pub fn panel_open(&self) -> bool {
        self.panel.is_some()
    }

    pub fn open_input_panel(&mut self) -> bool {
        if self.bar_sel != Some(BAR_INPUTS) || self.inputs.is_empty() {
            return false;
        }
        self.open_panel(PanelKind::Inputs);
        true
    }

    pub fn key(&mut self, key: Key) -> Action {
        if let Some(p) = self.panel {
            return self.key_panel(p, key);
        }
        match key {
            Key::Ok => Action::Launch,
            // Na barra não tem opções: segurar OK lá abre o atalho
            Key::Menu if self.bar_sel.is_some() => Action::Launch,
            Key::Menu if self.target().is_some() => {
                self.open_panel(PanelKind::App);
                Action::Redraw
            }
            // Launcher não fecha com o "voltar"
            Key::Menu | Key::Back => Action::None,
            _ => match self.bar_sel {
                Some(b) => self.key_bar(b, key),
                None => self.key_rows(key),
            },
        }
    }

    /// Lista aberta: ↑ ↓ escolhem, OK confirma, Voltar/Menu fecha
    fn key_panel(&mut self, p: Panel, key: Key) -> Action {
        let n = self.panel_items(p.kind).len();
        let sel = match key {
            Key::Up if p.sel > 0 => p.sel - 1,
            Key::Down if p.sel + 1 < n => p.sel + 1,
            Key::Ok => {
                self.panel = None;
                return match (p.kind, p.sel) {
                    (PanelKind::Inputs, i) => Action::Input(i),
                    (PanelKind::App, 0) => Action::Launch,
                    (PanelKind::App, 1) => Action::AppInfo,
                    (PanelKind::App, _) => Action::Uninstall,
                };
            }
            Key::Back | Key::Menu => {
                self.panel = None;
                return Action::Redraw;
            }
            _ => return Action::None,
        };
        self.panel = Some(Panel { sel, ..p });
        Action::Redraw
    }

    /// Foco na barra do topo: ← → andam, ↓ desce pras fileiras
    fn key_bar(&mut self, b: usize, key: Key) -> Action {
        let vis = self.visible_rows();
        match key {
            Key::Left if b > 0 => self.bar_sel = Some(b - 1),
            Key::Right if b + 1 < self.bar.len() => self.bar_sel = Some(b + 1),
            Key::Down if !vis.is_empty() => {
                self.bar_sel = None;
                self.row = vis[0];
            }
            _ => return Action::None,
        }
        Action::Redraw
    }

    /// Foco nas fileiras: ← → andam na fileira, ↑ ↓ trocam de fileira (ou sobem pra barra)
    fn key_rows(&mut self, key: Key) -> Action {
        let vis = self.visible_rows();
        let pos = vis.iter().position(|&r| r == self.row).unwrap_or(0);
        match key {
            Key::Left | Key::Right => {
                let row = &mut self.rows[self.row];
                let before = row.sel;
                if matches!(key, Key::Left) {
                    row.sel = row.sel.saturating_sub(1);
                } else if row.sel + 1 < row.items.len() {
                    row.sel += 1;
                }
                row.clamp();
                if row.sel == before {
                    return Action::None;
                }
            }
            Key::Up if pos == 0 => {
                let row = &self.rows[self.row];
                let x = (LEFT + (row.sel - row.scroll) as f32 * STEP + CARD_W / 2.0) as i32;
                let nearest = (0..BAR_X.len())
                    .min_by_key(|&i| (BAR_X[i] - x).abs())
                    .unwrap_or(0);
                self.bar_sel = Some(nearest);
            }
            Key::Up => self.move_row(vis[pos - 1]),
            Key::Down if pos + 1 < vis.len() => self.move_row(vis[pos + 1]),
            _ => return Action::None,
        }
        Action::Redraw
    }

    fn open_panel(&mut self, kind: PanelKind) {
        self.panel = Some(Panel { kind, sel: 0 });
    }

    fn panel_items(&self, kind: PanelKind) -> Vec<&str> {
        match kind {
            PanelKind::Inputs => self.inputs.iter().map(|i| i.label.as_str()).collect(),
            PanelKind::App => {
                let mut v = vec![self.text.open, self.text.app_info];
                if self.target().is_some_and(|a| !a.system) {
                    v.push(self.text.uninstall);
                }
                v
            }
        }
    }

    fn visible_rows(&self) -> Vec<usize> {
        (0..self.rows.len())
            .filter(|&r| !self.rows[r].items.is_empty())
            .collect()
    }

    fn screen_row(&self, r: usize) -> usize {
        self.visible_rows()
            .iter()
            .position(|&v| v == r)
            .unwrap_or(0)
    }

    fn focused_app(&self) -> Option<usize> {
        if self.bar_sel.is_some() {
            return None;
        }
        let row = &self.rows[self.row];
        row.items.get(row.sel).copied()
    }

    /// Troca de fileira mantendo a coluna na tela, como no Android TV
    fn move_row(&mut self, to: usize) {
        let from = &self.rows[self.row];
        let screen_col = from.sel - from.scroll;
        let dest = &mut self.rows[to];
        dest.sel = (dest.scroll + screen_col).min(dest.items.len().saturating_sub(1));
        dest.clamp();
        self.row = to;
    }
}
