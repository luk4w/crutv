//! Laço de eventos. Desenha somente quando chega evento: parado, 0% de CPU

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use android_activity::input::{InputEvent, KeyAction, Keycode};
use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent};
use jni::JNIEnv;
use jni::objects::JObject;
use ndk::hardware_buffer_format::HardwareBufferFormat;
use ndk::native_window::NativeWindow;

use crate::draw::Surface;
use crate::font::Font;
use crate::model::Kind;
use crate::ui::{Action, H, Key, State, W};
use crate::{android, history};

/// Na animação, redesenha somente a faixa que mexeu. `false` = tela inteira sempre
const PARTIAL_REDRAW: bool = true;

const FRAME: Duration = Duration::from_millis(16);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// `None` = tecla que não é nossa (volume, mute...)
fn map_key(code: Keycode) -> Option<Key> {
    Some(match code {
        Keycode::DpadLeft => Key::Left,
        Keycode::DpadRight => Key::Right,
        Keycode::DpadUp => Key::Up,
        Keycode::DpadDown => Key::Down,
        Keycode::DpadCenter | Keycode::Enter | Keycode::NumpadEnter | Keycode::ButtonA => Key::Ok,
        Keycode::Back => Key::Back,
        Keycode::Menu => Key::Menu,
        _ => return None,
    })
}

#[derive(Default)]
struct Pending {
    reload: bool,
    redraw: bool,
    /// Foco andou: anima somente a faixa que mexeu
    animate: bool,
    announce: bool,
}

#[derive(Default)]
struct FrameStats {
    frames: u32,
    render_ms: f32,
    copy_ms: f32,
}

impl FrameStats {
    fn add(&mut self, (render_ms, copy_ms): (f32, f32)) {
        self.frames += 1;
        self.render_ms += render_ms;
        self.copy_ms += copy_ms;
    }

    fn finish(&mut self) {
        if self.frames > 1 {
            let n = self.frames as f32;
            log::info!(
                "animação: {} quadros, desenho {:.1} ms + cópia {:.1} ms",
                self.frames,
                self.render_ms / n,
                self.copy_ms / n
            );
        }
        *self = FrameStats::default();
    }
}

pub struct Launcher<'a> {
    app: AndroidApp,
    env: JNIEnv<'a>,
    activity: JObject<'a>,
    st: State,
    back: Vec<u32>,
    history_path: Option<PathBuf>,
    pending: Pending,
    visible: bool,
    quit: bool,
    minute: u64,
    anim_last: Option<Instant>,
    stats: FrameStats,
    ok_held: bool,
}

impl<'a> Launcher<'a> {
    pub fn new(app: AndroidApp, mut env: JNIEnv<'a>, activity: JObject<'a>) -> Self {
        android::start_keep_alive(&mut env, &activity);
        let history_path = app.internal_data_path().map(|p| p.join("recentes.txt"));
        Launcher {
            app,
            env,
            activity,
            st: State::new(Font::load_system()),
            back: vec![0; (W * H) as usize],
            history_path,
            pending: Pending {
                reload: true,
                ..Default::default()
            },
            visible: false,
            quit: false,
            minute: 0,
            anim_last: None,
            stats: FrameStats::default(),
            ok_held: false,
        }
    }

    pub fn run(mut self) {
        while !self.quit {
            let app = self.app.clone();
            app.poll_events(self.poll_timeout(), |event| {
                if let PollEvent::Main(main) = event {
                    self.on_main_event(main);
                }
            });
            if self.pending.reload {
                self.reload();
            }
            self.update_clock();
            if let Ok(mut iter) = app.input_events_iter() {
                while iter.next(|event| self.on_input(event)) {}
            }
            self.draw();
            if std::mem::take(&mut self.pending.announce)
                && let Some(label) = self.st.focus_label()
            {
                android::announce(&mut self.env, &self.activity, label);
            }
        }
    }

    /// Animando: até o próximo quadro. Na tela: até virar o minuto. Fora dela: sem limite
    fn poll_timeout(&self) -> Option<Duration> {
        match self.anim_last {
            Some(t) => Some(FRAME.saturating_sub(t.elapsed())),
            None => self
                .visible
                .then(|| Duration::from_millis(60_000 - now_ms() % 60_000 + 20)),
        }
    }

    fn on_main_event(&mut self, event: MainEvent) {
        match event {
            MainEvent::InitWindow { .. } => {
                if let Some(w) = self.app.native_window()
                    && let Err(e) =
                        w.set_buffers_geometry(W, H, Some(HardwareBufferFormat::R8G8B8A8_UNORM))
                {
                    log::warn!("set_buffers_geometry: {e}");
                }
                self.pending.redraw = true;
            }
            MainEvent::Resume { .. } => {
                self.pending.reload = true; // pode ter instalado/removido app
                self.pending.redraw = true;
                self.visible = true;
            }
            MainEvent::Pause => self.visible = false,
            MainEvent::RedrawNeeded { .. }
            | MainEvent::WindowResized { .. }
            | MainEvent::ContentRectChanged { .. }
            | MainEvent::GainedFocus => self.pending.redraw = true,
            MainEvent::ConfigChanged { .. } => {
                self.pending.reload = true;
                self.pending.redraw = true;
            }
            MainEvent::Destroy => self.quit = true,
            _ => {}
        }
    }

    fn reload(&mut self) {
        let (env, act) = (&mut self.env, &self.activity);
        let st = &mut self.st;
        let focus = st.focus_key();
        let old = std::mem::take(&mut st.apps);
        st.apps = android::load(env, act, old);
        st.font_scale = android::font_scale(env, act);
        st.set_language(&android::language(env));
        st.inputs = android::inputs(env, act);
        st.anim_scale = android::animation_scale(env, act);

        // Recentes: o que o launcher abriu + o que o Android registrou
        let mut last = self
            .history_path
            .as_deref()
            .map(history::load)
            .unwrap_or_default();
        for (pkg, t) in android::usage(env, act) {
            let e = last.entry(pkg).or_insert(0);
            *e = (*e).max(t);
        }
        st.sort_recent(&last);
        st.clamp_to(focus);
        st.snap();
        log::info!(
            "{} apps, {} entradas, fonte {:.2}x",
            st.apps.len(),
            st.inputs.len(),
            st.font_scale
        );
        self.pending.reload = false;
        self.pending.announce = true;
    }

    fn update_clock(&mut self) {
        let m = now_ms() / 60_000;
        if !self.visible || (m == self.minute && !self.pending.redraw) {
            return;
        }
        self.minute = m;
        let c = android::clock(&mut self.env, &self.activity);
        if c != self.st.clock {
            self.st.clock = c;
            self.pending.redraw = true;
        }
    }

    fn on_input(&mut self, event: &InputEvent) -> InputStatus {
        let InputEvent::KeyEvent(key) = event else {
            return InputStatus::Unhandled;
        };
        let Some(k) = map_key(key.key_code()) else {
            return InputStatus::Unhandled;
        };
        if let Some(k) = self.press(k, key.action(), key.repeat_count() == 0) {
            self.on_key(k);
        }
        InputStatus::Handled
    }

    /// OK: toque curto abre ao soltar; segurado vira Menu. As outras agem ao apertar
    fn press(&mut self, k: Key, action: KeyAction, first: bool) -> Option<Key> {
        match (k, action) {
            (Key::Ok, KeyAction::Down) if first => {
                self.ok_held = true;
                None
            }
            (Key::Ok, KeyAction::Down) if self.ok_held => {
                self.ok_held = false;
                Some(Key::Menu)
            }
            (Key::Ok, KeyAction::Up) if self.ok_held => {
                self.ok_held = false;
                Some(Key::Ok)
            }
            (Key::Ok, _) => None,
            (_, KeyAction::Down) => Some(k),
            _ => None,
        }
    }

    fn on_key(&mut self, k: Key) {
        let had_panel = self.st.panel_open();
        let (env, act) = (&mut self.env, &self.activity);
        match self.st.key(k) {
            Action::None => {}
            Action::Redraw => {
                self.pending.announce = true;
                if had_panel || self.st.panel_open() {
                    self.pending.redraw = true;
                } else {
                    self.pending.animate = true;
                }
            }
            Action::Launch => self.launch_target(),
            Action::Input(i) => {
                self.pending.redraw = true;
                if let Some(input) = self.st.inputs.get(i) {
                    android::open_input(env, act, input);
                }
            }
            Action::AppInfo => {
                self.pending.redraw = true;
                if let Some(app) = self.st.target() {
                    android::open_app_info(env, act, &app.package);
                }
            }
            Action::Uninstall => {
                self.pending.redraw = true;
                if let Some(app) = self.st.target() {
                    android::uninstall(env, act, &app.package);
                }
            }
        }
    }

    fn launch_target(&mut self) {
        let Some(target) = self.st.target() else {
            return;
        };
        let opened = android::launch(&mut self.env, &self.activity, target);
        if opened
            && matches!(target.kind, Kind::Activity)
            && let Some(path) = &self.history_path
        {
            history::record(path, &target.package, now_ms() as i64);
        }
        // Entradas sem painel próprio na TV: mostra a lista do launcher
        if !opened && self.st.open_input_panel() {
            self.pending.redraw = true;
            self.pending.announce = true;
        }
    }

    fn draw(&mut self) {
        let full = std::mem::take(&mut self.pending.redraw);
        let animate = std::mem::take(&mut self.pending.animate);
        if !full && !animate && self.anim_last.is_none() {
            return;
        }
        let now = Instant::now();
        let dt = self
            .anim_last
            .map_or(16.0, |t| (now - t).as_secs_f32() * 1000.0)
            .min(50.0);
        let moving = self.st.tick(dt);
        let band = if full || !PARTIAL_REDRAW {
            (0, H)
        } else {
            self.st.anim_band()
        };
        if let Some(w) = self.app.native_window()
            && band.0 < band.1
        {
            self.stats
                .add(present(&w, &mut self.st, &mut self.back, band));
        }
        if !moving {
            self.stats.finish();
        }
        self.anim_last = moving.then_some(now);
    }
}

/// Desenha em `back` e copia somente `band` pra janela: o buffer da janela costuma ser
/// memória sem cache, onde ler de volta (misturar cor) é muito lento
/// Retorna (ms desenhando, ms copiando)
fn present(
    window: &NativeWindow,
    st: &mut State,
    back: &mut [u32],
    band: (i32, i32),
) -> (f32, f32) {
    let t0 = Instant::now();
    let mut surface = Surface::new(back, W, H, W);
    surface.clip_rows(band.0, band.1);
    st.render(&mut surface);
    let t1 = Instant::now();

    let mut dirty = ndk::native_window::Rect {
        left: 0,
        top: band.0,
        right: W,
        bottom: band.1,
    };
    let mut guard = match window.lock(Some(&mut dirty)) {
        Ok(g) => g,
        Err(e) => {
            log::warn!("lock da janela falhou: {e}");
            return (0.0, 0.0);
        }
    };
    let (w, h, stride) = (
        guard.width() as usize,
        guard.height() as usize,
        guard.stride() as usize,
    );
    let ptr = guard.bits() as *mut u32;
    // SAFETY: o buffer travado tem stride * height pixels de 4 bytes (formato RGBA_8888
    // pedido em set_buffers_geometry) e fica válido enquanto `guard` existir
    let px = unsafe { std::slice::from_raw_parts_mut(ptr, stride * h) };
    let (cw, ch) = (w.min(W as usize), h.min(H as usize));
    let top = (dirty.top.max(0) as usize).min(ch);
    let bottom = (dirty.bottom.max(0) as usize).min(ch);
    let bw = W as usize;
    for y in top..bottom {
        px[y * stride..y * stride + cw].copy_from_slice(&back[y * bw..y * bw + cw]);
    }
    drop(guard); // unlockAndPost
    let ms = |a: Instant, b: Instant| (b - a).as_secs_f32() * 1000.0;
    (ms(t0, t1), ms(t1, Instant::now()))
}
