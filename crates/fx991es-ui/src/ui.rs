use eframe::egui;
use fx991es_core::assets::{load_manifest, resolve_data_dir, KeyEntry, Rect, SkinAssets};
use fx991es_core::peripherals::lcd::{decode_vram, LcdFrame, LCD_HEIGHT, LCD_WIDTH};
use fx991es_core::peripherals::{Emulator, HostEvent, KeyEvent, SharedHostState};
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const KEY_FLASH: Duration = Duration::from_millis(120);

pub fn start_key_flash(flashes: &mut HashMap<(u8, u8), Instant>, key: (u8, u8), now: Instant) {
    flashes.insert(key, now + KEY_FLASH);
}

pub fn visible_pressed_keys(
    held: &HashSet<(u8, u8)>,
    flashes: &mut HashMap<(u8, u8), Instant>,
    now: Instant,
) -> (HashSet<(u8, u8)>, Option<Duration>) {
    flashes.retain(|_, until| *until > now);
    let mut down = held.clone();
    down.extend(flashes.keys().copied());
    let next = flashes.values().map(|until| *until - now).min();
    (down, next)
}

pub fn compute_fit_rect(avail: egui::Rect, face_w: f32, face_h: f32) -> egui::Rect {
    let scale = (avail.width() / face_w)
        .min(avail.height() / face_h)
        .max(0.1);
    let w = face_w * scale;
    let h = face_h * scale;
    let x = (avail.left() + (avail.width() - w) * 0.5).round();
    let y = (avail.top() + (avail.height() - h) * 0.5).round();
    egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
}

pub fn scale_rect(base: egui::Rect, scale: f32, r: Rect) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(
            base.left() + (r.x as f32) * scale,
            base.top() + (r.y as f32) * scale,
        ),
        egui::vec2((r.w as f32) * scale, (r.h as f32) * scale),
    )
}

pub fn hit_test_key(keys: &[KeyEntry], local_x: f32, local_y: f32) -> Option<usize> {
    keys.iter().position(|k| {
        let x0 = k.rect.x as f32;
        let y0 = k.rect.y as f32;
        let x1 = x0 + k.rect.w as f32;
        let y1 = y0 + k.rect.h as f32;
        local_x >= x0 && local_x <= x1 && local_y >= y0 && local_y <= y1
    })
}

pub fn pointer_key_events(
    keys: &[KeyEntry],
    fit: egui::Rect,
    scale: f32,
    events: &[egui::Event],
    mut active: Option<usize>,
) -> (Vec<(u8, u8, bool)>, Option<usize>) {
    let mut sent = Vec::new();
    for ev in events {
        if let egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            ..
        } = ev
        {
            if *pressed {
                if active.is_none() {
                    let lx = (pos.x - fit.left()) / scale;
                    let ly = (pos.y - fit.top()) / scale;
                    if let Some(idx) = hit_test_key(keys, lx, ly) {
                        sent.push((keys[idx].ko, keys[idx].ki, true));
                        active = Some(idx);
                    }
                }
            } else if let Some(idx) = active.take() {
                sent.push((keys[idx].ko, keys[idx].ki, false));
            }
        }
    }
    (sent, active)
}

pub fn map_egui_key_to_matrix(key: egui::Key) -> Option<(u8, u8)> {
    match key {
        egui::Key::Num0 => Some((16, 64)),
        egui::Key::Num1 => Some((1, 1)),
        egui::Key::Num2 => Some((1, 2)),
        egui::Key::Num3 => Some((1, 4)),
        egui::Key::Num4 => Some((2, 1)),
        egui::Key::Num5 => Some((2, 2)),
        egui::Key::Num6 => Some((2, 4)),
        egui::Key::Num7 => Some((4, 1)),
        egui::Key::Num8 => Some((4, 2)),
        egui::Key::Num9 => Some((4, 4)),
        egui::Key::Plus => Some((1, 8)),
        egui::Key::Minus => Some((1, 16)),
        egui::Key::Slash => Some((2, 16)),
        egui::Key::Period => Some((8, 64)),
        egui::Key::Enter | egui::Key::Equals => Some((1, 64)),
        egui::Key::Backspace => Some((4, 8)),
        egui::Key::Escape => Some((4, 16)),
        egui::Key::ArrowUp => Some((128, 4)),
        egui::Key::ArrowDown => Some((64, 8)),
        egui::Key::ArrowLeft => Some((64, 4)),
        egui::Key::ArrowRight => Some((128, 8)),
        egui::Key::F1 | egui::Key::Tab => Some((128, 1)),
        egui::Key::F2 => Some((128, 2)),
        egui::Key::F3 => Some((128, 16)),
        egui::Key::F12 => Some((0, 0)),
        _ => None,
    }
}

pub fn map_text_char_to_matrix(ch: char) -> Option<(u8, u8)> {
    match ch {
        '0' => Some((16, 64)),
        '1' => Some((1, 1)),
        '2' => Some((1, 2)),
        '3' => Some((1, 4)),
        '4' => Some((2, 1)),
        '5' => Some((2, 2)),
        '6' => Some((2, 4)),
        '7' => Some((4, 1)),
        '8' => Some((4, 2)),
        '9' => Some((4, 4)),
        '+' => Some((1, 8)),
        '-' => Some((1, 16)),
        '*' => Some((2, 8)),
        '/' => Some((2, 16)),
        '(' => Some((8, 4)),
        ')' => Some((8, 8)),
        '^' => Some((32, 8)),
        '.' => Some((8, 64)),
        '=' => Some((1, 64)),
        's' | 'S' => Some((16, 8)),
        'c' | 'C' => Some((16, 16)),
        't' | 'T' => Some((16, 32)),
        'l' | 'L' => Some((32, 32)),
        'g' | 'G' => Some((32, 16)),
        _ => None,
    }
}

fn load_color_image(path: &Path) -> Result<egui::ColorImage, String> {
    let img = image::open(path)
        .map_err(|e| format!("failed to load image {}: {e}", path.display()))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        img.as_raw(),
    ))
}

fn find_icon_path(data_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        data_dir.join("fx991es.ico"),
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env::var("HOME").unwrap_or_else(|_| ".".to_string()))
                    .join(".local/share")
            })
            .join("icons/fx991es.ico"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

fn load_icon_data(data_dir: &Path) -> Option<egui::IconData> {
    let path = find_icon_path(data_dir)?;
    let img = image::open(path).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

struct KeyTextures {
    normal: egui::TextureHandle,
    pressed: egui::TextureHandle,
}

pub fn compose_indicator_strip(
    off: &egui::ColorImage,
    on: &egui::ColorImage,
    x_ends: &[u32; 18],
    indicators: &[bool; 18],
    powered_off: bool,
) -> egui::ColorImage {
    let mut out = off.clone();
    if powered_off || off.size != on.size {
        return out;
    }
    let [w, h] = out.size;
    let mut x_start = 0usize;
    for (idx, &end_u32) in x_ends.iter().enumerate() {
        let x_end = (end_u32 as usize).min(w);
        if indicators[idx] {
            for y in 0..h {
                let row = y * w;
                for x in x_start..x_end {
                    out.pixels[row + x] = on.pixels[row + x];
                }
            }
        }
        x_start = x_end;
    }
    out
}

pub fn render_lcd_matrix_image(
    frame: &LcdFrame,
    bg: egui::Color32,
    ink: egui::Color32,
) -> egui::ColorImage {
    let mut img = egui::ColorImage::new([LCD_WIDTH, LCD_HEIGHT], bg);
    for y in 0..LCD_HEIGHT {
        let row = y * LCD_WIDTH;
        for x in 0..LCD_WIDTH {
            if frame.pixel(x, y) {
                img.pixels[row + x] = ink;
            }
        }
    }
    img
}

pub struct CalcApp {
    skin: SkinAssets,
    shared: Arc<SharedHostState>,
    face_texture: egui::TextureHandle,
    key_textures: Vec<KeyTextures>,
    symbol_on: egui::ColorImage,
    symbol_off: egui::ColorImage,
    symbol_texture: egui::TextureHandle,
    lcd_texture: egui::TextureHandle,
    lcd_bg: egui::Color32,
    last_lcd: Option<([u8; 512], bool)>,
    active_pointer_key: Option<usize>,
    pressed_keys: HashSet<(u8, u8)>,
    key_flashes: HashMap<(u8, u8), Instant>,
    prev_left_ctrl: bool,
    cpu_thread: Option<JoinHandle<()>>,
}

impl CalcApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        data_dir: &Path,
        skin: SkinAssets,
        shared: Arc<SharedHostState>,
        cpu_thread: JoinHandle<()>,
    ) -> Result<Self, String> {
        let egui_ctx = cc.egui_ctx.clone();
        shared.set_repaint_callback(Arc::new(move || {
            egui_ctx.request_repaint();
        }));

        let face_img = load_color_image(&data_dir.join(&skin.face_bmp))?;
        let face_texture =
            cc.egui_ctx
                .load_texture("face", face_img, egui::TextureOptions::NEAREST);

        let symbol_on = load_color_image(&data_dir.join(&skin.symbol_on_bmp))?;
        let symbol_off = load_color_image(&data_dir.join(&skin.symbol_off_bmp))?;
        let lcd_bg = symbol_off
            .pixels
            .first()
            .copied()
            .unwrap_or(egui::Color32::from_rgb(214, 227, 214));
        let symbol_texture =
            cc.egui_ctx
                .load_texture("symbols", symbol_off.clone(), egui::TextureOptions::NEAREST);
        let lcd_texture = cc.egui_ctx.load_texture(
            "lcd",
            egui::ColorImage::new([LCD_WIDTH, LCD_HEIGHT], lcd_bg),
            egui::TextureOptions::NEAREST,
        );

        let mut key_textures = Vec::with_capacity(skin.keys.len());
        for (idx, key) in skin.keys.iter().enumerate() {
            let normal_img = load_color_image(&data_dir.join(&key.normal_bmp))?;
            let pressed_img = load_color_image(&data_dir.join(&key.pressed_bmp))?;
            let normal = cc.egui_ctx.load_texture(
                format!("key_{idx}_n"),
                normal_img,
                egui::TextureOptions::NEAREST,
            );
            let pressed = cc.egui_ctx.load_texture(
                format!("key_{idx}_p"),
                pressed_img,
                egui::TextureOptions::NEAREST,
            );
            key_textures.push(KeyTextures { normal, pressed });
        }

        Ok(Self {
            skin,
            shared,
            face_texture,
            key_textures,
            symbol_on,
            symbol_off,
            symbol_texture,
            lcd_texture,
            lcd_bg,
            last_lcd: None,
            active_pointer_key: None,
            pressed_keys: HashSet::new(),
            key_flashes: HashMap::new(),
            prev_left_ctrl: false,
            cpu_thread: Some(cpu_thread),
        })
    }

    fn send_key(&mut self, ko: u8, ki: u8, pressed: bool) {
        if pressed {
            self.pressed_keys.insert((ko, ki));
        } else {
            self.pressed_keys.remove(&(ko, ki));
        }
        self.shared
            .push(HostEvent::Key(KeyEvent { ko, ki, pressed }));
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        let mut to_send: Vec<(u8, u8, bool)> = Vec::new();
        ctx.input(|input| {
            let left_ctrl = input.modifiers.ctrl && !input.modifiers.command;
            if left_ctrl != self.prev_left_ctrl {
                to_send.push((128, 2, left_ctrl));
                self.prev_left_ctrl = left_ctrl;
            }
            for ev in &input.events {
                match ev {
                    egui::Event::Text(txt) => {
                        for ch in txt.chars() {
                            if let Some((ko, ki)) = map_text_char_to_matrix(ch) {
                                start_key_flash(&mut self.key_flashes, (ko, ki), Instant::now());
                                to_send.push((ko, ki, true));
                                to_send.push((ko, ki, false));
                            }
                        }
                    }
                    egui::Event::Key {
                        key,
                        pressed,
                        repeat,
                        ..
                    } if !*repeat => {
                        let is_char_backed = matches!(
                            key,
                            egui::Key::Num0
                                | egui::Key::Num1
                                | egui::Key::Num2
                                | egui::Key::Num3
                                | egui::Key::Num4
                                | egui::Key::Num5
                                | egui::Key::Num6
                                | egui::Key::Num7
                                | egui::Key::Num8
                                | egui::Key::Num9
                                | egui::Key::Plus
                                | egui::Key::Minus
                                | egui::Key::Slash
                                | egui::Key::Period
                                | egui::Key::Equals
                        );
                        if !is_char_backed {
                            if let Some((ko, ki)) = map_egui_key_to_matrix(*key) {
                                to_send.push((ko, ki, *pressed));
                            }
                        }
                    }
                    _ => {}
                }
            }
        });
        for (ko, ki, pressed) in to_send {
            self.send_key(ko, ki, pressed);
        }
    }

    fn paint_lcd(&mut self, painter: &egui::Painter, fit: egui::Rect, scale: f32) {
        let vram = *self.shared.vram.lock().unwrap();
        let powered_off = *self.shared.powered_off.lock().unwrap();

        if self.last_lcd != Some((vram, powered_off)) {
            let frame = decode_vram(&vram, powered_off);
            let sym_img = compose_indicator_strip(
                &self.symbol_off,
                &self.symbol_on,
                &self.skin.symbol_x_ends,
                &frame.indicators,
                powered_off,
            );
            self.symbol_texture
                .set(sym_img, egui::TextureOptions::NEAREST);

            let ink = egui::Color32::from_rgb(49, 49, 49);
            let lcd_img = render_lcd_matrix_image(&frame, self.lcd_bg, ink);
            self.lcd_texture.set(lcd_img, egui::TextureOptions::NEAREST);
            self.last_lcd = Some((vram, powered_off));
        }

        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        let sym_rect = scale_rect(fit, scale, self.skin.symbol_pos);
        let disp_rect = scale_rect(fit, scale, self.skin.display_pos);
        painter.image(self.symbol_texture.id(), sym_rect, uv, egui::Color32::WHITE);
        painter.image(self.lcd_texture.id(), disp_rect, uv, egui::Color32::WHITE);
    }
}

impl eframe::App for CalcApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_keyboard(ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(26, 28, 30)))
            .show(ctx, |ui| {
                let avail = ui.available_rect_before_wrap();
                let face_w = self.skin.face_width as f32;
                let face_h = self.skin.face_height as f32;
                let fit = compute_fit_rect(avail, face_w, face_h);
                let scale = fit.width() / face_w;

                ui.allocate_rect(fit, egui::Sense::click_and_drag());
                let events = ctx.input(|i| i.events.clone());
                let (sent, active) = pointer_key_events(
                    &self.skin.keys,
                    fit,
                    scale,
                    &events,
                    self.active_pointer_key,
                );
                self.active_pointer_key = active;
                for (ko, ki, pressed) in sent {
                    self.send_key(ko, ki, pressed);
                }

                let painter = ui.painter();
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(self.face_texture.id(), fit, uv, egui::Color32::WHITE);

                let (down, next_flash_end) =
                    visible_pressed_keys(&self.pressed_keys, &mut self.key_flashes, Instant::now());
                if let Some(wait) = next_flash_end {
                    ctx.request_repaint_after(wait);
                }
                for (idx, key) in self.skin.keys.iter().enumerate() {
                    let rect = scale_rect(fit, scale, key.rect);
                    let is_down =
                        self.active_pointer_key == Some(idx) || down.contains(&(key.ko, key.ki));
                    let tex = if is_down {
                        &self.key_textures[idx].pressed
                    } else {
                        &self.key_textures[idx].normal
                    };
                    painter.image(tex.id(), rect, uv, egui::Color32::WHITE);
                }

                self.paint_lcd(painter, fit, scale);
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shared.push(HostEvent::Shutdown);
        if let Some(handle) = self.cpu_thread.take() {
            let _ = handle.join();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliAction {
    Run { large: bool },
    Help,
}

pub fn parse_cli_args<'a>(args: impl IntoIterator<Item = &'a str>) -> Result<CliAction, String> {
    let mut large = false;
    for arg in args {
        match arg {
            "--help" | "-h" => return Ok(CliAction::Help),
            "--large" => large = true,
            "--small" => large = false,
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(CliAction::Run { large })
}

pub fn fixed_window_size(skin: &SkinAssets) -> [f32; 2] {
    [skin.face_width as f32, skin.face_height as f32]
}

pub fn build_viewport(skin: &SkinAssets, icon: Option<egui::IconData>) -> egui::ViewportBuilder {
    let size = fixed_window_size(skin);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("fx-991ES PLUS C Emulator")
        .with_app_id("fx991es")
        .with_resizable(false)
        .with_maximize_button(false)
        .with_inner_size(size)
        .with_min_inner_size(size)
        .with_max_inner_size(size);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    viewport
}

pub fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let large = match parse_cli_args(args.iter().map(String::as_str))? {
        CliAction::Help => {
            println!("Usage: fx991es [--large]");
            println!("Runs the native fx-991ES PLUS C emulator using FX991_DATA_DIR assets.");
            return Ok(());
        }
        CliAction::Run { large } => large,
    };

    let data_dir = resolve_data_dir();
    let manifest = load_manifest(&data_dir)?;
    let skin = manifest.skin(large).clone();
    let rom_path = data_dir.join("rom.bin");
    let rom =
        fs::read(&rom_path).map_err(|e| format!("failed to read {}: {e}", rom_path.display()))?;

    let mut emu = Emulator::new(rom);
    let shared = Arc::clone(&emu.shared);
    let cpu_thread = thread::Builder::new()
        .name("fx991es-cpu".to_string())
        .spawn(move || loop {
            if let Err(e) = emu.run_until_stop_callback() {
                if e != "shutdown requested" {
                    eprintln!("fx991es: CPU stopped: {e}");
                }
                break;
            }
        })
        .map_err(|e| format!("failed to spawn CPU thread: {e}"))?;

    let viewport = build_viewport(&skin, load_icon_data(&data_dir));

    let options = eframe::NativeOptions {
        viewport,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "fx991es",
        options,
        Box::new(move |cc| {
            let app = CalcApp::new(cc, &data_dir, skin, shared, cpu_thread)
                .map_err(Box::<dyn std::error::Error + Send + Sync>::from)?;
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| format!("failed to launch GUI: {e}"))
}
