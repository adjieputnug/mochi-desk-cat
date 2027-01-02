//! Mochi Desk Cat (Rust)
//! Ultra-lightweight smooth chubby doodle Desktop Pet & Keyboard Cat using x11rb + ksni.

mod input_evdev;
mod media_watcher;
mod mochi_render;
mod pixel_font;
mod png_icon;
mod window_tracker;

use std::collections::HashSet;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ksni::blocking::TrayMethods;
use ksni::{Icon, MenuItem, ToolTip};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use x11rb::connection::Connection;
use x11rb::protocol::shape::{self, ConnectionExt as ShapeExt};
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;

use input_evdev::{start_evdev_listener, InputKind};
use media_watcher::{MediaActivity, MediaState};
use pixel_font::{
    badge_width, draw_badge, draw_wrapped_badge, wrap_text_for_width, wrapped_badge_height,
    wrapped_badge_width,
};
use png_icon::write_rgba_png;
use mochi_render::*;
use window_tracker::{Ledge, WindowTracker};

const OVERLAY_RESERVE_PX: usize = 54;
const MAX_CATS: usize = 20;
const IDLE_ROAM_TIMEOUT_SEC: u64 = 30;
const IDLE_SLEEP_TIMEOUT_SEC: u64 = 600;
const TAP_RESET_MS: u64 = 140;
const HAPPY_DURATION_MS: u64 = 900;

struct Rng(u64);

impl Rng {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self(nanos ^ 0xA076_1D64_78BD_642F)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) / ((1u64 << 53) as f64)
    }

    fn range_i32(&mut self, lo: i32, hi_inclusive: i32) -> i32 {
        if hi_inclusive <= lo {
            return lo;
        }
        let span = (hi_inclusive - lo + 1) as u64;
        lo + (self.next_u64() % span) as i32
    }

    fn range_f64(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f64()
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct CatConfig {
    #[serde(default = "default_cat")]
    cat_id: String,
    #[serde(default = "default_scale")]
    scale: u16,
    #[serde(default = "default_true")]
    show_counter: bool,
    #[serde(default = "default_true")]
    always_on_top: bool,
    #[serde(default = "default_true")]
    jump_on_windows: bool,
    #[serde(default = "default_true")]
    click_through: bool,
    #[serde(default)]
    cursor_play: bool,
    #[serde(default)]
    always_roam: bool,
    #[serde(default = "default_true")]
    watch_video: bool,
    #[serde(default = "default_true")]
    listen_music: bool,
}

fn default_cat() -> String {
    DEFAULT_CAT_ID.into()
}
fn default_scale() -> u16 {
    4
}
fn default_true() -> bool {
    true
}

impl Default for CatConfig {
    fn default() -> Self {
        Self {
            cat_id: default_cat(),
            scale: default_scale(),
            show_counter: true,
            always_on_top: true,
            jump_on_windows: true,
            click_through: true,
            cursor_play: false,
            always_roam: false,
            watch_video: true,
            listen_music: true,
        }
    }
}

fn xdg_config_home() -> PathBuf {
    if let Ok(v) = env::var("XDG_CONFIG_HOME") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    let home = env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config")
}

fn xdg_data_home() -> PathBuf {
    if let Ok(v) = env::var("XDG_DATA_HOME") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    let home = env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share")
}

fn config_path() -> PathBuf {
    xdg_config_home().join("mochi-desk-cat/config.json")
}

fn autostart_path() -> PathBuf {
    xdg_config_home().join("autostart/mochi-desk-cat.desktop")
}

fn is_autostart_enabled() -> bool {
    autostart_path().is_file()
}

fn set_autostart_enabled(enabled: bool) {
    let path = autostart_path();
    if enabled {
        let exe_dir = env::current_exe()
            .ok()
            .and_then(|p| {
                p.parent()
                    .and_then(|t| t.parent())
                    .and_then(|r| r.parent())
                    .map(|p| p.to_path_buf())
            })
            .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let run_sh = exe_dir.join("run.sh");
        let exec_target = if run_sh.is_file() {
            run_sh
        } else {
            env::current_exe().unwrap_or(run_sh)
        };
        let icon_file = xdg_data_home().join("icons/hicolor/64x64/apps/mochi-desk-cat.png");
        let entry = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Mochi Desk Cat\n\
             Comment=Lightweight chubby doodle Desktop Pet and Keyboard Cat\n\
             Exec=\"{}\"\n\
             Icon={}\n\
             Terminal=false\n\
             Categories=Utility;Amusement;\n\
             StartupNotify=false\n\
             X-GNOME-Autostart-enabled=true\n",
            exec_target.display(),
            icon_file.display()
        );
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, entry);
    } else if path.exists() {
        let _ = fs::remove_file(path);
    }
}

fn acquire_single_instance_lock() -> Option<File> {
    let runtime_dir = env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let lock_path = PathBuf::from(runtime_dir).join("mochi-desk-cat.lock");
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path)
        .ok()?;
    if file.try_lock().is_err() {
        return None;
    }
    Some(file)
}

fn load_config_raw() -> (CatConfig, Vec<String>, Map<String, Value>) {
    let Ok(txt) = fs::read_to_string(config_path()) else {
        return (CatConfig::default(), Vec::new(), Map::new());
    };
    let raw_map: Map<String, Value> = serde_json::from_str(&txt).unwrap_or_default();
    let mut cfg: CatConfig = serde_json::from_str(&txt).unwrap_or_default();
    if !CAT_MODELS.iter().any(|(id, _)| *id == cfg.cat_id) {
        cfg.cat_id = DEFAULT_CAT_ID.into();
    }
    cfg.scale = cfg.scale.clamp(2, 5);

    let mut cfg_cats = Vec::new();
    if let Some(Value::Array(arr)) = raw_map.get("cats") {
        for item in arr {
            if let Some(s) = item.as_str() {
                if CAT_MODELS.iter().any(|(id, _)| *id == s) {
                    cfg_cats.push(s.to_string());
                }
            }
        }
    }
    (cfg, cfg_cats, raw_map)
}

fn save_config(cfg: &CatConfig) {
    let path = config_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut map = fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Map<String, Value>>(&t).ok())
        .unwrap_or_default();

    map.remove("mode");
    map.insert("cat_id".into(), Value::String(cfg.cat_id.clone()));
    map.insert("scale".into(), Value::Number(cfg.scale.into()));
    map.insert("show_counter".into(), Value::Bool(cfg.show_counter));
    map.insert("always_on_top".into(), Value::Bool(cfg.always_on_top));
    map.insert("jump_on_windows".into(), Value::Bool(cfg.jump_on_windows));
    map.insert("watch_video".into(), Value::Bool(cfg.watch_video));
    map.insert("listen_music".into(), Value::Bool(cfg.listen_music));
    map.insert("click_through".into(), Value::Bool(cfg.click_through));
    map.insert("cursor_play".into(), Value::Bool(cfg.cursor_play));
    map.insert("always_roam".into(), Value::Bool(cfg.always_roam));

    if let Ok(json) = serde_json::to_string_pretty(&map) {
        let _ = fs::write(path, json + "\n");
    }
}

/// Draw a comic impact word badge floating above sparring cats.
fn draw_fight_badge(buf: &mut [u8], bw: usize, bh: usize, tick: u64, word: &str) {
    let cx = (bw as i32) / 2;
    let wobble = if tick % 4 < 2 { 1 } else { -1 };
    let tw = badge_width(word, 1);
    let bx = (cx - tw / 2 + wobble).clamp(2, (bw as i32 - tw - 2).max(2));
    let by = (OVERLAY_RESERVE_PX as i32 - 20).max(4);
    draw_badge(
        buf,
        bw,
        bh,
        bx,
        by,
        word,
        (210, 46, 46, 245),
        (255, 214, 70, 255),
        (255, 252, 240),
        1,
    );
}

fn render_tray_icon(cat_id: &str) -> Icon {
    Icon {
        width: 64,
        height: 64,
        data: render_mochi_tray_argb(cat_id),
    }
}

fn export_icon_png(path: &Path, cat_id: &str) -> std::io::Result<()> {
    let rgba = render_mochi_icon_rgba(cat_id);
    write_rgba_png(path, 64, 64, &rgba)
}

enum TrayCmd {
    PetAll,
    SetCat(String),
    AddCat(Option<String>),
    RemoveLastCat,
    SetScale(u16),
    ToggleAlwaysRoam(bool),
    ToggleCursorPlay(bool),
    ToggleClickThrough(bool),
    ToggleCounter(bool),
    ResetCounter,
    ToggleAlwaysOnTop(bool),
    ToggleJumpOnWindows(bool),
    ToggleWatchVideo(bool),
    ToggleListenMusic(bool),
    QuitAll,
}

struct CatTray {
    cfg: CatConfig,
    cat_count: usize,
    tx: Sender<TrayCmd>,
    icon: Icon,
    autostart: bool,
    lockscreen: LockscreenConfig,
}

impl ksni::Tray for CatTray {
    fn id(&self) -> String {
        "mochi-desk-cat".into()
    }
    fn title(&self) -> String {
        "Mochi Desk Cat".into()
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![self.icon.clone()]
    }
    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "Mochi Desk Cat".into(),
            description: format!(
                "Cats: {} | Model: {} | Scale: {}x",
                self.cat_count, self.cfg.cat_id, self.cfg.scale
            ),
            ..Default::default()
        }
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        use ksni::menu::*;

        let cat_items: Vec<MenuItem<Self>> = CAT_MODELS
            .iter()
            .map(|&(cid, label)| {
                let cid_owned = cid.to_string();
                let checked = self.cfg.cat_id == cid;
                CheckmarkItem {
                    label: label.into(),
                    checked,
                    activate: Box::new(move |this: &mut Self, _| {
                        this.cfg.cat_id = cid_owned.clone();
                        this.icon = render_tray_icon(&this.cfg.cat_id);
                        let _ = this.tx.send(TrayCmd::SetCat(cid_owned.clone()));
                    }),
                    ..Default::default()
                }
                .into()
            })
            .collect();

        let mut add_items: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: "Random Cat".into(),
                activate: Box::new(|this: &mut Self, _| {
                    this.cat_count = (this.cat_count + 1).min(MAX_CATS);
                    let _ = this.tx.send(TrayCmd::AddCat(None));
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
        ];
        for &(cid, label) in CAT_MODELS {
            let cid_owned = cid.to_string();
            add_items.push(
                StandardItem {
                    label: label.into(),
                    activate: Box::new(move |this: &mut Self, _| {
                        this.cat_count = (this.cat_count + 1).min(MAX_CATS);
                        let _ = this.tx.send(TrayCmd::AddCat(Some(cid_owned.clone())));
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }

        let scale_items: Vec<MenuItem<Self>> = [2u16, 3, 4, 5]
            .into_iter()
            .map(|s| {
                CheckmarkItem {
                    label: format!("{s}x"),
                    checked: self.cfg.scale == s,
                    activate: Box::new(move |this: &mut Self, _| {
                        this.cfg.scale = s;
                        let _ = this.tx.send(TrayCmd::SetScale(s));
                    }),
                    ..Default::default()
                }
                .into()
            })
            .collect();

        let mut items: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: "Pet All Cats".into(),
                activate: Box::new(|this: &mut Self, _| {
                    let _ = this.tx.send(TrayCmd::PetAll);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            Submenu {
                label: "Cat Model".into(),
                submenu: cat_items,
                ..Default::default()
            }
            .into(),
            Submenu {
                label: "Add Cat".into(),
                submenu: add_items,
                ..Default::default()
            }
            .into(),
        ];

        if self.cat_count > 1 {
            items.push(
                StandardItem {
                    label: "Remove Last Cat".into(),
                    activate: Box::new(|this: &mut Self, _| {
                        if this.cat_count > 1 {
                            this.cat_count -= 1;
                            let _ = this.tx.send(TrayCmd::RemoveLastCat);
                        }
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }

        items.extend([
            Submenu {
                label: "Scale".into(),
                submenu: scale_items,
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Always Free Roam".into(),
                checked: self.cfg.always_roam,
                activate: Box::new(|this: &mut Self, _| {
                    this.cfg.always_roam = !this.cfg.always_roam;
                    let _ = this.tx.send(TrayCmd::ToggleAlwaysRoam(this.cfg.always_roam));
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Cursor Play".into(),
                checked: self.cfg.cursor_play,
                activate: Box::new(|this: &mut Self, _| {
                    this.cfg.cursor_play = !this.cfg.cursor_play;
                    let _ = this.tx.send(TrayCmd::ToggleCursorPlay(this.cfg.cursor_play));
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Click-Through (Pass Clicks)".into(),
                checked: self.cfg.click_through,
                activate: Box::new(|this: &mut Self, _| {
                    this.cfg.click_through = !this.cfg.click_through;
                    let _ = this
                        .tx
                        .send(TrayCmd::ToggleClickThrough(this.cfg.click_through));
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Jump on Windows".into(),
                checked: self.cfg.jump_on_windows,
                activate: Box::new(|this: &mut Self, _| {
                    this.cfg.jump_on_windows = !this.cfg.jump_on_windows;
                    let _ = this
                        .tx
                        .send(TrayCmd::ToggleJumpOnWindows(this.cfg.jump_on_windows));
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Watch Video Mode".into(),
                checked: self.cfg.watch_video,
                activate: Box::new(|this: &mut Self, _| {
                    this.cfg.watch_video = !this.cfg.watch_video;
                    let _ = this.tx.send(TrayCmd::ToggleWatchVideo(this.cfg.watch_video));
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Listen Music Mode".into(),
                checked: self.cfg.listen_music,
                activate: Box::new(|this: &mut Self, _| {
                    this.cfg.listen_music = !this.cfg.listen_music;
                    let _ = this.tx.send(TrayCmd::ToggleListenMusic(this.cfg.listen_music));
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Show Tap Counter".into(),
                checked: self.cfg.show_counter,
                activate: Box::new(|this: &mut Self, _| {
                    this.cfg.show_counter = !this.cfg.show_counter;
                    let _ = this.tx.send(TrayCmd::ToggleCounter(this.cfg.show_counter));
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Reset Tap Counter".into(),
                activate: Box::new(|this: &mut Self, _| {
                    let _ = this.tx.send(TrayCmd::ResetCounter);
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Always on Top".into(),
                checked: self.cfg.always_on_top,
                activate: Box::new(|this: &mut Self, _| {
                    this.cfg.always_on_top = !this.cfg.always_on_top;
                    let _ = this.tx.send(TrayCmd::ToggleAlwaysOnTop(this.cfg.always_on_top));
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Run on Startup".into(),
                checked: self.autostart,
                activate: Box::new(|this: &mut Self, _| {
                    this.autostart = !this.autostart;
                    set_autostart_enabled(this.autostart);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            Submenu {
                label: "Lockscreen".into(),
                icon_name: "system-lock-screen".into(),
                submenu: {
                    let count_items: Vec<MenuItem<Self>> = (1usize..=6)
                        .map(|n| {
                            CheckmarkItem {
                                label: if n == 1 { "1 Cat".into() } else { format!("{n} Cats") },
                                checked: self.lockscreen.cat_count == n,
                                activate: Box::new(move |this: &mut Self, _| {
                                    this.lockscreen.cat_count = n;
                                    save_lockscreen_config(&this.lockscreen);
                                }),
                                ..Default::default()
                            }
                            .into()
                        })
                        .collect();

                    let ls_scale_items: Vec<MenuItem<Self>> = (2u16..=6)
                        .map(|s| {
                            CheckmarkItem {
                                label: format!("{s}x"),
                                checked: self.lockscreen.cat_scale == s,
                                activate: Box::new(move |this: &mut Self, _| {
                                    this.lockscreen.cat_scale = s;
                                    save_lockscreen_config(&this.lockscreen);
                                }),
                                ..Default::default()
                            }
                            .into()
                        })
                        .collect();

                    let model_submenus: Vec<MenuItem<Self>> = (0..self.lockscreen.cat_count.clamp(1, 6))
                        .map(|slot| {
                            let cur_model = self.lockscreen.cat_models[slot].clone();
                            let choices: Vec<MenuItem<Self>> = CAT_MODELS
                                .iter()
                                .map(|&(cid, label)| {
                                    let cid_owned = cid.to_string();
                                    CheckmarkItem {
                                        label: label.into(),
                                        checked: cur_model == cid,
                                        activate: Box::new(move |this: &mut Self, _| {
                                            this.lockscreen.cat_models[slot] = cid_owned.clone();
                                            save_lockscreen_config(&this.lockscreen);
                                        }),
                                        ..Default::default()
                                    }
                                    .into()
                                })
                                .collect();
                            Submenu {
                                label: format!("Cat {}", slot + 1),
                                submenu: choices,
                                ..Default::default()
                            }
                            .into()
                        })
                        .collect();

                    vec![
                        Submenu {
                            label: "Number of Cats".into(),
                            submenu: count_items,
                            ..Default::default()
                        }
                        .into(),
                        Submenu {
                            label: "Scale".into(),
                            submenu: ls_scale_items,
                            ..Default::default()
                        }
                        .into(),
                        Submenu {
                            label: "Cat Models".into(),
                            submenu: model_submenus,
                            ..Default::default()
                        }
                        .into(),
                        MenuItem::Separator,
                        StandardItem {
                            label: "Open Lockscreen Settings".into(),
                            icon_name: "configure".into(),
                            activate: Box::new(|_this: &mut Self, _| {
                                open_lockscreen_settings();
                            }),
                            ..Default::default()
                        }
                        .into(),
                        StandardItem {
                            label: "Install / Update Lockscreen".into(),
                            icon_name: "view-refresh".into(),
                            activate: Box::new(|_this: &mut Self, _| {
                                run_lockscreen_installer();
                            }),
                            ..Default::default()
                        }
                        .into(),
                        StandardItem {
                            label: "Preview Lockscreen".into(),
                            icon_name: "view-preview".into(),
                            activate: Box::new(|this: &mut Self, _| {
                                preview_lockscreen(&this.lockscreen);
                            }),
                            ..Default::default()
                        }
                        .into(),
                    ]
                },
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "About".into(),
                icon_name: "help-about".into(),
                activate: Box::new(|this: &mut Self, _| {
                    show_about_dialog(&this.cfg.cat_id);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit All".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|this: &mut Self, _| {
                    let _ = this.tx.send(TrayCmd::QuitAll);
                }),
                ..Default::default()
            }
            .into(),
        ]);

        items
    }
}

fn show_about_dialog(cat_id: &str) {
    let cat_id_owned = cat_id.to_string();
    let msg = format!(
        "Mochi Desk Cat v{}\n\n\
         Author: adjieputnug\n\
         Contributors: ciagyu\n\
         License: MIT License\n\
         Style: Smooth chubby doodle calico inspired by @midnightzooomies & Desk Pet",
        env!("CARGO_PKG_VERSION")
    );
    thread::spawn(move || {
        let runtime_dir = env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
        let icon_path = PathBuf::from(runtime_dir).join("mochi-desk-cat-about.png");
        let icon_str = if export_icon_png(&icon_path, &cat_id_owned).is_ok() {
            icon_path.to_string_lossy().into_owned()
        } else {
            "mochi-desk-cat".to_string()
        };

        if let Ok(status) = std::process::Command::new("kdialog")
            .args([
                "--icon",
                &icon_str,
                "--desktopfile",
                "mochi-desk-cat",
                "--title",
                "About Mochi Desk Cat",
                "--msgbox",
                &msg,
            ])
            .status()
        {
            if status.success() {
                return;
            }
        }
        if let Ok(status) = std::process::Command::new("zenity")
            .args([
                "--info",
                "--title=About Mochi Desk Cat",
                &format!("--window-icon={icon_str}"),
                "--no-markup",
                &format!("--text={msg}"),
            ])
            .status()
        {
            if status.success() {
                return;
            }
        }
        let _ = std::process::Command::new("notify-send")
            .args(["-i", &icon_str, "About Mochi Desk Cat", &msg])
            .status();
    });
}

fn find_project_dir() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let mut cur = exe.parent()?;
    for _ in 0..4 {
        if cur.join("installer.sh").is_file() {
            return Some(cur.to_path_buf());
        }
        cur = cur.parent()?;
    }
    None
}

fn notify_user(title: &str, body: &str) {
    if std::process::Command::new("notify-send")
        .args(["-i", "mochi-desk-cat", title, body])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return;
    }
    if std::process::Command::new("kdialog")
        .args(["--title", title, "--passivepopup", body, "5"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return;
    }
    let _ = std::process::Command::new("zenity")
        .args(["--info", &format!("--title={title}"), "--no-markup", &format!("--text={body}")])
        .status();
}

fn current_de_lower() -> String {
    let xdg = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let sess = env::var("DESKTOP_SESSION").unwrap_or_default();
    format!("{xdg} {sess}").to_lowercase()
}

fn try_spawn_cmd(program: &str, args: &[&str]) -> bool {
    std::process::Command::new(program).args(args).spawn().is_ok()
}

fn open_lockscreen_settings() {
    thread::spawn(|| {
        let de = current_de_lower();
        let opened = if de.contains("kde") || de.contains("plasma") {
            try_spawn_cmd("kcmshell6", &["kcm_screenlocker"])
                || try_spawn_cmd("systemsettings", &["kcm_screenlocker"])
                || try_spawn_cmd("kcmshell5", &["kcm_screenlocker"])
        } else if de.contains("gnome") {
            try_spawn_cmd("gnome-extensions", &["prefs", "mochi-desk-cat@adjieputnug"])
                || try_spawn_cmd("gnome-control-center", &["lock"])
                || try_spawn_cmd("gnome-control-center", &["screen"])
        } else if de.contains("xfce") {
            try_spawn_cmd("xfce4-screensaver-preferences", &[])
                || try_spawn_cmd("xscreensaver-demo", &[])
        } else if de.contains("mate") {
            try_spawn_cmd("mate-screensaver-preferences", &[])
                || try_spawn_cmd("xscreensaver-demo", &[])
        } else if de.contains("cinnamon") {
            try_spawn_cmd("cinnamon-settings", &["screensaver"])
                || try_spawn_cmd("xscreensaver-demo", &[])
        } else if de.contains("hyprland") || de.contains("sway") {
            if let Some(dir) = find_project_dir() {
                let snippets = dir.join("lockscreen").join("wlroots");
                let path_str = snippets.to_string_lossy().into_owned();
                try_spawn_cmd("xdg-open", &[&path_str])
            } else {
                false
            }
        } else {
            try_spawn_cmd("xscreensaver-demo", &[])
        };

        if !opened {
            notify_user(
                "Mochi Desk Cat Lockscreen",
                "Could not open Lockscreen Settings automatically. Run './installer.sh --install-lockscreen' or check README.md for your DE.",
            );
        }
    });
}

fn run_lockscreen_installer() {
    thread::spawn(|| {
        let Some(dir) = find_project_dir() else {
            notify_user(
                "Mochi Desk Cat Lockscreen",
                "installer.sh was not found next to the application directory.",
            );
            return;
        };
        let script = dir.join("installer.sh");
        match std::process::Command::new("bash")
            .arg(&script)
            .arg("--install-lockscreen")
            .current_dir(&dir)
            .output()
        {
            Ok(out) if out.status.success() => {
                notify_user(
                    "Mochi Desk Cat Lockscreen",
                    "Lockscreen integration installed! Right-click tray -> Lockscreen -> Open Lockscreen Settings to customize.",
                );
            }
            _ => {
                notify_user(
                    "Mochi Desk Cat Lockscreen",
                    "Failed to run installer.sh --install-lockscreen. Please run it in a terminal to see details.",
                );
            }
        }
    });
}

const LOCKSCREEN_DEFAULT_MODELS: [&str; 6] = [
    "white_calico",
    "orange_white",
    "black_calico",
    "white_gray",
    "black_white",
    "black",
];

#[derive(Clone)]
struct LockscreenConfig {
    cat_count: usize,
    cat_scale: u16,
    cat_models: [String; 6],
}

impl Default for LockscreenConfig {
    fn default() -> Self {
        Self {
            cat_count: 2,
            cat_scale: 4,
            cat_models: LOCKSCREEN_DEFAULT_MODELS.map(|s| s.to_string()),
        }
    }
}

impl LockscreenConfig {
    fn models_csv(&self) -> String {
        self.cat_models.join(",")
    }

    fn active_models_csv(&self) -> String {
        self.cat_models[..self.cat_count.clamp(1, 6)].join(",")
    }
}

fn parse_lockscreen_models_csv(csv: &str) -> [String; 6] {
    let mut out = LOCKSCREEN_DEFAULT_MODELS.map(|s| s.to_string());
    for (i, raw) in csv.split(',').take(6).enumerate() {
        let candidate = raw.trim();
        if CAT_MODELS.iter().any(|(id, _)| *id == candidate) {
            out[i] = candidate.to_string();
        }
    }
    out
}

fn parse_lockscreen_ini(content: &str) -> LockscreenConfig {
    let mut cfg = LockscreenConfig::default();
    let target_section = "[Greeter][Wallpaper][com.adjieputnug.mochideskcat][General]";
    let mut in_section = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = trimmed == target_section;
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            match k.trim() {
                "CatCount" => {
                    if let Ok(n) = v.trim().parse::<usize>() {
                        cfg.cat_count = n.clamp(1, 6);
                    }
                }
                "CatScale" => {
                    if let Ok(s) = v.trim().parse::<u16>() {
                        cfg.cat_scale = s.clamp(2, 6);
                    }
                }
                "CatModels" => {
                    cfg.cat_models = parse_lockscreen_models_csv(v.trim());
                }
                _ => {}
            }
        }
    }
    cfg
}

fn kscreenlockerrc_path() -> PathBuf {
    let base = env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env::var("HOME").unwrap_or_default()).join(".config"));
    base.join("kscreenlockerrc")
}

fn load_lockscreen_config() -> LockscreenConfig {
    let de = current_de_lower();
    if de.contains("gnome") {
        let mut cfg = LockscreenConfig::default();
        let read_gs = |key: &str| -> Option<String> {
            let out = std::process::Command::new("gsettings")
                .args(["get", "org.gnome.shell.extensions.mochi-desk-cat", key])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            Some(String::from_utf8_lossy(&out.stdout).trim().trim_matches('\'').to_string())
        };
        if let Some(v) = read_gs("cat-count").and_then(|s| s.parse::<usize>().ok()) {
            cfg.cat_count = v.clamp(1, 6);
        }
        if let Some(v) = read_gs("cat-scale").and_then(|s| s.parse::<u16>().ok()) {
            cfg.cat_scale = v.clamp(2, 6);
        }
        if let Some(csv) = read_gs("cat-models") {
            cfg.cat_models = parse_lockscreen_models_csv(&csv);
        }
        return cfg;
    }

    fs::read_to_string(kscreenlockerrc_path())
        .map(|s| parse_lockscreen_ini(&s))
        .unwrap_or_default()
}

fn save_lockscreen_config(cfg: &LockscreenConfig) {
    let snapshot = cfg.clone();
    thread::spawn(move || {
        let count_str = snapshot.cat_count.clamp(1, 6).to_string();
        let scale_str = snapshot.cat_scale.clamp(2, 6).to_string();
        let models_csv = snapshot.models_csv();

        // Sync KDE Plasma 6 kscreenlockerrc safely without touching BackgroundImage
        for tool in ["kwriteconfig6", "kwriteconfig5"] {
            let ok = std::process::Command::new(tool)
                .args([
                    "--file",
                    "kscreenlockerrc",
                    "--group",
                    "Greeter",
                    "--group",
                    "Wallpaper",
                    "--group",
                    "com.adjieputnug.mochideskcat",
                    "--group",
                    "General",
                    "--key",
                    "CatCount",
                    &count_str,
                ])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                for (key, val) in [("CatScale", scale_str.as_str()), ("CatModels", models_csv.as_str())] {
                    let _ = std::process::Command::new(tool)
                        .args([
                            "--file",
                            "kscreenlockerrc",
                            "--group",
                            "Greeter",
                            "--group",
                            "Wallpaper",
                            "--group",
                            "com.adjieputnug.mochideskcat",
                            "--group",
                            "General",
                            "--key",
                            key,
                            val,
                        ])
                        .status();
                }
                break;
            }
        }

        // Sync GNOME Shell extension settings when available
        let schema = "org.gnome.shell.extensions.mochi-desk-cat";
        let _ = std::process::Command::new("gsettings")
            .args(["set", schema, "cat-count", &count_str])
            .status();
        let _ = std::process::Command::new("gsettings")
            .args(["set", schema, "cat-scale", &scale_str])
            .status();
        let _ = std::process::Command::new("gsettings")
            .args(["set", schema, "cat-models", &models_csv])
            .status();

        // Regenerate wlroots static wallpaper if already installed
        let data_dir = env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(env::var("HOME").unwrap_or_default()).join(".local/share"));
        let wall_path = data_dir.join("mochi-desk-cat").join("lockscreen-wallpaper.png");
        if wall_path.is_file() {
            let active: Vec<String> = snapshot.cat_models[..snapshot.cat_count.clamp(1, 6)].to_vec();
            let _ = export_lockscreen_wallpaper(
                &wall_path,
                1920,
                1080,
                (0x1b, 0x22, 0x30),
                &active,
                snapshot.cat_scale.clamp(2, 6),
            );
        }
    });
}

fn preview_lockscreen(ls: &LockscreenConfig) {
    let cat_count = ls.cat_count.clamp(1, 6);
    let scale = ls.cat_scale.clamp(2, 5);
    let models_csv = ls.active_models_csv();
    thread::spawn(move || {
        let de = current_de_lower();
        if de.contains("kde") || de.contains("plasma") {
            let greet = ["/usr/libexec/kscreenlocker_greet", "/usr/lib/kscreenlocker_greet"]
                .into_iter()
                .find(|p| Path::new(p).is_file());
            if let Some(bin) = greet {
                let _ = std::process::Command::new(bin).arg("--testing").spawn();
                return;
            }
        }
        if let Ok(exe) = env::current_exe() {
            let _ = std::process::Command::new(exe)
                .args([
                    "--screensaver",
                    "--count",
                    &cat_count.to_string(),
                    "--cats",
                    &models_csv,
                    "--scale",
                    &scale.to_string(),
                ])
                .spawn();
        }
    });
}

fn find_argb_visual(screen: &Screen) -> Option<(u8, Visualid)> {
    for d in &screen.allowed_depths {
        if d.depth == 32 {
            for v in &d.visuals {
                if v.class == VisualClass::TRUE_COLOR {
                    return Some((32, v.visual_id));
                }
            }
        }
    }
    None
}

fn win_dims(scale: u16, idle_roaming: bool) -> (u16, u16) {
    let s = scale as u16;
    let w = if idle_roaming { 32 * s } else { 40 * s };
    let h = 32 * s + OVERLAY_RESERVE_PX as u16;
    (w, h)
}

fn query_workarea_bottom(conn: &impl Connection, screen: &Screen) -> i32 {
    let screen_h = screen.height_in_pixels as i32;
    let fallback = (screen_h - 36).max(0);
    let Ok(atom_cookie) = conn.intern_atom(false, b"_NET_WORKAREA") else {
        return fallback;
    };
    let Ok(atom_reply) = atom_cookie.reply() else {
        return fallback;
    };
    let Ok(prop_cookie) = conn.get_property(
        false,
        screen.root,
        atom_reply.atom,
        AtomEnum::CARDINAL,
        0,
        4,
    ) else {
        return fallback;
    };
    let Ok(prop_reply) = prop_cookie.reply() else {
        return fallback;
    };
    if let Some(mut vals) = prop_reply.value32() {
        let _x = vals.next();
        if let (Some(y), Some(_w), Some(h)) = (vals.next(), vals.next(), vals.next()) {
            if h > 0 {
                return ((y + h) as i32).clamp(100, screen_h);
            }
        }
    }
    fallback
}

fn desk_floor_y(workarea_bottom: i32, screen_h: i32, win_h: u16, scale: u16) -> i32 {
    // Trim the ~2.4*scale transparent bottom margin inside the 32*scale sprite canvas
    // so the wooden desk / cat paws rest ~1-2px flush above the taskbar.
    let bottom_trim = (scale as i32) * 2;
    let max_y = (screen_h - win_h as i32).max(0);
    (workarea_bottom - win_h as i32 + bottom_trim).clamp(0, max_y)
}

fn set_window_hints(conn: &impl Connection, win: Window, always_on_top: bool) {
    let atom = |name: &[u8]| -> Option<Atom> {
        conn.intern_atom(false, name).ok()?.reply().ok().map(|r| r.atom)
    };
    if let Some(motif) = atom(b"_MOTIF_WM_HINTS") {
        let hints: [u32; 5] = [2, 0, 0, 0, 0];
        let _ = conn.change_property32(PropMode::REPLACE, win, motif, motif, &hints);
    }
    if let Some(net_state) = atom(b"_NET_WM_STATE") {
        let mut states = Vec::new();
        for name in [
            b"_NET_WM_STATE_SKIP_TASKBAR".as_slice(),
            b"_NET_WM_STATE_SKIP_PAGER".as_slice(),
            b"_NET_WM_STATE_STICKY".as_slice(),
        ] {
            if let Some(a) = atom(name) {
                states.push(a);
            }
        }
        if always_on_top {
            if let Some(a) = atom(b"_NET_WM_STATE_ABOVE") {
                states.push(a);
            }
        }
        let _ = conn.change_property32(PropMode::REPLACE, win, net_state, AtomEnum::ATOM, &states);
    }
}

fn apply_click_through(conn: &impl Connection, win: Window, w: u16, h: u16, click_through: bool) {
    if click_through {
        let _ = conn.shape_rectangles(shape::SO::SET, shape::SK::INPUT, ClipOrdering::UNSORTED, win, 0, 0, &[]);
    } else {
        let rect = Rectangle {
            x: 0,
            y: 0,
            width: w,
            height: h,
        };
        let _ = conn.shape_rectangles(shape::SO::SET, shape::SK::INPUT, ClipOrdering::UNSORTED, win, 0, 0, &[rect]);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PetState {
    Sit,
    Walk,
    Sleep,
    Jump,
    Fall,
}

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum PlayMode {
    None,
    Run,
    Zoomies,
    Chase,
    Flee,
    Cursor,
}

struct CatEntity {
    win: Window,
    gc: Gcontext,
    cat_id: String,
    scale: u16,
    win_x: i32,
    win_y: i32,
    w: u16,
    h: u16,
    tap_count: u64,

    last_activity: Instant,
    happy_until: Option<Instant>,
    tap_until: Option<Instant>,
    tap_side: u8,
    last_paw: u8,

    idle_roaming: bool,
    returning_to_desk: bool,
    desk_pos: Option<(i32, i32)>,
    is_sleeping: bool,

    pet_state: PetState,
    pet_dir: i32,
    roam_vy: i32,
    state_until: Instant,

    current_ledge: Option<Ledge>,
    jump_start: (i32, i32),
    jump_target: (i32, i32),
    jump_target_ledge: Option<Ledge>,
    jump_step: u32,
    jump_total_steps: u32,
    fall_vy: f64,

    play_mode: PlayMode,
    play_target_idx: Option<usize>,
    play_bubble_text: &'static str,
    play_bubble_ticks: u32,
    hover_alpha: u16,
    chaos_cooldown_until: Instant,
    cursor_catch_until: Instant,

    // Tom & Jerry cartoon fight cloud state
    fight_ticks: u32,
    fight_center: (i32, i32),
    fight_word: &'static str,
    fight_opponent: Option<usize>,
    fight_loser: bool,

    // Injury & bed-rest care state
    fight_count: u32,
    injured_ticks: u32,
    bed_ticks: u32,
    caring_for: Option<usize>,
    watching: bool,
    singing: bool,
    overflow_roam: bool,
    music_instrument: Option<u8>,
    music_bag: Vec<u8>,
    music_last_cat: Option<u8>,
    music_last_guitar: Option<u8>,
    music_pose_until: Instant,
    music_typing_until: Option<Instant>,
    media_bubble_text: String,

    anim_offset: f32,
    walk_phase: f32,
    land_squish: f32,
    l_paw_press: f32,
    r_paw_press: f32,
    watch_start: Instant,

    dragging: bool,
    moved_during_drag: bool,
    drag_start_root: (i32, i32),
    drag_start_win: (i32, i32),
    bgra: Vec<u8>,
}

impl CatEntity {
    fn spawn(
        conn: &impl Connection,
        screen: &Screen,
        depth: u8,
        visual: Visualid,
        cmap: Colormap,
        cat_id: String,
        cfg: &CatConfig,
        offset_x: i32,
        workarea_bottom: i32,
        rng: &mut Rng,
    ) -> Option<Self> {
        let start_roam = cfg.always_roam || cfg.cursor_play;
        let (w, h) = win_dims(cfg.scale, start_roam);
        let max_x = (screen.width_in_pixels as i32 - w as i32).max(0);
        let win_x = (screen.width_in_pixels as i32 - w as i32 - 32 - offset_x).clamp(0, max_x);
        let win_y = desk_floor_y(workarea_bottom, screen.height_in_pixels as i32, h, cfg.scale);

        let win = conn.generate_id().ok()?;
        let values = CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .colormap(cmap)
            .event_mask(
                EventMask::EXPOSURE
                    | EventMask::BUTTON_PRESS
                    | EventMask::BUTTON_RELEASE
                    | EventMask::POINTER_MOTION,
            );
        conn.create_window(
            depth,
            win,
            screen.root,
            win_x as i16,
            win_y as i16,
            w,
            h,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            &values,
        )
        .ok()?;
        let _ = conn.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            b"Mochi Desk Cat",
        );
        set_window_hints(conn, win, cfg.always_on_top);
        apply_click_through(conn, win, w, h, cfg.click_through);
        let _ = conn.map_window(win);
        let gc = conn.generate_id().ok()?;
        let _ = conn.create_gc(gc, win, &CreateGCAux::new());

        let now = Instant::now();
        Some(Self {
            win,
            gc,
            cat_id,
            scale: cfg.scale,
            win_x,
            win_y,
            w,
            h,
            tap_count: 0,
            last_activity: now,
            happy_until: None,
            tap_until: None,
            tap_side: 0,
            last_paw: 1,
            idle_roaming: start_roam,
            returning_to_desk: false,
            desk_pos: Some((win_x, win_y)),
            is_sleeping: false,
            pet_state: if start_roam { PetState::Walk } else { PetState::Sit },
            pet_dir: 1,
            roam_vy: 0,
            state_until: now + Duration::from_secs_f64(rng.range_f64(2.5, 5.0)),
            current_ledge: None,
            jump_start: (win_x, win_y),
            jump_target: (win_x, win_y),
            jump_target_ledge: None,
            jump_step: 0,
            jump_total_steps: 26,
            fall_vy: 0.0,
            play_mode: if cfg.cursor_play { PlayMode::Cursor } else { PlayMode::None },
            play_target_idx: None,
            play_bubble_text: "",
            play_bubble_ticks: 0,
            hover_alpha: 255,
            chaos_cooldown_until: now,
            cursor_catch_until: now,
            fight_ticks: 0,
            fight_center: (win_x, win_y),
            fight_word: "POW!",
            fight_opponent: None,
            fight_loser: false,
            fight_count: 0,
            injured_ticks: 0,
            bed_ticks: 0,
            caring_for: None,
            watching: false,
            singing: false,
            overflow_roam: false,
            music_instrument: None,
            music_bag: Vec::new(),
            music_last_cat: None,
            music_last_guitar: None,
            music_pose_until: now,
            music_typing_until: None,
            media_bubble_text: String::new(),
            anim_offset: rng.range_f64(0.0, 10.0) as f32,
            walk_phase: 0.0,
            land_squish: 0.0,
            l_paw_press: 0.0,
            r_paw_press: 0.0,
            watch_start: now,
            dragging: false,
            moved_during_drag: false,
            drag_start_root: (0, 0),
            drag_start_win: (win_x, win_y),
            bgra: vec![0u8; (w as usize) * (h as usize) * 4],
        })
    }

    fn resize_if_needed(&mut self, conn: &impl Connection, click_through: bool) {
        let (nw, nh) = win_dims(self.scale, self.idle_roaming);
        if nw != self.w || nh != self.h {
            self.w = nw;
            self.h = nh;
            let _ = conn.configure_window(
                self.win,
                &ConfigureWindowAux::new()
                    .width(nw as u32)
                    .height(nh as u32),
            );
            apply_click_through(conn, self.win, nw, nh, click_through);
        }
    }

    fn move_to(&mut self, conn: &impl Connection, x: i32, y: i32) {
        if x != self.win_x || y != self.win_y {
            self.win_x = x;
            self.win_y = y;
            let _ = conn.configure_window(self.win, &ConfigureWindowAux::new().x(x).y(y));
        }
    }

    fn wake_up(&mut self, conn: &impl Connection, cfg: &CatConfig) {
        self.last_activity = Instant::now();
        if self.watching || self.singing {
            // Stay seated and keep watching/singing; typing/clicking must not interrupt
            self.is_sleeping = false;
            return;
        }
        self.is_sleeping = false;
        self.play_mode = if cfg.cursor_play { PlayMode::Cursor } else { PlayMode::None };
        self.play_target_idx = None;
        self.play_bubble_ticks = 0;
        self.fight_ticks = 0;
        self.fight_opponent = None;
        self.fight_loser = false;
        self.injured_ticks = 0;
        self.bed_ticks = 0;
        self.caring_for = None;

        if cfg.always_roam || self.overflow_roam || cfg.cursor_play {
            return;
        }
        if self.idle_roaming && !self.returning_to_desk {
            if let Some((dx, _)) = self.desk_pos {
                self.returning_to_desk = true;
                self.happy_until = None;
                self.current_ledge = None;
                self.pet_state = PetState::Walk;
                self.pet_dir = if dx >= self.win_x { 1 } else { -1 };
            } else {
                self.idle_roaming = false;
                self.current_ledge = None;
                self.pet_state = PetState::Sit;
                self.resize_if_needed(conn, cfg.click_through);
            }
        }
    }

    fn trigger_tap(&mut self, conn: &impl Connection, kind: InputKind, cfg: &CatConfig) {
        self.wake_up(conn, cfg);
        self.tap_count += 1;
        if self.singing && matches!(kind, InputKind::Left | InputKind::Right | InputKind::Both) {
            self.music_typing_until = Some(Instant::now() + Duration::from_secs(6));
        }
        match kind {
            InputKind::Both => {
                self.tap_side = 2;
                self.l_paw_press = 1.0;
                self.r_paw_press = 1.0;
            }
            InputKind::Left => {
                self.tap_side = 0;
                self.last_paw = 0;
                self.l_paw_press = 1.0;
            }
            InputKind::Right => {
                self.tap_side = 1;
                self.last_paw = 1;
                self.r_paw_press = 1.0;
            }
            InputKind::Mouse => {
                self.last_paw = 1 - self.last_paw;
                self.tap_side = self.last_paw;
                if self.last_paw == 0 {
                    self.l_paw_press = 1.0;
                } else {
                    self.r_paw_press = 1.0;
                }
            }
            InputKind::MouseMove(_, _) => return,
        }
        self.tap_until = Some(Instant::now() + Duration::from_millis(TAP_RESET_MS));
    }

    fn pet(&mut self, conn: &impl Connection, cfg: &CatConfig) {
        self.wake_up(conn, cfg);
        let now = Instant::now();
        self.happy_until = Some(now + Duration::from_millis(HAPPY_DURATION_MS));
        self.land_squish = 0.8;
        if self.idle_roaming {
            self.pet_state = PetState::Sit;
            self.state_until = now + Duration::from_millis(2500);
        }
    }

    fn start_jump_to(&mut self, target: (i32, i32), target_ledge: Option<Ledge>, steps: u32) {
        self.jump_start = (self.win_x, self.win_y);
        self.jump_target = target;
        self.jump_target_ledge = target_ledge;
        self.jump_step = 0;
        self.jump_total_steps = steps.max(1);
        self.pet_dir = if target.0 >= self.win_x { 1 } else { -1 };
        self.pet_state = PetState::Jump;
    }

    fn start_mini_hop(&mut self, dx: i32, screen_w: i32, floor_y: i32) {
        let mut tx = self.win_x + dx;
        let ty = if let Some(ledge) = self.current_ledge {
            let max_tx = ledge.x.max(ledge.x + ledge.w - self.w as i32);
            tx = tx.clamp(ledge.x, max_tx);
            self.win_y
        } else {
            let max_tx = (screen_w - self.w as i32).max(0);
            tx = tx.clamp(0, max_tx);
            self.win_y.min(floor_y)
        };
        self.start_jump_to((tx, ty), self.current_ledge, 16);
    }

    fn start_roam_jump(
        &mut self,
        ledges: &[Ledge],
        screen_w: i32,
        screen_h: i32,
        floor_y: i32,
        jump_on_windows: bool,
        rng: &mut Rng,
    ) -> bool {
        let max_tx = (screen_w - self.w as i32).max(0);
        let min_y = 60.min(floor_y);

        // 55% chance to jump onto/between open windows & dialogs when enabled
        if jump_on_windows && !ledges.is_empty() && rng.f64() < 0.55 {
            let pool: Vec<Ledge> = if self.current_ledge.is_some() {
                ledges
                    .iter()
                    .copied()
                    .filter(|l| Some(*l) != self.current_ledge)
                    .collect()
            } else {
                ledges.to_vec()
            };
            if let Some(&ledge) = if pool.is_empty() {
                ledges.first()
            } else {
                Some(&pool[(rng.next_u64() as usize) % pool.len()])
            } {
                let l_max_x = ledge.x.max(ledge.x + ledge.w - self.w as i32);
                let tx = rng.range_i32(ledge.x, l_max_x);
                let ty = (ledge.y - self.h as i32 + 8).max(0);
                self.start_jump_to((tx, ty), Some(ledge), 26);
                return true;
            }
        }

        // Otherwise jump to a 2D spot across the screen (or back down to floor)
        let _ = screen_h;
        let tx = rng.range_i32(0, max_tx);
        let ty = if rng.f64() < 0.45 {
            floor_y
        } else {
            rng.range_i32(min_y, floor_y)
        };
        self.start_jump_to((tx, ty), None, 26);
        true
    }
}

fn pick_next_music_pose(
    bag: &mut Vec<u8>,
    last_cat: &mut Option<u8>,
    last_guitar: &mut Option<u8>,
    rng: &mut Rng,
) -> Option<u8> {
    if bag.is_empty() {
        *bag = vec![0, 1, 2, 3, 4];
        for i in (1..bag.len()).rev() {
            let j = (rng.next_u64() as usize) % (i + 1);
            bag.swap(i, j);
        }
        if let Some(prev) = *last_cat {
            if bag.last() == Some(&prev) {
                let swap_idx = (rng.next_u64() as usize) % (bag.len() - 1);
                let last_idx = bag.len() - 1;
                bag.swap(swap_idx, last_idx);
            }
        }
    }

    let cat = bag.pop().unwrap_or(4);
    *last_cat = Some(cat);
    match cat {
        0 => {
            let g = match *last_guitar {
                Some(prev_g) if prev_g <= 2 => {
                    let choices = [(prev_g + 1) % 3, (prev_g + 2) % 3];
                    choices[(rng.next_u64() as usize) % 2]
                }
                _ => rng.range_i32(0, 2) as u8,
            };
            *last_guitar = Some(g);
            Some(g)
        }
        1 => Some(3),
        2 => Some(4),
        3 => Some(5),
        _ => None,
    }
}

fn pick_distinct_cat(cats: &[CatEntity], rng: &mut Rng) -> String {
    let used: HashSet<&str> = cats.iter().map(|c| c.cat_id.as_str()).collect();
    let avail: Vec<&str> = CAT_MODELS
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| !used.contains(id))
        .collect();
    let pool: Vec<&str> = if avail.is_empty() {
        CAT_MODELS.iter().map(|(id, _)| *id).collect()
    } else {
        avail
    };
    pool[(rng.next_u64() as usize) % pool.len()].to_string()
}

fn compute_row_slot_x(idx: usize, count: usize, cat_w: i32, screen_w: i32) -> i32 {
    let margin = 4;
    let right_x = (screen_w - cat_w - margin).max(0);
    if count <= 1 {
        return right_x;
    }
    let left_x = margin.min(right_x);
    let span = right_x - left_x;
    // Trim transparent left/right sprite padding (~14% of window width) so adjacent desks sit snug
    let cozy_step = ((cat_w * 86) / 100 + 2).max(1);
    if ((count - 1) as i32) * cozy_step <= span {
        right_x - (idx as i32) * cozy_step
    } else {
        right_x - ((idx as i32) * span) / ((count - 1) as i32)
    }
}

fn max_keyboard_slots(screen_w: i32, scale: u16) -> usize {
    let kb_w = win_dims(scale, false).0 as i32;
    let usable = (screen_w - 8).max(kb_w);
    let slot_step = ((kb_w * 86) / 100 + 2).max(1);
    ((usable - kb_w) / slot_step + 1).max(1) as usize
}

fn enforce_keyboard_capacity(
    cats: &mut [CatEntity],
    conn: &impl Connection,
    cfg: &CatConfig,
    screen_w: i32,
) {
    if cfg.always_roam {
        for c in cats.iter_mut() {
            c.overflow_roam = false;
        }
        return;
    }
    let limit = max_keyboard_slots(screen_w, cfg.scale);
    for (idx, c) in cats.iter_mut().enumerate() {
        let should_overflow = idx >= limit;
        c.overflow_roam = should_overflow;
        if should_overflow {
            c.returning_to_desk = false;
            if !c.idle_roaming {
                c.idle_roaming = true;
                c.resize_if_needed(conn, cfg.click_through);
            }
            c.pet_state = PetState::Walk;
        }
    }
}

fn relayout_desk_positions(
    cats: &mut [CatEntity],
    conn: &impl Connection,
    cfg: &CatConfig,
    screen_w: i32,
    screen_h: i32,
    workarea_bottom: i32,
) {
    if cats.is_empty() || cfg.always_roam {
        return;
    }
    let (kb_w, kb_h) = win_dims(cfg.scale, false);
    let desk_y = desk_floor_y(workarea_bottom, screen_h, kb_h, cfg.scale);
    let kb_total = cats.iter().filter(|c| !c.overflow_roam).count().max(1);
    let mut kb_idx = 0usize;

    for c in cats.iter_mut() {
        if !c.overflow_roam {
            let slot_x = compute_row_slot_x(kb_idx, kb_total, kb_w as i32, screen_w);
            kb_idx += 1;
            c.desk_pos = Some((slot_x, desk_y));
            if !c.idle_roaming && !c.dragging && !c.watching && !c.singing {
                c.move_to(conn, slot_x, desk_y);
            }
        }
    }
}

fn run_app(rx: Receiver<TrayCmd>, mut cfg: CatConfig, startup_cats: Vec<String>) {
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        eprintln!("mochi-desk-cat: cannot connect to X11 display");
        return;
    };
    let screen = &conn.setup().roots[screen_num];
    let Some((depth, visual)) = find_argb_visual(screen) else {
        eprintln!("mochi-desk-cat: 32-bit ARGB TrueColor visual not available");
        return;
    };
    let cmap = conn.generate_id().unwrap();
    let _ = conn.create_colormap(ColormapAlloc::NONE, cmap, screen.root, visual);
    let workarea_bottom = query_workarea_bottom(&conn, screen);

    let (ev_tx, ev_rx) = mpsc::channel::<InputKind>();
    let use_evdev = start_evdev_listener(ev_tx);

    let mut rng = Rng::new();
    let mut cats: Vec<CatEntity> = Vec::new();
    for (idx, cid) in startup_cats.into_iter().enumerate() {
        let offset_x = ((idx as i32) * 150) % 900;
        if let Some(cat) = CatEntity::spawn(
            &conn,
            screen,
            depth,
            visual,
            cmap,
            cid,
            &cfg,
            offset_x,
            workarea_bottom,
            &mut rng,
        ) {
            cats.push(cat);
        }
    }
    let _ = conn.flush();

    let mut tracker = WindowTracker::new();
    let media_state = media_watcher::start_media_watcher();
    let (cur_tx, cur_rx) = mpsc::channel::<(i32, i32)>();
    window_tracker::spawn_cursor_watcher(cur_tx);
    let mut cached_media = MediaState::default();
    let mut cached_ledges: Vec<Ledge> = Vec::new();
    let mut prev_keymap = [0u8; 32];
    let screen_w = screen.width_in_pixels as i32;
    let screen_h = screen.height_in_pixels as i32;
    enforce_keyboard_capacity(&mut cats, &conn, &cfg, screen_w);
    relayout_desk_positions(&mut cats, &conn, &cfg, screen_w, screen_h, workarea_bottom);
    let initial_cursor = conn
        .query_pointer(screen.root)
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|p| (p.root_x as i32, p.root_y as i32))
        .unwrap_or((screen_w / 2, screen_h / 2));
    let mut tracked_cursor = initial_cursor;
    let mut last_x11_cursor = initial_cursor;
    let start_time = Instant::now();
    let mut tick: u64 = 0;

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                TrayCmd::PetAll => {
                    for c in &mut cats {
                        c.pet(&conn, &cfg);
                    }
                }
                TrayCmd::SetCat(id) => {
                    cfg.cat_id = id.clone();
                    if let Some(first) = cats.first_mut() {
                        first.cat_id = id;
                    }
                    save_config(&cfg);
                }
                TrayCmd::AddCat(opt_id) => {
                    if cats.len() < MAX_CATS {
                        let cid = opt_id.unwrap_or_else(|| pick_distinct_cat(&cats, &mut rng));
                        let offset_x = ((cats.len() as i32) * 150) % 900;
                        if let Some(cat) = CatEntity::spawn(
                            &conn,
                            screen,
                            depth,
                            visual,
                            cmap,
                            cid,
                            &cfg,
                            offset_x,
                            workarea_bottom,
                            &mut rng,
                        ) {
                            cats.push(cat);
                            enforce_keyboard_capacity(&mut cats, &conn, &cfg, screen_w);
                            relayout_desk_positions(
                                &mut cats,
                                &conn,
                                &cfg,
                                screen_w,
                                screen_h,
                                workarea_bottom,
                            );
                        }
                    }
                }
                TrayCmd::RemoveLastCat => {
                    if cats.len() > 1 {
                        if let Some(removed) = cats.pop() {
                            let _ = conn.destroy_window(removed.win);
                            let _ = conn.free_gc(removed.gc);
                            enforce_keyboard_capacity(&mut cats, &conn, &cfg, screen_w);
                            relayout_desk_positions(
                                &mut cats,
                                &conn,
                                &cfg,
                                screen_w,
                                screen_h,
                                workarea_bottom,
                            );
                        }
                    }
                }
                TrayCmd::SetScale(s) => {
                    cfg.scale = s;
                    for c in &mut cats {
                        c.scale = s;
                        c.resize_if_needed(&conn, cfg.click_through);
                    }
                    enforce_keyboard_capacity(&mut cats, &conn, &cfg, screen_w);
                    relayout_desk_positions(
                        &mut cats,
                        &conn,
                        &cfg,
                        screen_w,
                        screen_h,
                        workarea_bottom,
                    );
                    save_config(&cfg);
                }
                TrayCmd::ToggleAlwaysRoam(val) => {
                    cfg.always_roam = val;
                    let now = Instant::now();
                    for c in &mut cats {
                        c.last_activity = now;
                        c.is_sleeping = false;
                        if val {
                            c.overflow_roam = false;
                            c.desk_pos = Some((c.win_x, c.win_y));
                            c.idle_roaming = true;
                            c.returning_to_desk = false;
                            c.pet_state = PetState::Walk;
                            c.resize_if_needed(&conn, cfg.click_through);
                        } else if !cfg.cursor_play {
                            c.wake_up(&conn, &cfg);
                        }
                    }
                    if !val {
                        enforce_keyboard_capacity(&mut cats, &conn, &cfg, screen_w);
                        relayout_desk_positions(
                            &mut cats,
                            &conn,
                            &cfg,
                            screen_w,
                            screen_h,
                            workarea_bottom,
                        );
                    }
                    save_config(&cfg);
                }
                TrayCmd::ToggleCursorPlay(val) => {
                    cfg.cursor_play = val;
                    let now = Instant::now();
                    for c in &mut cats {
                        c.last_activity = now;
                        c.is_sleeping = false;
                        if val {
                            if !c.idle_roaming {
                                c.desk_pos = Some((c.win_x, c.win_y));
                                c.idle_roaming = true;
                                c.resize_if_needed(&conn, cfg.click_through);
                            }
                            c.returning_to_desk = false;
                            c.current_ledge = None;
                            c.play_mode = PlayMode::Cursor;
                            c.pet_state = PetState::Walk;
                            c.play_bubble_text = "CURSOR!";
                            c.play_bubble_ticks = 44;
                        } else {
                            c.play_mode = PlayMode::None;
                            if !cfg.always_roam {
                                c.wake_up(&conn, &cfg);
                            }
                        }
                    }
                    save_config(&cfg);
                }
                TrayCmd::ToggleClickThrough(val) => {
                    cfg.click_through = val;
                    for c in &cats {
                        apply_click_through(&conn, c.win, c.w, c.h, val);
                    }
                    save_config(&cfg);
                }
                TrayCmd::ToggleCounter(val) => {
                    cfg.show_counter = val;
                    save_config(&cfg);
                }
                TrayCmd::ResetCounter => {
                    for c in &mut cats {
                        c.tap_count = 0;
                    }
                }
                TrayCmd::ToggleAlwaysOnTop(val) => {
                    cfg.always_on_top = val;
                    for c in &cats {
                        set_window_hints(&conn, c.win, val);
                    }
                    save_config(&cfg);
                }
                TrayCmd::ToggleJumpOnWindows(val) => {
                    cfg.jump_on_windows = val;
                    if !val {
                        for c in &mut cats {
                            if c.current_ledge.is_some() {
                                c.current_ledge = None;
                                c.pet_state = PetState::Fall;
                                c.fall_vy = 1.0;
                            }
                        }
                    }
                    save_config(&cfg);
                }
                TrayCmd::ToggleWatchVideo(val) => {
                    cfg.watch_video = val;
                    save_config(&cfg);
                }
                TrayCmd::ToggleListenMusic(val) => {
                    cfg.listen_music = val;
                    save_config(&cfg);
                }
                TrayCmd::QuitAll => return,
            }
        }

        // Compositor cursor watcher updates (Hyprland / KDE Wayland)
        while let Ok(pos) = cur_rx.try_recv() {
            tracked_cursor = pos;
        }

        // Handle X11 mouse drag & click-to-pet events (when click_through is off)
        while let Ok(Some(ev)) = conn.poll_for_event() {
            match ev {
                Event::ButtonPress(bp) if bp.detail == 1 => {
                    if let Some(c) = cats.iter_mut().find(|c| c.win == bp.event) {
                        c.dragging = true;
                        c.moved_during_drag = false;
                        c.drag_start_root = (bp.root_x as i32, bp.root_y as i32);
                        c.drag_start_win = (c.win_x, c.win_y);
                    }
                }
                Event::MotionNotify(mn) => {
                    if let Some(c) = cats.iter_mut().find(|c| c.win == mn.event && c.dragging) {
                        let dx = mn.root_x as i32 - c.drag_start_root.0;
                        let dy = mn.root_y as i32 - c.drag_start_root.1;
                        if dx.abs() > 4 || dy.abs() > 4 {
                            c.moved_during_drag = true;
                            c.move_to(&conn, c.drag_start_win.0 + dx, c.drag_start_win.1 + dy);
                        }
                    }
                }
                Event::ButtonRelease(br) if br.detail == 1 => {
                    if let Some(c) = cats.iter_mut().find(|c| c.win == br.event && c.dragging) {
                        c.dragging = false;
                        if !c.moved_during_drag {
                            c.pet(&conn, &cfg);
                        } else if c.idle_roaming {
                            c.current_ledge = None;
                            let floor_y = desk_floor_y(workarea_bottom, screen_h, c.h, c.scale);
                            if c.win_y < floor_y {
                                if cfg.jump_on_windows {
                                    cached_ledges = tracker.get_window_ledges();
                                }
                                c.pet_state = PetState::Fall;
                                c.fall_vy = 1.0;
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        // Global keyboard/mouse/relative-cursor input
        if use_evdev {
            while let Ok(kind) = ev_rx.try_recv() {
                match kind {
                    InputKind::MouseMove(dx, dy) => {
                        tracked_cursor.0 = (tracked_cursor.0 + dx).clamp(0, screen_w - 1);
                        tracked_cursor.1 = (tracked_cursor.1 + dy).clamp(0, screen_h - 1);
                    }
                    other => {
                        for c in &mut cats {
                            c.trigger_tap(&conn, other, &cfg);
                        }
                    }
                }
            }
        } else if let Ok(cookie) = conn.query_keymap() {
            if let Ok(reply) = cookie.reply() {
                let mut newly_pressed = false;
                for i in 0..32 {
                    if (reply.keys[i] & !prev_keymap[i]) != 0 {
                        newly_pressed = true;
                        break;
                    }
                }
                prev_keymap = reply.keys;
                if newly_pressed {
                    for c in &mut cats {
                        c.trigger_tap(&conn, InputKind::Mouse, &cfg);
                    }
                }
            }
        }

        // Also sync cursor via X11 QueryPointer when cursor_play or click_through is enabled
        if (cfg.cursor_play || cfg.click_through) && tick % 3 == 0 {
            if let Ok(cookie) = conn.query_pointer(screen.root) {
                if let Ok(ptr) = cookie.reply() {
                    let qpos = (ptr.root_x as i32, ptr.root_y as i32);
                    if qpos != last_x11_cursor {
                        tracked_cursor = qpos;
                        last_x11_cursor = qpos;
                    }
                }
            }
        }

        if cfg.jump_on_windows && tick % 55 == 0 && cats.iter().any(|c| c.idle_roaming) {
            cached_ledges = tracker.get_window_ledges();
        }

        let now = Instant::now();
        let anim_t = now.duration_since(start_time).as_secs_f32();
        if let Ok(guard) = media_state.try_lock() {
            cached_media = guard.clone();
        }
        let media_activity = cached_media.activity;
        let desired_sing = cfg.listen_music && media_activity == MediaActivity::Music;
        let desired_watch = !desired_sing && cfg.watch_video && media_activity == MediaActivity::Video;

        let snap: Vec<(usize, i32, i32, bool, bool, Instant, u32)> = cats
            .iter()
            .enumerate()
            .map(|(i, c)| {
                (
                    i,
                    c.win_x,
                    c.win_y,
                    c.idle_roaming
                        && !c.is_sleeping
                        && !c.returning_to_desk
                        && !c.dragging
                        && c.injured_ticks == 0
                        && c.bed_ticks == 0
                        && c.caring_for.is_none()
                        && !c.watching
                        && !c.singing,
                    c.pet_state != PetState::Jump && c.pet_state != PetState::Fall,
                    c.chaos_cooldown_until,
                    c.fight_ticks,
                )
            })
            .collect();

        let mut pending_fights: Vec<(usize, usize, (i32, i32))> = Vec::new();
        let mut pending_fight_ends: Vec<(usize, Option<usize>, bool)> = Vec::new();
        let mut pending_pass_cooldowns: Vec<(usize, usize)> = Vec::new();

        for i in 0..cats.len() {
            let idle_dur = now.duration_since(cats[i].last_activity);
            let is_happy = cats[i].happy_until.map(|t| now < t).unwrap_or(false);

            cats[i].land_squish *= 0.78;
            if cats[i].land_squish < 0.01 {
                cats[i].land_squish = 0.0;
            }
            cats[i].l_paw_press *= 0.72;
            if cats[i].l_paw_press < 0.01 {
                cats[i].l_paw_press = 0.0;
            }
            cats[i].r_paw_press *= 0.72;
            if cats[i].r_paw_press < 0.01 {
                cats[i].r_paw_press = 0.0;
            }

            if cats[i].play_bubble_ticks > 0 {
                cats[i].play_bubble_ticks -= 1;
            }

            // Media Mode: sit in bottom-right corner to watch video or sing with headphones
            let can_media = (desired_sing || desired_watch)
                && !cfg.cursor_play
                && !cats[i].dragging
                && cats[i].bed_ticks == 0
                && cats[i].injured_ticks == 0
                && cats[i].caring_for.is_none()
                && cats[i].fight_ticks == 0;
            if can_media {
                if !cats[i].watching && !cats[i].singing {
                    cats[i].is_sleeping = false;
                    cats[i].returning_to_desk = false;
                    cats[i].play_mode = PlayMode::None;
                    cats[i].play_target_idx = None;
                    cats[i].roam_vy = 0;
                    cats[i].current_ledge = None;
                    if !cats[i].idle_roaming {
                        cats[i].desk_pos = Some((cats[i].win_x, cats[i].win_y));
                        cats[i].idle_roaming = true;
                        cats[i].resize_if_needed(&conn, cfg.click_through);
                    }
                }
                if desired_sing && !cats[i].singing {
                    let c = &mut cats[i];
                    c.music_instrument = pick_next_music_pose(
                        &mut c.music_bag,
                        &mut c.music_last_cat,
                        &mut c.music_last_guitar,
                        &mut rng,
                    );
                    c.music_pose_until =
                        now + Duration::from_secs_f64(rng.range_f64(6.0, 10.0));
                } else if !desired_sing {
                    cats[i].music_instrument = None;
                }
                if desired_watch && !cats[i].watching {
                    cats[i].watch_start = now;
                }
                cats[i].singing = desired_sing;
                cats[i].watching = desired_watch;
                cats[i].last_activity = now;
                cats[i].is_sleeping = false;
                cats[i].current_ledge = None;
                cats[i].play_bubble_text = "";
                cats[i].play_bubble_ticks = 0;
                cats[i].media_bubble_text = if cached_media.title.is_empty() {
                    if desired_sing {
                        "LISTENING!".to_string()
                    } else {
                        "WATCHING!".to_string()
                    }
                } else if desired_sing {
                    format!("Listening {}", cached_media.title)
                } else {
                    format!("Watching {}", cached_media.title)
                };

                let music_typing = desired_sing
                    && cats[i]
                        .music_typing_until
                        .map(|t| now < t)
                        .unwrap_or(false);

                if music_typing {
                    if cats[i].idle_roaming {
                        cats[i].idle_roaming = false;
                        cats[i].resize_if_needed(&conn, cfg.click_through);
                    }
                    let spot_x = compute_row_slot_x(i, cats.len(), cats[i].w as i32, screen_w);
                    let spot_y = desk_floor_y(workarea_bottom, screen_h, cats[i].h, cats[i].scale);
                    cats[i].move_to(&conn, spot_x, spot_y);
                    cats[i].pet_state = PetState::Sit;
                    continue;
                } else if !cats[i].idle_roaming {
                    cats[i].desk_pos = Some((cats[i].win_x, cats[i].win_y));
                    cats[i].idle_roaming = true;
                    cats[i].resize_if_needed(&conn, cfg.click_through);
                }

                let spot_x = compute_row_slot_x(i, cats.len(), cats[i].w as i32, screen_w);
                let spot_y = desk_floor_y(workarea_bottom, screen_h, cats[i].h, cats[i].scale);
                let dx = spot_x - cats[i].win_x;
                let dy = spot_y - cats[i].win_y;
                let step = (cats[i].scale as i32 * 3 / 2).max(4);
                if dx.abs() <= step && dy.abs() <= step {
                    cats[i].move_to(&conn, spot_x, spot_y);
                    cats[i].pet_state = PetState::Sit;
                    if desired_sing && now >= cats[i].music_pose_until {
                        let c = &mut cats[i];
                        c.music_instrument = pick_next_music_pose(
                            &mut c.music_bag,
                            &mut c.music_last_cat,
                            &mut c.music_last_guitar,
                            &mut rng,
                        );
                        let dur = if c.music_instrument.is_none() {
                            rng.range_f64(5.0, 8.0)
                        } else {
                            rng.range_f64(6.5, 10.5)
                        };
                        c.music_pose_until = now + Duration::from_secs_f64(dur);
                    }
                } else {
                    if dx != 0 {
                        cats[i].pet_dir = if dx > 0 { 1 } else { -1 };
                    }
                    let nx = cats[i].win_x + dx.clamp(-step, step);
                    let ny = cats[i].win_y + dy.clamp(-step, step);
                    cats[i].move_to(&conn, nx, ny);
                    cats[i].pet_state = PetState::Walk;
                    cats[i].walk_phase += 0.34;
                }
                continue;
            } else if cats[i].watching || cats[i].singing {
                cats[i].watching = false;
                cats[i].singing = false;
                cats[i].music_instrument = None;
                cats[i].music_typing_until = None;
                cats[i].play_bubble_ticks = 0;
                cats[i].media_bubble_text.clear();
                cats[i].last_activity = now;
                if !cfg.always_roam && !cats[i].overflow_roam && !cfg.cursor_play && cats[i].desk_pos.is_some() {
                    let desk_x = cats[i].desk_pos.map(|p| p.0).unwrap_or(cats[i].win_x);
                    cats[i].returning_to_desk = true;
                    cats[i].current_ledge = None;
                    cats[i].pet_state = PetState::Walk;
                    cats[i].pet_dir = if desk_x >= cats[i].win_x { 1 } else { -1 };
                } else {
                    cats[i].state_until = now;
                }
            }

            // Transition from Keyboard Cat to Free Roam after 30s idle
            if !cats[i].idle_roaming
                && !is_happy
                && !cats[i].dragging
                && (cfg.always_roam
                    || cats[i].overflow_roam
                    || cfg.cursor_play
                    || idle_dur >= Duration::from_secs(IDLE_ROAM_TIMEOUT_SEC))
            {
                cats[i].desk_pos = Some((cats[i].win_x, cats[i].win_y));
                cats[i].idle_roaming = true;
                cats[i].is_sleeping = false;
                cats[i].current_ledge = None;
                cats[i].resize_if_needed(&conn, cfg.click_through);
                cats[i].pet_state = PetState::Walk;
                cats[i].pet_dir = if rng.f64() < 0.5 { -1 } else { 1 };
                cats[i].roam_vy = 0;
                cats[i].state_until = now + Duration::from_secs_f64(rng.range_f64(2.5, 5.0));
                continue;
            }

            // Fast run-back animation to desk when typing/clicking resumes
            if cats[i].returning_to_desk && !cats[i].dragging {
                if let Some((tx, ty)) = cats[i].desk_pos {
                    let dx = tx - cats[i].win_x;
                    let dy = ty - cats[i].win_y;
                    let step = (cats[i].scale as i32 * 3 / 2).max(4);
                    if dx.abs() <= step && dy.abs() <= step {
                        cats[i].returning_to_desk = false;
                        cats[i].idle_roaming = false;
                        cats[i].pet_state = PetState::Sit;
                        cats[i].land_squish = 0.7;
                        cats[i].resize_if_needed(&conn, cfg.click_through);
                        cats[i].move_to(&conn, tx, ty);
                    } else {
                        if dx != 0 {
                            cats[i].pet_dir = if dx > 0 { 1 } else { -1 };
                        }
                        let nx = cats[i].win_x + dx.clamp(-step, step);
                        let ny = cats[i].win_y + dy.clamp(-step, step);
                        cats[i].move_to(&conn, nx, ny);
                        cats[i].pet_state = PetState::Walk;
                        cats[i].walk_phase += 0.36;
                    }
                } else {
                    cats[i].returning_to_desk = false;
                    cats[i].idle_roaming = false;
                    cats[i].pet_state = PetState::Sit;
                    cats[i].resize_if_needed(&conn, cfg.click_through);
                }
                continue;
            }

            if !cats[i].idle_roaming || cats[i].dragging {
                continue;
            }

            let floor_y = desk_floor_y(workarea_bottom, screen_h, cats[i].h, cats[i].scale);

            // Tom & Jerry cartoon fight cloud jitter
            if cats[i].fight_ticks > 0 {
                cats[i].fight_ticks -= 1;
                if cats[i].fight_ticks % 10 == 0 {
                    let words = ["POW!", "BAM!", "BONK!", "WHACK!", "RUSUH!", "MEOW!"];
                    cats[i].fight_word = words[(rng.next_u64() as usize) % words.len()];
                }
                let jx = rng.range_i32(-5, 5);
                let jy = rng.range_i32(-4, 4);
                let fx = (cats[i].fight_center.0 + jx).clamp(0, (screen_w - cats[i].w as i32).max(0));
                let fy = (cats[i].fight_center.1 + jy).clamp(0, floor_y);
                cats[i].move_to(&conn, fx, fy);
                if cats[i].fight_ticks == 0 {
                    let opp = cats[i].fight_opponent.take();
                    let was_loser = cats[i].fight_loser;
                    cats[i].fight_loser = false;
                    pending_fight_ends.push((i, opp, was_loser));
                }
                continue;
            }

            // Bed-rest care state (stays right where the cat last fought)
            if cats[i].bed_ticks > 0 {
                cats[i].bed_ticks -= 1;
                cats[i].pet_state = PetState::Sit;
                if cats[i].bed_ticks == 0 {
                    cats[i].happy_until = Some(now + Duration::from_millis(1200));
                    cats[i].play_bubble_text = if rng.f64() < 0.5 { "SEHAT!" } else { "HEALED!" };
                    cats[i].play_bubble_ticks = 50;
                    cats[i].state_until = now + Duration::from_secs(2);
                }
                continue;
            }

            // Injured state after a fight (wincing with bandage & dizzy stars)
            if cats[i].injured_ticks > 0 {
                cats[i].injured_ticks -= 1;
                if cats[i].pet_state == PetState::Jump {
                    cats[i].jump_step += 1;
                    let t = (cats[i].jump_step as f64 / cats[i].jump_total_steps as f64).min(1.0);
                    let dx = (cats[i].jump_target.0 - cats[i].jump_start.0) as f64;
                    let dy = (cats[i].jump_target.1 - cats[i].jump_start.1) as f64;
                    let nx = cats[i].jump_start.0 + (dx * t) as i32;
                    let ny = cats[i].jump_start.1 + (dy * t - 28.0 * 4.0 * t * (1.0 - t)) as i32;
                    cats[i].move_to(&conn, nx, ny);
                    if t >= 1.0 {
                        let tgt = cats[i].jump_target;
                        cats[i].move_to(&conn, tgt.0, tgt.1);
                        cats[i].pet_state = PetState::Sit;
                    }
                } else {
                    cats[i].pet_state = PetState::Sit;
                }
                if cats[i].injured_ticks == 0 {
                    cats[i].state_until = now + Duration::from_secs(2);
                }
                continue;
            }

            // Caretaker state: walk beside the bed & comfort the injured cat
            if let Some(patient_idx) = cats[i].caring_for {
                if patient_idx >= cats.len() || cats[patient_idx].bed_ticks == 0 {
                    cats[i].caring_for = None;
                    cats[i].happy_until = Some(now + Duration::from_millis(1000));
                    cats[i].play_bubble_text = "YAY!";
                    cats[i].play_bubble_ticks = 40;
                    cats[i].state_until = now + Duration::from_secs(2);
                } else {
                    let px = cats[patient_idx].win_x;
                    let py = cats[patient_idx].win_y;
                    let pw = cats[patient_idx].w as i32;
                    let side_x = if px + pw + 16 + cats[i].w as i32 <= screen_w {
                        px + pw - 8
                    } else {
                        (px - cats[i].w as i32 + 8).max(0)
                    };
                    let dx = side_x - cats[i].win_x;
                    let dy = py - cats[i].win_y;
                    let step = ((cats[i].scale as i32 + 2) / 2).max(3);
                    if dx.abs() <= step && dy.abs() <= step {
                        cats[i].move_to(&conn, side_x, py);
                        cats[i].pet_state = PetState::Sit;
                        cats[i].pet_dir = if px >= cats[i].win_x { 1 } else { -1 };
                        if tick % 64 == 0 {
                            let words = ["GET WELL!", "SORRY!", "CARE!", "OBAT!"];
                            cats[i].play_bubble_text =
                                words[(rng.next_u64() as usize) % words.len()];
                            cats[i].play_bubble_ticks = 46;
                            cats[i].happy_until = Some(now + Duration::from_millis(900));
                        }
                    } else {
                        cats[i].pet_state = PetState::Walk;
                        cats[i].walk_phase += 0.30;
                        if dx != 0 {
                            cats[i].pet_dir = if dx > 0 { 1 } else { -1 };
                        }
                        let nx = cats[i].win_x + dx.clamp(-step, step);
                        let ny = cats[i].win_y + dy.clamp(-step, step);
                        cats[i].move_to(&conn, nx, ny);
                    }
                    continue;
                }
            }

            // Cursor Play mode: chase pointer in 2D across the screen
            if cfg.cursor_play && cats[i].pet_state != PetState::Jump && cats[i].pet_state != PetState::Fall {
                cats[i].is_sleeping = false;
                cats[i].current_ledge = None;
                cats[i].play_mode = PlayMode::Cursor;
                let target_x = (tracked_cursor.0 - (cats[i].w as i32) / 2)
                    .clamp(0, (screen_w - cats[i].w as i32).max(0));
                let target_y = (tracked_cursor.1 - (cats[i].h as i32) / 2).clamp(0, floor_y);
                let dx = target_x - cats[i].win_x;
                let dy = target_y - cats[i].win_y;
                let dist2 = dx * dx + dy * dy;
                if dist2 <= 22 * 22 {
                    cats[i].pet_state = PetState::Sit;
                    if now >= cats[i].cursor_catch_until {
                        cats[i].cursor_catch_until = now + Duration::from_millis(1200);
                        let words = ["GOTCHA!", "POUNCE!", "BAP!", "TAG!"];
                        cats[i].play_bubble_text = words[(rng.next_u64() as usize) % words.len()];
                        cats[i].play_bubble_ticks = 36;
                    }
                } else {
                    cats[i].pet_state = PetState::Walk;
                    cats[i].walk_phase += 0.36;
                    if dx != 0 {
                        cats[i].pet_dir = if dx > 0 { 1 } else { -1 };
                    }
                    let dist = (dist2 as f64).sqrt();
                    let speed = ((cats[i].scale as f64) * 1.1).max(3.0);
                    let step_x = ((dx as f64 / dist) * speed).round() as i32;
                    let step_y = ((dy as f64 / dist) * speed).round() as i32;
                    let nx = (cats[i].win_x + step_x).clamp(0, (screen_w - cats[i].w as i32).max(0));
                    let ny = (cats[i].win_y + step_y).clamp(0, floor_y);
                    cats[i].move_to(&conn, nx, ny);
                }
                continue;
            }

            // Verify current ledge still exists (within tolerance)
            if let Some(ledge) = cats[i].current_ledge {
                if cats[i].pet_state != PetState::Jump && cats[i].pet_state != PetState::Fall {
                    let matched = cached_ledges.iter().copied().find(|l| {
                        (l.x - ledge.x).abs() <= 20
                            && (l.y - ledge.y).abs() <= 20
                            && (l.w - ledge.w).abs() <= 20
                    });
                    if !cfg.jump_on_windows || (!cached_ledges.is_empty() && matched.is_none()) {
                        cats[i].current_ledge = None;
                        cats[i].pet_state = PetState::Fall;
                        cats[i].fall_vy = 1.0;
                    } else if let Some(m) = matched {
                        cats[i].current_ledge = Some(m);
                    }
                }
            }

            match cats[i].pet_state {
                PetState::Jump => {
                    cats[i].jump_step += 1;
                    let t = (cats[i].jump_step as f64 / cats[i].jump_total_steps as f64).min(1.0);
                    let dx = (cats[i].jump_target.0 - cats[i].jump_start.0) as f64;
                    let dy = (cats[i].jump_target.1 - cats[i].jump_start.1) as f64;
                    let arc = ((dy.abs() as i32) / 2 + 48).clamp(48, 140) as f64;
                    let nx = cats[i].jump_start.0 + (dx * t) as i32;
                    let ny = cats[i].jump_start.1 + (dy * t - arc * 4.0 * t * (1.0 - t)) as i32;
                    cats[i].move_to(&conn, nx, ny);
                    if t >= 1.0 {
                        let target = cats[i].jump_target;
                        let target_ledge = cats[i].jump_target_ledge;
                        cats[i].move_to(&conn, target.0, target.1);
                        cats[i].current_ledge = target_ledge;
                        cats[i].pet_state = PetState::Sit;
                        cats[i].land_squish = 1.0;
                        cats[i].state_until = now + Duration::from_secs_f64(rng.range_f64(2.0, 4.0));
                    }
                }
                PetState::Fall => {
                    cats[i].fall_vy = (cats[i].fall_vy + 0.55).min(11.0);
                    let new_y = cats[i].win_y + cats[i].fall_vy as i32;
                    let mut landed = false;
                    if cfg.jump_on_windows {
                        let cx = cats[i].win_x + (cats[i].w as i32) / 2;
                        let mut sorted = cached_ledges.clone();
                        sorted.sort_by_key(|l| l.y);
                        for l in sorted {
                            let ledge_top = l.y - cats[i].h as i32 + 8;
                            if cx >= l.x
                                && cx <= l.x + l.w
                                && cats[i].win_y <= ledge_top
                                && ledge_top <= new_y
                            {
                                let wx = cats[i].win_x;
                                cats[i].move_to(&conn, wx, ledge_top);
                                cats[i].current_ledge = Some(l);
                                landed = true;
                                break;
                            }
                        }
                    }
                    if !landed && new_y >= floor_y {
                        let wx = cats[i].win_x;
                        cats[i].move_to(&conn, wx, floor_y);
                        cats[i].current_ledge = None;
                        landed = true;
                    }
                    if landed {
                        cats[i].fall_vy = 0.0;
                        cats[i].pet_state = PetState::Sit;
                        cats[i].land_squish = 1.0;
                        cats[i].state_until = now + Duration::from_secs_f64(rng.range_f64(2.0, 4.0));
                    } else {
                        let wx = cats[i].win_x;
                        cats[i].move_to(&conn, wx, new_y);
                    }
                }
                _ if !is_happy => {
                    // Multi-cat Tom & Jerry fight cloud collision (occasional, not every pass)
                    if !cats[i].is_sleeping
                        && cats[i].injured_ticks == 0
                        && cats[i].bed_ticks == 0
                        && cats[i].caring_for.is_none()
                        && now >= cats[i].chaos_cooldown_until
                    {
                        for &(j, ox, oy, o_roam, o_ground, o_cd, o_fight) in &snap {
                            if j <= i || !o_roam || !o_ground || o_fight > 0 || now < o_cd {
                                continue;
                            }
                            if (ox - cats[i].win_x).abs() < 85 && (oy - cats[i].win_y).abs() < 60 {
                                if rng.f64() < 0.38 {
                                    let mid = ((cats[i].win_x + ox) / 2, (cats[i].win_y + oy) / 2);
                                    pending_fights.push((i, j, mid));
                                } else {
                                    pending_pass_cooldowns.push((i, j));
                                }
                                break;
                            }
                        }
                    }

                    if !cfg.always_roam && idle_dur >= Duration::from_secs(IDLE_SLEEP_TIMEOUT_SEC) {
                        if !cats[i].is_sleeping {
                            cats[i].is_sleeping = true;
                            cats[i].play_mode = PlayMode::None;
                            cats[i].play_target_idx = None;
                            cats[i].pet_state = PetState::Sleep;
                        }
                    } else if now >= cats[i].state_until {
                        cats[i].play_mode = PlayMode::None;
                        cats[i].play_target_idx = None;
                        cats[i].roam_vy = 0;

                        let roaming_others: Vec<usize> = snap
                            .iter()
                            .filter(|&&(j, _, _, o_roam, _, _, o_fight)| {
                                j != i && o_roam && o_fight == 0
                            })
                            .map(|&(j, _, _, _, _, _, _)| j)
                            .collect();
                        let roll = rng.f64();

                        if !roaming_others.is_empty() && roll < 0.28 {
                            let target_idx =
                                roaming_others[(rng.next_u64() as usize) % roaming_others.len()];
                            let tx = snap[target_idx].1;
                            cats[i].play_mode = PlayMode::Chase;
                            cats[i].play_target_idx = Some(target_idx);
                            cats[i].pet_state = PetState::Walk;
                            cats[i].pet_dir = if tx >= cats[i].win_x { 1 } else { -1 };
                            cats[i].state_until =
                                now + Duration::from_secs_f64(rng.range_f64(2.8, 4.8));
                            cats[i].play_bubble_text = if rng.f64() < 0.5 { "KEJAR!" } else { "TAG!" };
                            cats[i].play_bubble_ticks = 50;
                        } else if roll < 0.54 {
                            cached_ledges = tracker.get_window_ledges();
                            if !cats[i].start_roam_jump(
                                &cached_ledges,
                                screen_w,
                                screen_h,
                                floor_y,
                                cfg.jump_on_windows,
                                &mut rng,
                            ) {
                                cats[i].pet_state = PetState::Walk;
                                cats[i].pet_dir = if rng.f64() < 0.5 { -1 } else { 1 };
                                cats[i].state_until =
                                    now + Duration::from_secs_f64(rng.range_f64(2.0, 4.0));
                            }
                        } else if roll < 0.68 {
                            cats[i].play_mode = PlayMode::Run;
                            cats[i].pet_state = PetState::Walk;
                            cats[i].pet_dir = if rng.f64() < 0.5 { -1 } else { 1 };
                            if cats[i].current_ledge.is_none() {
                                cats[i].roam_vy = [-1, 0, 1][(rng.next_u64() as usize) % 3];
                            }
                            cats[i].state_until =
                                now + Duration::from_secs_f64(rng.range_f64(2.2, 4.0));
                            cats[i].play_bubble_text = if rng.f64() < 0.5 { "RUN!" } else { "DASH!" };
                            cats[i].play_bubble_ticks = 36;
                        } else if roll < 0.80 {
                            cats[i].play_mode = PlayMode::Zoomies;
                            cats[i].pet_state = PetState::Walk;
                            cats[i].pet_dir = if rng.f64() < 0.5 { -1 } else { 1 };
                            if cats[i].current_ledge.is_none() {
                                cats[i].roam_vy = [-2, 0, 2][(rng.next_u64() as usize) % 3];
                            }
                            cats[i].state_until =
                                now + Duration::from_secs_f64(rng.range_f64(1.8, 3.2));
                            cats[i].play_bubble_text =
                                if rng.f64() < 0.5 { "ZOOMIES!" } else { "NYOOM!" };
                            cats[i].play_bubble_ticks = 46;
                        } else if roll < 0.89 {
                            let hop_dx =
                                (if rng.f64() < 0.5 { -1 } else { 1 }) * rng.range_i32(60, 120);
                            cats[i].start_mini_hop(hop_dx, screen_w, floor_y);
                            cats[i].play_bubble_text = if rng.f64() < 0.5 { "HOP!" } else { "POUNCE!" };
                            cats[i].play_bubble_ticks = 40;
                        } else if roll < 0.95 {
                            cats[i].happy_until =
                                Some(now + Duration::from_millis(HAPPY_DURATION_MS));
                            cats[i].pet_state = PetState::Sit;
                            cats[i].state_until =
                                now + Duration::from_secs_f64(rng.range_f64(1.5, 2.5));
                        } else {
                            cats[i].pet_state = if cats[i].pet_state == PetState::Walk {
                                PetState::Sit
                            } else {
                                PetState::Walk
                            };
                            cats[i].pet_dir = if rng.f64() < 0.5 { -1 } else { 1 };
                            cats[i].state_until =
                                now + Duration::from_secs_f64(rng.range_f64(2.0, 4.5));
                        }
                    }

                    if cats[i].pet_state == PetState::Walk {
                        let (min_x, max_x) = if let Some(ledge) = cats[i].current_ledge {
                            (ledge.x, ledge.x.max(ledge.x + ledge.w - cats[i].w as i32))
                        } else {
                            (0, (screen_w - cats[i].w as i32).max(0))
                        };

                        let mut dy_step = if cats[i].current_ledge.is_none() {
                            cats[i].roam_vy
                        } else {
                            0
                        };

                        if let Some(t_idx) = cats[i].play_target_idx {
                            if t_idx < snap.len() && snap[t_idx].3 {
                                let tx = snap[t_idx].1;
                                let ty = snap[t_idx].2;
                                match cats[i].play_mode {
                                    PlayMode::Chase => {
                                        if tx > cats[i].win_x + 10 {
                                            cats[i].pet_dir = 1;
                                        } else if tx < cats[i].win_x - 10 {
                                            cats[i].pet_dir = -1;
                                        }
                                        if cats[i].current_ledge.is_none() {
                                            if ty > cats[i].win_y + 10 {
                                                dy_step = 2;
                                            } else if ty < cats[i].win_y - 10 {
                                                dy_step = -2;
                                            }
                                        }
                                    }
                                    PlayMode::Flee => {
                                        cats[i].pet_dir = if tx >= cats[i].win_x { -1 } else { 1 };
                                        if cats[i].current_ledge.is_none() {
                                            dy_step = if ty >= cats[i].win_y { -2 } else { 2 };
                                        }
                                    }
                                    _ => {}
                                }
                            } else {
                                cats[i].play_mode = PlayMode::None;
                                cats[i].play_target_idx = None;
                            }
                        }

                        let step = match cats[i].play_mode {
                            PlayMode::Zoomies | PlayMode::Flee | PlayMode::Cursor => {
                                (cats[i].scale as i32).max(4)
                            }
                            PlayMode::Run | PlayMode::Chase => ((cats[i].scale as i32 + 2) / 2).max(3),
                            PlayMode::None => ((cats[i].scale as i32) / 2).max(2),
                        };
                        let phase_inc = match cats[i].play_mode {
                            PlayMode::Zoomies | PlayMode::Flee | PlayMode::Cursor => 0.38,
                            PlayMode::Run | PlayMode::Chase => 0.32,
                            PlayMode::None => 0.26,
                        };
                        cats[i].walk_phase += phase_inc;
                        let mut new_x = cats[i].win_x + cats[i].pet_dir * step;
                        if new_x <= min_x {
                            new_x = min_x;
                            cats[i].pet_dir = 1;
                        } else if new_x >= max_x {
                            new_x = max_x;
                            cats[i].pet_dir = -1;
                        }

                        let new_y = if cats[i].current_ledge.is_none() && dy_step != 0 {
                            let min_y = 60.min(floor_y);
                            let mut ny = cats[i].win_y + dy_step;
                            if ny <= min_y {
                                ny = min_y;
                                cats[i].roam_vy = cats[i].roam_vy.abs();
                            } else if ny >= floor_y {
                                ny = floor_y;
                                cats[i].roam_vy = -cats[i].roam_vy.abs();
                            }
                            ny
                        } else {
                            cats[i].win_y
                        };
                        cats[i].move_to(&conn, new_x, new_y);
                    }
                }
                _ => {}
            }
        }

        // Peaceful pass cooldown when collision did not trigger a fight
        for (a, b) in pending_pass_cooldowns {
            let cd = now + Duration::from_secs(5);
            if a < cats.len() {
                cats[a].chaos_cooldown_until = cd;
            }
            if b < cats.len() {
                cats[b].chaos_cooldown_until = cd;
            }
        }

        // Start Tom & Jerry cartoon fight clouds for collided pairs
        for (a, b, mid) in pending_fights {
            if a < cats.len()
                && b < cats.len()
                && cats[a].fight_ticks == 0
                && cats[b].fight_ticks == 0
            {
                let floor_y = desk_floor_y(workarea_bottom, screen_h, cats[a].h, cats[a].scale);
                let max_x = (screen_w - cats[a].w as i32).max(0);
                let cx = mid.0.clamp(0, max_x);
                let cy = mid.1.clamp(0, floor_y);
                let half_sep = ((cats[a].w as i32) / 10).max(10);
                let words = ["POW!", "BAM!", "BONK!", "WHACK!", "RUSUH!"];
                let w = words[(rng.next_u64() as usize) % words.len()];
                let a_loses = rng.f64() < 0.5;

                cats[a].fight_ticks = 58;
                cats[a].fight_center = ((cx - half_sep).clamp(0, max_x), cy);
                cats[a].pet_dir = 1;
                cats[a].fight_word = w;
                cats[a].fight_opponent = Some(b);
                cats[a].fight_loser = a_loses;
                cats[a].current_ledge = None;
                cats[a].play_bubble_ticks = 0;

                cats[b].fight_ticks = 58;
                cats[b].fight_center = ((cx + half_sep).clamp(0, max_x), cy);
                cats[b].pet_dir = -1;
                cats[b].fight_word = w;
                cats[b].fight_opponent = Some(a);
                cats[b].fight_loser = !a_loses;
                cats[b].current_ledge = None;
                cats[b].play_bubble_ticks = 0;
            }
        }

        // Handle fight aftermath: loser gets injured (or bed-rest care if fought too often)
        for (idx, opp_opt, was_loser) in pending_fight_ends {
            if idx >= cats.len() {
                continue;
            }
            let floor_y = desk_floor_y(workarea_bottom, screen_h, cats[idx].h, cats[idx].scale);
            let cd = now + Duration::from_secs_f64(rng.range_f64(18.0, 30.0));
            cats[idx].chaos_cooldown_until = cd;

            if was_loser {
                cats[idx].fight_count += 1;
                if cats[idx].fight_count >= 2 {
                    // Too many fights -> rest in bed while the other cat takes care of them
                    cats[idx].fight_count = 0;
                    cats[idx].bed_ticks = 320;
                    cats[idx].injured_ticks = 0;
                    cats[idx].play_mode = PlayMode::None;
                    cats[idx].play_target_idx = None;
                    cats[idx].pet_state = PetState::Sit;
                    cats[idx].pet_dir = 1;
                    cats[idx].play_bubble_text = if rng.f64() < 0.5 { "REST..." } else { "SICK..." };
                    cats[idx].play_bubble_ticks = 75;
                    let (fx, fy) = cats[idx].fight_center;
                    let bx = fx.clamp(0, (screen_w - cats[idx].w as i32).max(0));
                    let by = fy.clamp(0, floor_y);
                    cats[idx].move_to(&conn, bx, by);

                    if let Some(caretaker) = opp_opt {
                        if caretaker < cats.len() && caretaker != idx {
                            cats[caretaker].caring_for = Some(idx);
                            cats[caretaker].play_mode = PlayMode::None;
                            cats[caretaker].play_bubble_text = "CARE!";
                            cats[caretaker].play_bubble_ticks = 54;
                            cats[caretaker].chaos_cooldown_until = cd;
                        }
                    }
                } else {
                    // Injured after fight: hop back slightly & wince with bandage + dizzy stars
                    let dir = if let Some(o) = opp_opt {
                        if o < cats.len() && idx < o { -1 } else { 1 }
                    } else {
                        -1
                    };
                    cats[idx].start_mini_hop(dir * 55, screen_w, floor_y);
                    cats[idx].injured_ticks = 170;
                    cats[idx].play_mode = PlayMode::None;
                    cats[idx].play_target_idx = None;
                    let hurt_words = ["OUCH!", "ADUH!", "OWW!"];
                    cats[idx].play_bubble_text =
                        hurt_words[(rng.next_u64() as usize) % hurt_words.len()];
                    cats[idx].play_bubble_ticks = 72;
                }
            } else if cats[idx].caring_for.is_none() {
                let dir = if let Some(o) = opp_opt {
                    if o < cats.len() && idx < o { -1 } else { 1 }
                } else {
                    1
                };
                let bounce = rng.range_i32(85, 145);
                cats[idx].start_mini_hop(dir * bounce, screen_w, floor_y);
                cats[idx].play_bubble_text = if rng.f64() < 0.5 { "HEH!" } else { "POUNCE!" };
                cats[idx].play_bubble_ticks = 46;
                cats[idx].play_mode = PlayMode::Zoomies;
                cats[idx].play_target_idx = None;
                cats[idx].state_until = now + Duration::from_secs_f64(rng.range_f64(2.5, 4.5));
            }
        }

        // Render each cat window
        for c in &mut cats {
            let is_happy = c.happy_until.map(|t| now < t).unwrap_or(false);
            let _is_tapping = c.tap_until.map(|t| now < t).unwrap_or(false);
            let t = anim_t + c.anim_offset;
            let beat = t * 5.2;
            let s = c.scale as usize;
            let bw = c.w as usize;
            let bh = c.h as usize;
            let need = bw * bh * 4;
            if c.bgra.len() != need {
                c.bgra.resize(need, 0);
            }
            c.bgra.fill(0);

            if c.fight_ticks > 0 {
                draw_mochi_pet(
                    &mut c.bgra,
                    bw,
                    bh,
                    c.scale,
                    OVERLAY_RESERVE_PX,
                    &c.cat_id,
                    PetPose::Fight { t },
                    c.pet_dir < 0,
                );
                draw_fight_badge(&mut c.bgra, bw, bh, tick / 2, c.fight_word);
            } else if c.bed_ticks > 0 {
                draw_mochi_pet(
                    &mut c.bgra,
                    bw,
                    bh,
                    c.scale,
                    OVERLAY_RESERVE_PX,
                    &c.cat_id,
                    PetPose::BedRest { t },
                    false,
                );
                let cross_y = 8.5 + (t * 3.5).sin() * 2.5;
                let cross_s = (s as f32 - 1.0).max(1.5);
                draw_mochi_med_cross(&mut c.bgra, bw, bh, (20 * s) as f32, cross_y, cross_s);
            } else if c.injured_ticks > 0 {
                let flip = c.pet_dir < 0;
                let pose = if c.pet_state == PetState::Jump {
                    let progress = (c.jump_step as f32 / c.jump_total_steps.max(1) as f32).clamp(0.0, 1.0);
                    PetPose::Jump { progress }
                } else {
                    PetPose::Injured { t }
                };
                draw_mochi_pet(
                    &mut c.bgra,
                    bw,
                    bh,
                    c.scale,
                    OVERLAY_RESERVE_PX,
                    &c.cat_id,
                    pose,
                    flip,
                );
                draw_mochi_dizzy_stars(
                    &mut c.bgra,
                    bw,
                    bh,
                    16.0,
                    (OVERLAY_RESERVE_PX as f32 / s as f32) + 2.2,
                    s as f32,
                    t,
                );
            } else if !c.idle_roaming {
                let expr = if is_happy {
                    HeadExpr::Happy
                } else if c.is_sleeping {
                    HeadExpr::Sleep
                } else if (t % 3.2) < 0.16 {
                    HeadExpr::Blink
                } else {
                    HeadExpr::Sparkle
                };
                let (lt, rt) = if c.is_sleeping {
                    let wave = (t * 3.2).sin();
                    (wave.max(0.0) * 0.7, (-wave).max(0.0) * 0.7)
                } else {
                    (c.l_paw_press, c.r_paw_press)
                };
                draw_mochi_keyboard_cat(
                    &mut c.bgra,
                    bw,
                    bh,
                    c.scale,
                    OVERLAY_RESERVE_PX,
                    &c.cat_id,
                    expr,
                    t,
                    lt,
                    rt,
                    c.singing,
                );
            } else {
                let flip = c.pet_dir < 0 && !((c.watching || c.singing) && c.pet_state == PetState::Sit);
                let pose = match c.pet_state {
                    _ if (c.watching || c.singing) && c.pet_state == PetState::Walk => {
                        PetPose::Walk {
                            phase: c.walk_phase,
                            speed: 1.0,
                        }
                    }
                    _ if c.singing => match c.music_instrument {
                        Some(g @ 0..=2) => PetPose::SingGuitar(g, beat),
                        Some(3) => PetPose::SingDj(beat),
                        Some(4) => PetPose::SingSynth(beat),
                        Some(5) => PetPose::SingDrum(beat),
                        _ => PetPose::SingDance { beat },
                    },
                    _ if c.watching => {
                        let cycle = (now.duration_since(c.watch_start).as_secs_f32() / 2.8).fract();
                        PetPose::WatchPopcorn { cycle, t }
                    }
                    PetState::Jump => {
                        let progress = (c.jump_step as f32 / c.jump_total_steps.max(1) as f32).clamp(0.0, 1.0);
                        PetPose::Jump { progress }
                    }
                    PetState::Fall => PetPose::Jump { progress: 0.8 },
                    _ if is_happy => PetPose::Sit {
                        t,
                        squish: c.land_squish,
                        blink: false,
                        happy: true,
                    },
                    PetState::Sleep => PetPose::Sleep { t },
                    PetState::Walk => {
                        let walk_speed = match c.play_mode {
                            PlayMode::Zoomies | PlayMode::Flee | PlayMode::Cursor => 1.25,
                            PlayMode::Run | PlayMode::Chase => 1.1,
                            _ => 0.9,
                        };
                        PetPose::Walk {
                            phase: c.walk_phase,
                            speed: walk_speed,
                        }
                    }
                    PetState::Sit => PetPose::Sit {
                        t,
                        squish: c.land_squish,
                        blink: (t % 3.2) < 0.16,
                        happy: false,
                    },
                };
                draw_mochi_pet(
                    &mut c.bgra,
                    bw,
                    bh,
                    c.scale,
                    OVERLAY_RESERVE_PX,
                    &c.cat_id,
                    pose,
                    flip,
                );
            }

            if c.singing && c.fight_ticks == 0 && (!c.idle_roaming || c.pet_state == PetState::Sit) {
                let sf = s as f32;
                let max_rise = 5.5;
                let base_y = (OVERLAY_RESERVE_PX as f32 / sf) + 4.5;
                let p1 = (t * 1.15).fract() * max_rise;
                let p2 = (t * 1.15 + 0.5).fract() * max_rise;
                draw_mochi_notes(&mut c.bgra, bw, bh, 1.5, 23.0, base_y - p1, base_y - p2, sf);
            }

            if c.fight_ticks == 0 {
                if let Some(until) = c.happy_until {
                    if now < until {
                        let rem_ms = until.saturating_duration_since(now).as_millis() as i32;
                        let elapsed_ratio = (HAPPY_DURATION_MS as i32 - rem_ms).max(0) as f32
                            / HAPPY_DURATION_MS as f32;
                        let hy = (OVERLAY_RESERVE_PX as f32 - elapsed_ratio * 20.0).max(2.0);
                        let hx = (bw as f32 * 0.5) + 8.0;
                        let hs = (s as f32 * 0.65).max(1.5);
                        draw_mochi_heart(&mut c.bgra, bw, bh, hx, hy, hs);
                    }
                }

                if c.is_sleeping {
                    let zs = (s as f32 * 0.65).max(1.5);
                    let z_base = OVERLAY_RESERVE_PX.saturating_sub(30) as f32;
                    let zy = z_base + 3.0 + (t * 2.2).sin() * 3.0;
                    let zx = (bw as f32 - 12.0 * zs - 8.0).max(2.0);
                    draw_mochi_zzz(&mut c.bgra, bw, bh, zx, zy, zs);
                }

                if cfg.show_counter
                    && !c.idle_roaming
                    && !(!c.media_bubble_text.is_empty() && (c.watching || c.singing))
                {
                    let txt = c.tap_count.to_string();
                    draw_badge(
                        &mut c.bgra,
                        bw,
                        bh,
                        6,
                        (OVERLAY_RESERVE_PX as i32 - 18).max(4),
                        &txt,
                        (43, 33, 30, 210),
                        (242, 140, 56, 255),
                        (255, 251, 245),
                        1,
                    );
                }

                if !c.media_bubble_text.is_empty() && (c.watching || c.singing) {
                    let lines = wrap_text_for_width(&c.media_bubble_text, bw as i32 - 4, 5, 1);
                    let tw = wrapped_badge_width(&lines, 1);
                    let th = wrapped_badge_height(&lines, 1);
                    let bx = ((bw as i32 - tw) / 2).max(2);
                    let by = (OVERLAY_RESERVE_PX as i32 - th - 2)
                        .clamp(2, (OVERLAY_RESERVE_PX as i32 - 15).max(2));
                    let border = if c.singing {
                        (255, 133, 161, 255)
                    } else {
                        (255, 200, 87, 255)
                    };
                    draw_wrapped_badge(
                        &mut c.bgra,
                        bw,
                        bh,
                        bx,
                        by,
                        &lines,
                        (48, 36, 28, 225),
                        border,
                        (255, 251, 240),
                        1,
                    );
                } else if c.play_bubble_ticks > 0 && !c.play_bubble_text.is_empty() {
                    let tw = badge_width(c.play_bubble_text, 1);
                    let bx = ((bw as i32 - tw) / 2).max(2);
                    draw_badge(
                        &mut c.bgra,
                        bw,
                        bh,
                        bx,
                        (OVERLAY_RESERVE_PX as i32 - 18).max(4),
                        c.play_bubble_text,
                        (48, 36, 28, 225),
                        (255, 200, 87, 255),
                        (255, 251, 240),
                        1,
                    );
                }
            }

            // Smooth hover see-through fade when Click-Through mode is ON
            let hovered = cfg.click_through
                && tracked_cursor.0 >= c.win_x - 20
                && tracked_cursor.0 <= c.win_x + c.w as i32 + 20
                && tracked_cursor.1 >= c.win_y - 12
                && tracked_cursor.1 <= c.win_y + c.h as i32 + 48;
            let target_alpha: u16 = if hovered { 80 } else { 255 };
            if c.hover_alpha > target_alpha {
                c.hover_alpha = c.hover_alpha.saturating_sub(20).max(target_alpha);
            } else if c.hover_alpha < target_alpha {
                c.hover_alpha = (c.hover_alpha + 20).min(target_alpha);
            }
            if c.hover_alpha < 255 {
                let alpha = c.hover_alpha;
                for px in c.bgra.chunks_exact_mut(4) {
                    px[0] = ((px[0] as u16 * alpha) / 255) as u8;
                    px[1] = ((px[1] as u16 * alpha) / 255) as u8;
                    px[2] = ((px[2] as u16 * alpha) / 255) as u8;
                    px[3] = ((px[3] as u16 * alpha) / 255) as u8;
                }
            }

            let _ = conn.put_image(
                ImageFormat::Z_PIXMAP,
                c.win,
                c.gc,
                c.w,
                c.h,
                0,
                0,
                0,
                depth,
                &c.bgra,
            );
        }
        let _ = conn.flush();

        tick = tick.wrapping_add(1);
        thread::sleep(Duration::from_millis(33));
    }
}

fn parse_hex_color(s: &str) -> Option<(u8, u8, u8)> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

fn parse_xid(s: &str) -> Option<Window> {
    let trimmed = s.trim();
    if let Some(hex) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        trimmed.parse::<u32>().ok()
    }
}

struct SsCat {
    cat_id: String,
    x: f32,
    y: f32,
    prev_rect: (i32, i32, i32, i32),
    dir: i32,
    mode: u8, // 0=walk, 1=sit, 2=kb, 3=jump, 4=sleep, 5=popcorn, 6..12=music, 13=fight, 14=injured, 15=bed
    state_ticks: i32,
    walk_phase: f32,
    anim_offset: f32,
    heart_ticks: i32,
    jump_start_x: f32,
    jump_target_x: f32,
    jump_step: i32,
    jump_total: i32,
    fight_ticks: i32,
    fight_center: (f32, f32),
    fight_word: &'static str,
    fight_opp: Option<usize>,
    fight_loser: bool,
    fight_count: u32,
    fight_cooldown: i32,
    injured_ticks: i32,
    bed_ticks: i32,
    caring_for: Option<usize>,
    bubble_text: &'static str,
    bubble_ticks: i32,
    bubble_colors: ((u8, u8, u8, u8), (u8, u8, u8, u8)),
    music_idx: usize,
}

fn blit_rect_strips(
    conn: &impl Connection,
    win: Window,
    gc: Gcontext,
    depth: u8,
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    bgra: &[u8],
) {
    if w == 0 || h == 0 {
        return;
    }
    let max_rows = (200_000 / (w * 4).max(1)).clamp(1, h);
    let mut row = 0usize;
    while row < h {
        let chunk_h = max_rows.min(h - row);
        let start = row * w * 4;
        let end = (row + chunk_h) * w * 4;
        let _ = conn.put_image(
            ImageFormat::Z_PIXMAP,
            win,
            gc,
            w as u16,
            chunk_h as u16,
            x as i16,
            (y + row as i32) as i16,
            0,
            depth,
            &bgra[start..end],
        );
        row += chunk_h;
    }
}

/// Run Mochi Desk Cat in X11 lockscreen/screensaver mode:
/// - Embedded inside `xscreensaver`, `xfce4-screensaver`, or `mate-screensaver` via `-window-id` / `XSCREENSAVER_WINDOW`.
/// - Standalone fullscreen for Wayland pre-lock (`hypridle`, `swayidle`, GNOME).
fn run_screensaver(cat_ids: Vec<String>, scale: u16, bg_rgb: (u8, u8, u8), embed_win: Option<Window>) {
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        eprintln!("mochi-desk-cat: cannot connect to X11 display for screensaver mode");
        return;
    };
    let screen = &conn.setup().roots[screen_num];
    let depth = screen.root_depth;
    let bg_pixel = ((bg_rgb.0 as u32) << 16) | ((bg_rgb.1 as u32) << 8) | (bg_rgb.2 as u32);

    let (win, mut win_w, mut win_h, standalone) = if let Some(ewin) = embed_win {
        let (w, h) = conn
            .get_geometry(ewin)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|g| (g.width as i32, g.height as i32))
            .unwrap_or((screen.width_in_pixels as i32, screen.height_in_pixels as i32));
        let _ = conn.change_window_attributes(
            ewin,
            &ChangeWindowAttributesAux::new()
                .background_pixel(bg_pixel)
                .event_mask(EventMask::STRUCTURE_NOTIFY | EventMask::EXPOSURE),
        );
        let _ = conn.clear_area(false, ewin, 0, 0, w as u16, h as u16);
        (ewin, w.max(128), h.max(128), false)
    } else {
        let sw = screen.width_in_pixels;
        let sh = screen.height_in_pixels;
        let Ok(wid) = conn.generate_id() else {
            return;
        };
        let values = CreateWindowAux::new()
            .background_pixel(bg_pixel)
            .border_pixel(0)
            .override_redirect(1)
            .event_mask(
                EventMask::KEY_PRESS
                    | EventMask::BUTTON_PRESS
                    | EventMask::POINTER_MOTION
                    | EventMask::STRUCTURE_NOTIFY
                    | EventMask::EXPOSURE,
            );
        if conn
            .create_window(
                x11rb::COPY_DEPTH_FROM_PARENT,
                wid,
                screen.root,
                0,
                0,
                sw,
                sh,
                0,
                WindowClass::INPUT_OUTPUT,
                x11rb::COPY_FROM_PARENT,
                &values,
            )
            .is_err()
        {
            return;
        }
        let _ = conn.change_property8(
            PropMode::REPLACE,
            wid,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            b"Mochi Desk Cat Screensaver",
        );
        let _ = conn.map_window(wid);
        (wid, sw as i32, sh as i32, true)
    };

    let Ok(gc) = conn.generate_id() else {
        return;
    };
    let _ = conn.create_gc(gc, win, &CreateGCAux::new().foreground(bg_pixel).background(bg_pixel));
    let _ = conn.poly_fill_rectangle(
        win,
        gc,
        &[Rectangle {
            x: 0,
            y: 0,
            width: win_w as u16,
            height: win_h as u16,
        }],
    );
    let _ = conn.flush();

    let s = scale.clamp(2, 6);
    let ov = OVERLAY_RESERVE_PX;
    let sprite_h = 32 * s as usize + ov;
    let mut rng = Rng::new();
    let count = cat_ids.len().clamp(1, MAX_CATS);
    let floor_y = |wh: i32| (wh - sprite_h as i32 - 20 + s as i32 * 2).max(16) as f32;

    let mut cats: Vec<SsCat> = (0..count)
        .map(|i| {
            let init_mode = match i % 6 {
                0 => 2,
                1 => 0,
                2 => 5,
                3 => 7,
                4 => 6,
                _ => 1,
            };
            let w = if init_mode == 2 { 40 * s as i32 } else { 32 * s as i32 };
            let span = (win_w - w - 40).max(120);
            let sx = if count <= 1 {
                ((win_w - w) / 2).max(0) as f32
            } else {
                (20 + (i as i32 * span) / (count as i32 - 1)) as f32
            };
            let sy = floor_y(win_h);
            SsCat {
                cat_id: cat_ids[i].clone(),
                x: sx,
                y: sy,
                prev_rect: (sx as i32, sy as i32, w, sprite_h as i32),
                dir: if i % 2 == 0 { 1 } else { -1 },
                mode: init_mode,
                state_ticks: 70 + (i as i32) * 25,
                walk_phase: i as f32 * 0.9,
                anim_offset: i as f32 * 1.13,
                heart_ticks: 0,
                jump_start_x: sx,
                jump_target_x: sx,
                jump_step: 0,
                jump_total: 24,
                fight_ticks: 0,
                fight_center: (sx, sy),
                fight_word: "POW!",
                fight_opp: None,
                fight_loser: false,
                fight_count: 0,
                fight_cooldown: 60 + (i as i32) * 35,
                injured_ticks: 0,
                bed_ticks: 0,
                caring_for: None,
                bubble_text: "",
                bubble_ticks: 0,
                bubble_colors: ((34, 34, 46, 240), (255, 214, 70, 255)),
                music_idx: i % 7,
            }
        })
        .collect();

    let start_time = Instant::now();
    let mut first_motion: Option<(i16, i16)> = None;
    let mut tick: u64 = 0;

    'main_loop: loop {
        while let Ok(Some(ev)) = conn.poll_for_event() {
            match ev {
                Event::KeyPress(_) | Event::ButtonPress(_) if standalone => break 'main_loop,
                Event::MotionNotify(mn) if standalone => {
                    if start_time.elapsed() > Duration::from_millis(600) {
                        if let Some((fx, fy)) = first_motion {
                            if (mn.event_x - fx).abs() > 24 || (mn.event_y - fy).abs() > 24 {
                                break 'main_loop;
                            }
                        } else {
                            first_motion = Some((mn.event_x, mn.event_y));
                        }
                    }
                }
                Event::ConfigureNotify(cn) => {
                    let nw = (cn.width as i32).max(128);
                    let nh = (cn.height as i32).max(128);
                    if nw != win_w || nh != win_h {
                        win_w = nw;
                        win_h = nh;
                        let _ = conn.poly_fill_rectangle(
                            win,
                            gc,
                            &[Rectangle {
                                x: 0,
                                y: 0,
                                width: win_w as u16,
                                height: win_h as u16,
                            }],
                        );
                    }
                }
                Event::Expose(_) => {
                    let _ = conn.poly_fill_rectangle(
                        win,
                        gc,
                        &[Rectangle {
                            x: 0,
                            y: 0,
                            width: win_w as u16,
                            height: win_h as u16,
                        }],
                    );
                }
                _ => {}
            }
        }

        let fy = floor_y(win_h);
        let fight_words = ["POW!", "BAM!", "BONK!", "RUSUH!", "MEOW!"];
        let hurt_words = ["OUCH!", "ADUH!", "OWW!"];
        let care_words = ["CARE!", "GET WELL!", "SORRY!", "OBAT!"];

        // Clear old rects first
        for c in &cats {
            let (px, py, pw, ph) = c.prev_rect;
            let _ = conn.poly_fill_rectangle(
                win,
                gc,
                &[Rectangle {
                    x: px.max(0) as i16,
                    y: py.max(0) as i16,
                    width: pw.max(0) as u16,
                    height: ph.max(0) as u16,
                }],
            );
        }

        // Update state machine
        let n = cats.len();
        let mut new_fights: Vec<(usize, usize)> = Vec::new();
        for i in 0..n {
            if cats[i].heart_ticks > 0 {
                cats[i].heart_ticks -= 1;
            }
            if cats[i].bubble_ticks > 0 {
                cats[i].bubble_ticks -= 1;
            }
            if cats[i].fight_cooldown > 0 {
                cats[i].fight_cooldown -= 1;
            }

            if cats[i].fight_ticks > 0 {
                cats[i].fight_ticks -= 1;
                let jx = rng.range_i32(-4, 4) as f32;
                let jy = rng.range_i32(-3, 3) as f32;
                let max_x = (win_w - 32 * s as i32).max(0) as f32;
                cats[i].x = (cats[i].fight_center.0 + jx).clamp(0.0, max_x);
                cats[i].y = (cats[i].fight_center.1 + jy).clamp(16.0, fy);
                if cats[i].fight_ticks % 12 == 0 {
                    cats[i].fight_word = fight_words[(rng.next_u64() as usize) % fight_words.len()];
                    cats[i].bubble_text = cats[i].fight_word;
                    cats[i].bubble_ticks = 14;
                    cats[i].bubble_colors = ((210, 46, 46, 245), (255, 214, 70, 255));
                }
                if cats[i].fight_ticks == 0 {
                    let opp = cats[i].fight_opp.take();
                    let was_loser = cats[i].fight_loser;
                    cats[i].fight_loser = false;
                    cats[i].fight_cooldown = rng.range_i32(280, 420);
                    if was_loser {
                        cats[i].fight_count += 1;
                        if cats[i].fight_count >= 2 {
                            cats[i].fight_count = 0;
                            cats[i].mode = 15;
                            cats[i].bed_ticks = 260;
                            cats[i].x = cats[i].fight_center.0.clamp(0.0, max_x);
                            cats[i].y = cats[i].fight_center.1.clamp(16.0, fy);
                            cats[i].bubble_text = if rng.f64() < 0.5 { "REST..." } else { "SICK..." };
                            cats[i].bubble_ticks = 60;
                            cats[i].bubble_colors = ((38, 56, 86, 240), (136, 184, 255, 255));
                            if let Some(ct) = opp {
                                if ct < n && ct != i && cats[ct].bed_ticks == 0 {
                                    cats[ct].caring_for = Some(i);
                                    cats[ct].mode = 0;
                                    cats[ct].bubble_text = "CARE!";
                                    cats[ct].bubble_ticks = 45;
                                    cats[ct].bubble_colors = ((34, 84, 61, 240), (124, 242, 180, 255));
                                }
                            }
                        } else {
                            cats[i].mode = 14;
                            cats[i].injured_ticks = 140;
                            cats[i].bubble_text = hurt_words[(rng.next_u64() as usize) % hurt_words.len()];
                            cats[i].bubble_ticks = 58;
                            cats[i].bubble_colors = ((97, 32, 40, 240), (255, 155, 155, 255));
                        }
                    } else if cats[i].caring_for.is_none() {
                        cats[i].mode = 0;
                        cats[i].dir = if opp.map(|o| i < o).unwrap_or(false) { -1 } else { 1 };
                        cats[i].state_ticks = 75;
                    }
                }
                continue;
            }

            if cats[i].bed_ticks > 0 {
                cats[i].bed_ticks -= 1;
                if cats[i].bed_ticks == 0 {
                    cats[i].mode = 1;
                    cats[i].heart_ticks = 28;
                    cats[i].bubble_text = if rng.f64() < 0.5 { "SEHAT!" } else { "HEALED!" };
                    cats[i].bubble_ticks = 48;
                    cats[i].bubble_colors = ((34, 84, 61, 240), (124, 242, 180, 255));
                    cats[i].state_ticks = 55;
                }
                continue;
            }

            if cats[i].injured_ticks > 0 {
                cats[i].injured_ticks -= 1;
                if cats[i].injured_ticks == 0 {
                    cats[i].mode = 1;
                    cats[i].state_ticks = 45;
                }
                continue;
            }

            if let Some(pidx) = cats[i].caring_for {
                if pidx >= n || cats[pidx].bed_ticks == 0 {
                    cats[i].caring_for = None;
                    cats[i].mode = 1;
                    cats[i].heart_ticks = 24;
                    cats[i].bubble_text = "YAY!";
                    cats[i].bubble_ticks = 40;
                    cats[i].state_ticks = 45;
                } else {
                    let px = cats[pidx].x;
                    let py = cats[pidx].y;
                    let pw = 32.0 * s as f32;
                    let side_x = if px + pw * 2.0 + 12.0 <= win_w as f32 {
                        px + pw - 8.0
                    } else {
                        (px - pw + 8.0).max(0.0)
                    };
                    let dx = side_x - cats[i].x;
                    let dy = py - cats[i].y;
                    let step = (s as f32 * 0.9).max(3.0);
                    if dx.abs() <= step && dy.abs() <= step {
                        cats[i].x = side_x;
                        cats[i].y = py;
                        cats[i].dir = if px >= cats[i].x { 1 } else { -1 };
                        cats[i].mode = 1;
                        if tick % 64 == 0 {
                            cats[i].bubble_text = care_words[(rng.next_u64() as usize) % care_words.len()];
                            cats[i].bubble_ticks = 42;
                            cats[i].bubble_colors = ((34, 84, 61, 240), (124, 242, 180, 255));
                            cats[i].heart_ticks = 22;
                        }
                    } else {
                        cats[i].mode = 0;
                        cats[i].dir = if dx >= 0.0 { 1 } else { -1 };
                        cats[i].walk_phase += 0.28;
                        cats[i].x += dx.clamp(-step, step);
                        cats[i].y += dy.clamp(-step, step);
                    }
                }
                continue;
            }

            if cats[i].mode == 3 {
                cats[i].jump_step += 1;
                let jp = (cats[i].jump_step as f32 / cats[i].jump_total.max(1) as f32).clamp(0.0, 1.0);
                cats[i].x = cats[i].jump_start_x + (cats[i].jump_target_x - cats[i].jump_start_x) * jp;
                cats[i].y = fy - 72.0 * 4.0 * jp * (1.0 - jp);
                if jp >= 1.0 {
                    cats[i].x = cats[i].jump_target_x;
                    cats[i].y = fy;
                    cats[i].mode = 1;
                    cats[i].state_ticks = rng.range_i32(45, 90);
                }
                continue;
            }

            if cats[i].mode == 0 {
                let step = (s as f32 * 0.72).max(2.2);
                let mut nx = cats[i].x + cats[i].dir as f32 * step;
                let max_x = (win_w - 32 * s as i32).max(0) as f32;
                if nx <= 0.0 {
                    nx = 0.0;
                    cats[i].dir = 1;
                } else if nx >= max_x {
                    nx = max_x;
                    cats[i].dir = -1;
                }
                cats[i].x = nx;
                cats[i].y = fy;
                cats[i].walk_phase += 0.28;
            } else {
                cats[i].y = fy;
            }

            cats[i].state_ticks -= 1;
            if cats[i].state_ticks <= 0 {
                let roll = rng.f64();
                if roll < 0.24 {
                    cats[i].mode = 0;
                    cats[i].dir = if rng.f64() < 0.5 { -1 } else { 1 };
                    cats[i].state_ticks = rng.range_i32(80, 160);
                } else if roll < 0.36 {
                    cats[i].mode = 2;
                    cats[i].state_ticks = rng.range_i32(90, 170);
                } else if roll < 0.48 {
                    let hop_dx = if rng.f64() < 0.5 { -1.0 } else { 1.0 } * rng.range_i32(90, 210) as f32;
                    let max_x = (win_w - 32 * s as i32).max(0) as f32;
                    cats[i].jump_start_x = cats[i].x;
                    cats[i].jump_target_x = (cats[i].x + hop_dx).clamp(0.0, max_x);
                    cats[i].dir = if cats[i].jump_target_x >= cats[i].jump_start_x { 1 } else { -1 };
                    cats[i].jump_step = 0;
                    cats[i].mode = 3;
                } else if roll < 0.58 {
                    cats[i].mode = 5;
                    cats[i].state_ticks = rng.range_i32(95, 160);
                } else if roll < 0.78 {
                    cats[i].music_idx = (cats[i].music_idx + rng.range_i32(1, 6) as usize) % 7;
                    cats[i].mode = 6 + cats[i].music_idx as u8;
                    cats[i].state_ticks = rng.range_i32(85, 160);
                } else if roll < 0.89 {
                    cats[i].mode = 4;
                    cats[i].state_ticks = rng.range_i32(95, 165);
                } else {
                    cats[i].mode = 1;
                    if rng.f64() < 0.55 {
                        cats[i].heart_ticks = 28;
                    }
                    cats[i].state_ticks = rng.range_i32(60, 115);
                }
            }
        }

        // Check multi-cat collisions for Tom & Jerry dust-cloud fights
        if n >= 2 {
            for a in 0..n {
                if cats[a].fight_ticks > 0 || cats[a].fight_cooldown > 0 || cats[a].caring_for.is_some() || cats[a].bed_ticks > 0 || cats[a].injured_ticks > 0 {
                    continue;
                }
                if cats[a].mode != 0 && cats[a].mode != 1 {
                    continue;
                }
                for b in (a + 1)..n {
                    if cats[b].fight_ticks > 0 || cats[b].fight_cooldown > 0 || cats[b].caring_for.is_some() || cats[b].bed_ticks > 0 || cats[b].injured_ticks > 0 {
                        continue;
                    }
                    if cats[b].mode != 0 && cats[b].mode != 1 {
                        continue;
                    }
                    if (cats[a].x - cats[b].x).abs() < 78.0 && (cats[a].y - cats[b].y).abs() < 48.0 {
                        if rng.f64() < 0.38 {
                            new_fights.push((a, b));
                        } else {
                            cats[a].fight_cooldown = 90;
                            cats[b].fight_cooldown = 90;
                        }
                        break;
                    }
                }
            }
        }
        for (a, b) in new_fights {
            let mid_x = (cats[a].x + cats[b].x) * 0.5;
            let mid_y = (cats[a].y + cats[b].y) * 0.5;
            let sep = (32.0 * s as f32 * 0.1).max(10.0);
            let max_x = (win_w - 32 * s as i32).max(0) as f32;
            let a_loses = rng.f64() < 0.5;
            let word = fight_words[(rng.next_u64() as usize) % fight_words.len()];
            cats[a].mode = 13;
            cats[a].fight_ticks = 56;
            cats[a].fight_center = ((mid_x - sep).clamp(0.0, max_x), mid_y);
            cats[a].dir = 1;
            cats[a].fight_opp = Some(b);
            cats[a].fight_loser = a_loses;
            cats[a].fight_word = word;
            cats[a].bubble_text = word;
            cats[a].bubble_ticks = 16;
            cats[a].bubble_colors = ((210, 46, 46, 245), (255, 214, 70, 255));

            cats[b].mode = 13;
            cats[b].fight_ticks = 56;
            cats[b].fight_center = ((mid_x + sep).clamp(0.0, max_x), mid_y);
            cats[b].dir = -1;
            cats[b].fight_opp = Some(a);
            cats[b].fight_loser = !a_loses;
            cats[b].fight_word = word;
            cats[b].bubble_text = word;
            cats[b].bubble_ticks = 16;
            cats[b].bubble_colors = ((210, 46, 46, 245), (255, 214, 70, 255));
        }

        // Render & blit each cat sprite over solid bg_rgb
        let anim_t = start_time.elapsed().as_secs_f32();
        for c in &mut cats {
            let t = anim_t + c.anim_offset;
            let beat = t * 5.2;
            let cw = if c.mode == 2 { 40 * s as usize } else { 32 * s as usize };
            let ch = sprite_h;
            let mut buf = vec![0u8; cw * ch * 4];
            match c.mode {
                2 => {
                    let expr = if (t % 3.2) < 0.16 { HeadExpr::Blink } else { HeadExpr::Sparkle };
                    let wave = (t * 8.0).sin();
                    draw_mochi_keyboard_cat(&mut buf, cw, ch, s, ov, &c.cat_id, expr, t, wave.max(0.0), (-wave).max(0.0), false);
                }
                13 => {
                    draw_mochi_pet(&mut buf, cw, ch, s, ov, &c.cat_id, PetPose::Fight { t }, c.dir < 0);
                    draw_fight_badge(&mut buf, cw, ch, tick / 2, c.fight_word);
                }
                15 => {
                    draw_mochi_pet(&mut buf, cw, ch, s, ov, &c.cat_id, PetPose::BedRest { t }, false);
                    let cross_y = 8.5 + (t * 3.5).sin() * 2.5;
                    draw_mochi_med_cross(&mut buf, cw, ch, (20 * s) as f32, cross_y, (s as f32 - 1.0).max(1.5));
                }
                14 => {
                    draw_mochi_pet(&mut buf, cw, ch, s, ov, &c.cat_id, PetPose::Injured { t }, c.dir < 0);
                    draw_mochi_dizzy_stars(&mut buf, cw, ch, 16.0, (ov as f32 / s as f32) + 2.2, s as f32, t);
                }
                _ => {
                    let (pose, flip) = match c.mode {
                        0 => (PetPose::Walk { phase: c.walk_phase, speed: 1.0 }, c.dir < 0),
                        3 => (PetPose::Jump { progress: (c.jump_step as f32 / c.jump_total.max(1) as f32).clamp(0.0, 1.0) }, c.dir < 0),
                        4 => (PetPose::Sleep { t }, false),
                        5 => (PetPose::WatchPopcorn { cycle: (t / 2.8).fract(), t }, false),
                        6 => (PetPose::SingDance { beat }, false),
                        7 => (PetPose::SingGuitar(0, beat), false),
                        8 => (PetPose::SingGuitar(1, beat), false),
                        9 => (PetPose::SingGuitar(2, beat), false),
                        10 => (PetPose::SingDj(beat), false),
                        11 => (PetPose::SingSynth(beat), false),
                        12 => (PetPose::SingDrum(beat), false),
                        _ => (PetPose::Sit { t, squish: 0.0, blink: (t % 3.2) < 0.16, happy: c.heart_ticks > 0 }, false),
                    };
                    draw_mochi_pet(&mut buf, cw, ch, s, ov, &c.cat_id, pose, flip);
                    if c.heart_ticks > 0 && c.mode == 1 {
                        draw_mochi_heart(&mut buf, cw, ch, (12 * s) as f32, (ov as f32 - 14.0).max(2.0), (s as f32 - 0.8).max(1.5));
                    }
                    if c.mode == 4 {
                        draw_mochi_zzz(&mut buf, cw, ch, (22 * s) as f32, (ov as f32 - 28.0).max(2.0), (s as f32 - 0.8).max(1.5));
                    }
                    if (6..=12).contains(&c.mode) {
                        let base_y = (ov as f32 / s as f32) + 4.5;
                        draw_mochi_notes(&mut buf, cw, ch, 2.0, 22.0, base_y - (t * 4.0).sin().abs() * 2.2, base_y - (t * 4.0 + 1.5).sin().abs() * 2.2, s as f32);
                    }
                }
            }

            if c.bubble_ticks > 0 && !c.bubble_text.is_empty() && c.mode != 13 {
                let tw = badge_width(c.bubble_text, 1);
                let bx = ((cw as i32 - tw) / 2).max(2);
                let by = (ov as i32 - 20).max(4);
                draw_badge(&mut buf, cw, ch, bx, by, c.bubble_text, c.bubble_colors.0, c.bubble_colors.1, (255, 252, 240), 1);
            }

            // Composite onto opaque bg_rgb
            for px in buf.chunks_exact_mut(4) {
                let a = px[3] as u32;
                let inv = 255 - a;
                px[0] = (px[0] as u32 + bg_rgb.2 as u32 * inv / 255).min(255) as u8;
                px[1] = (px[1] as u32 + bg_rgb.1 as u32 * inv / 255).min(255) as u8;
                px[2] = (px[2] as u32 + bg_rgb.0 as u32 * inv / 255).min(255) as u8;
                px[3] = 255;
            }

            let dx = c.x.round() as i32;
            let dy = c.y.round() as i32;
            blit_rect_strips(&conn, win, gc, depth, dx, dy, cw, ch, &buf);
            c.prev_rect = (dx, dy, cw as i32, ch as i32);
        }

        let _ = conn.flush();
        tick = tick.wrapping_add(1);
        thread::sleep(Duration::from_millis(33));
    }
}

fn print_help() {
    println!(
        "Mochi Desk Cat v{}\n\
         Usage: mochi-desk-cat [OPTIONS]\n\n\
         Options:\n\
           --cat <MODEL>                         Cat model ({})\n\
           --cats <M1,M2>                        Comma-separated list of cat models (1-20)\n\
           --scale <2-5>                         Pixel scale multiplier (default: 4)\n\
           --count <1-20>                        Number of cats to launch at startup (default: 1)\n\
           --screensaver                         Run in X11 lockscreen/screensaver mode\n\
           -window-id, --window-id <XID>         Embed screensaver inside an X11 window ID\n\
           --bg-color <#RRGGBB>                  Background color for screensaver/wallpaper (default: #1b2230)\n\
           --export-icon <PATH>                  Export 64x64 cat PNG icon and exit\n\
           --export-preview <PATH>               Export multi-pose preview PNG sheet and exit\n\
           --export-lockscreen-assets <DIR>      Export animated PNG sprite frames for lockscreen plugins\n\
           --export-lockscreen-wallpaper <PATH>  Export static lockscreen wallpaper PNG\n\
           --width <W> --height <H>              Wallpaper dimensions (default: 1920x1080)\n\
           -h, --help                            Show this help message",
        env!("CARGO_PKG_VERSION"),
        CAT_MODELS
            .iter()
            .map(|(id, _)| *id)
            .collect::<Vec<_>>()
            .join(", ")
    );
}

fn main() {
    let (mut cfg, cfg_cats, _) = load_config_raw();
    let mut cli_cat: Option<String> = None;
    let mut cli_cats: Option<Vec<String>> = None;
    let mut cli_count: Option<usize> = None;
    let mut screensaver_mode = false;
    let mut embed_window: Option<Window> = None;
    let mut bg_rgb: (u8, u8, u8) = (0x1b, 0x22, 0x30);
    let mut export_wallpaper_path: Option<String> = None;
    let mut wall_w: usize = 1920;
    let mut wall_h: usize = 1080;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return;
            }
            "--export-icon" => {
                let Some(out_path) = args.next() else {
                    eprintln!("--export-icon requires a file path");
                    std::process::exit(2);
                };
                if let Err(err) = export_icon_png(Path::new(&out_path), &cfg.cat_id) {
                    eprintln!("Failed to export icon: {err}");
                    std::process::exit(1);
                }
                return;
            }
            "--export-preview" => {
                let Some(out_path) = args.next() else {
                    eprintln!("--export-preview requires a file path");
                    std::process::exit(2);
                };
                if let Err(err) = export_preview_sheet(Path::new(&out_path)) {
                    eprintln!("Failed to export preview: {err}");
                    std::process::exit(1);
                }
                return;
            }
            "--export-lockscreen-assets" => {
                let Some(out_dir) = args.next() else {
                    eprintln!("--export-lockscreen-assets requires a directory path");
                    std::process::exit(2);
                };
                if let Err(err) = export_lockscreen_assets(Path::new(&out_dir)) {
                    eprintln!("Failed to export lockscreen assets: {err}");
                    std::process::exit(1);
                }
                return;
            }
            "--export-lockscreen-wallpaper" => {
                let Some(out_path) = args.next() else {
                    eprintln!("--export-lockscreen-wallpaper requires a file path");
                    std::process::exit(2);
                };
                export_wallpaper_path = Some(out_path);
            }
            "--screensaver" => {
                screensaver_mode = true;
            }
            "-window-id" | "--window-id" => {
                if let Some(val) = args.next() {
                    embed_window = parse_xid(&val);
                }
            }
            "--bg-color" => {
                if let Some(val) = args.next() {
                    if let Some(rgb) = parse_hex_color(&val) {
                        bg_rgb = rgb;
                    }
                }
            }
            "--width" => {
                if let Some(val) = args.next() {
                    if let Ok(w) = val.parse::<usize>() {
                        wall_w = w;
                    }
                }
            }
            "--height" => {
                if let Some(val) = args.next() {
                    if let Ok(h) = val.parse::<usize>() {
                        wall_h = h;
                    }
                }
            }
            "--cat" => {
                if let Some(val) = args.next() {
                    if CAT_MODELS.iter().any(|(id, _)| *id == val) {
                        cli_cat = Some(val);
                    } else {
                        eprintln!("Unknown cat model: {val}");
                        std::process::exit(2);
                    }
                }
            }
            "--cats" => {
                if let Some(val) = args.next() {
                    let parsed: Vec<String> = val
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    for id in &parsed {
                        if !CAT_MODELS.iter().any(|(m, _)| *m == id) {
                            eprintln!("Unknown cat model in --cats: {id}");
                            std::process::exit(2);
                        }
                    }
                    if !parsed.is_empty() {
                        cli_cats = Some(parsed.into_iter().take(MAX_CATS).collect());
                    }
                }
            }
            "--scale" => {
                if let Some(val) = args.next() {
                    if let Ok(s) = val.parse::<u16>() {
                        cfg.scale = s.clamp(2, 5);
                    }
                }
            }
            "--count" => {
                if let Some(val) = args.next() {
                    if let Ok(n) = val.parse::<usize>() {
                        cli_count = Some(n.clamp(1, MAX_CATS));
                    }
                }
            }
            _ => {}
        }
    }

    let mut rng = Rng::new();
    let resolve_cats = |rng: &mut Rng| -> Vec<String> {
        if let Some(ref list) = cli_cats {
            list.clone()
        } else if cli_cat.is_none() && cli_count.is_none() && !cfg_cats.is_empty() {
            cfg_cats.iter().take(MAX_CATS).cloned().collect()
        } else {
            let count = cli_count.unwrap_or(1);
            let first = cli_cat.clone().unwrap_or_else(|| cfg.cat_id.clone());
            let mut out = vec![first];
            for _ in 1..count {
                if let Some(ref forced) = cli_cat {
                    out.push(forced.clone());
                } else {
                    let used: HashSet<&str> = out.iter().map(|s| s.as_str()).collect();
                    let avail: Vec<&str> = CAT_MODELS
                        .iter()
                        .map(|(id, _)| *id)
                        .filter(|id| !used.contains(id))
                        .collect();
                    let pool: Vec<&str> = if avail.is_empty() {
                        CAT_MODELS.iter().map(|(id, _)| *id).collect()
                    } else {
                        avail
                    };
                    out.push(pool[(rng.next_u64() as usize) % pool.len()].to_string());
                }
            }
            out
        }
    };

    if let Some(out_path) = export_wallpaper_path {
        let cats = resolve_cats(&mut rng);
        if let Err(err) = export_lockscreen_wallpaper(Path::new(&out_path), wall_w, wall_h, bg_rgb, &cats, cfg.scale) {
            eprintln!("Failed to export lockscreen wallpaper: {err}");
            std::process::exit(1);
        }
        return;
    }

    if screensaver_mode {
        if embed_window.is_none() {
            if let Ok(env_xid) = env::var("XSCREENSAVER_WINDOW") {
                embed_window = parse_xid(&env_xid);
            }
        }
        let cats = resolve_cats(&mut rng);
        run_screensaver(cats, cfg.scale, bg_rgb, embed_window);
        return;
    }

    let Some(_lock_file) = acquire_single_instance_lock() else {
        eprintln!("Mochi Desk Cat is already running.");
        return;
    };

    let startup_cats = resolve_cats(&mut rng);

    if let Some(first) = startup_cats.first() {
        cfg.cat_id = first.clone();
    }

    let (tx, rx) = mpsc::channel();
    let tray = CatTray {
        icon: render_tray_icon(&cfg.cat_id),
        cfg: cfg.clone(),
        cat_count: startup_cats.len(),
        tx,
        autostart: is_autostart_enabled(),
        lockscreen: load_lockscreen_config(),
    };
    let _tray_handle = tray.spawn();
    run_app(rx, cfg, startup_cats);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn category_of(pose: Option<u8>) -> u8 {
        match pose {
            Some(0..=2) => 0,
            Some(3) => 1,
            Some(4) => 2,
            Some(5) => 3,
            _ => 4,
        }
    }

    #[test]
    fn music_bag_covers_all_categories_without_consecutive_repeats() {
        let mut rng = Rng(0x1234_5678_9ABC_DEF0);
        let mut bag = Vec::new();
        let mut last_cat = None;
        let mut last_guitar = None;
        let mut prev_cat = None;

        for _cycle in 0..10 {
            let mut seen = [false; 5];
            for _ in 0..5 {
                let pose = pick_next_music_pose(&mut bag, &mut last_cat, &mut last_guitar, &mut rng);
                let cat = category_of(pose);
                assert_ne!(Some(cat), prev_cat, "consecutive pose repeated category {cat}");
                prev_cat = Some(cat);
                seen[cat as usize] = true;
            }
            assert_eq!(seen, [true; 5], "each 5-pose bag must cover all 5 categories");
        }
    }

    #[test]
    fn cozy_slot_spacing_and_taskbar_floor_alignment() {
        let workarea_bottom = 864;
        let screen_h = 900;
        let win_h = 182;
        let scale = 4;
        assert_eq!(desk_floor_y(workarea_bottom, screen_h, win_h, scale), 690);

        let cat_w = 160;
        let screen_w = 1600;
        let slot0 = compute_row_slot_x(0, 2, cat_w, screen_w);
        let slot1 = compute_row_slot_x(1, 2, cat_w, screen_w);
        assert_eq!(slot0 - slot1, 139);
    }

    #[test]
    fn parses_hex_colors_and_x11_window_ids() {
        assert_eq!(parse_hex_color("#1b2230"), Some((0x1b, 0x22, 0x30)));
        assert_eq!(parse_hex_color("FF00AA"), Some((255, 0, 170)));
        assert_eq!(parse_hex_color("#123"), None);
        assert_eq!(parse_xid("0x1a0004f"), Some(0x1a0004f));
        assert_eq!(parse_xid("0X20"), Some(32));
        assert_eq!(parse_xid("12345"), Some(12345));
        assert_eq!(parse_xid("invalid"), None);
    }

    #[test]
    fn parses_kde_kscreenlockerrc_lockscreen_config() {
        let ini = "\
[Greeter]
WallpaperPlugin=com.adjieputnug.mochideskcat

[Greeter][Wallpaper][com.adjieputnug.mochideskcat][General]
BackgroundImage=file:///example/wall.png
CatCount=4
CatScale=5
CatModels=black,white_calico,orange,white_gray,black_white,orange_white
";
        let cfg = parse_lockscreen_ini(ini);
        assert_eq!(cfg.cat_count, 4);
        assert_eq!(cfg.cat_scale, 5);
        assert_eq!(cfg.cat_models[0], "black");
        assert_eq!(cfg.cat_models[1], "white_calico");
        assert_eq!(cfg.cat_models[2], "orange");
        assert_eq!(cfg.cat_models[3], "white_gray");
    }
}
