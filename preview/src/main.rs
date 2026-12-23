//! Renders the launcher on the desktop. The real controller and the real interface run with fixture apps
//! and pictures, and each scene of a scene file gives one PNG file. `README.md` describes the use.
// The fixtures replace some functions of the launcher, so those functions have no caller here.
#![allow(dead_code)]

slint::include_modules!();

#[path = "../../src/home.rs"]
mod home;
#[path = "../../src/icon.rs"]
mod icon;
#[path = "../../src/models.rs"]
mod models;
#[path = "../../src/apps.rs"]
mod real_apps;
#[path = "../../src/clock.rs"]
mod real_clock;
#[path = "../../src/wallpaper.rs"]
mod real_wallpaper;
#[path = "../../src/saved.rs"]
mod saved;
#[path = "../../src/service.rs"]
mod service;
#[path = "../../src/settings.rs"]
mod settings;

use home::{Key, Launcher, LONG_PRESS};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The fixture folder of the current scene.
static FIXTURES: Mutex<Option<PathBuf>> = Mutex::new(None);

thread_local! {
    static EXTRA: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CONNECTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn fixtures() -> PathBuf {
    FIXTURES.lock().unwrap().clone().expect("a scene is active")
}

// Each module below is a module of the launcher. A function here takes the place of the function with the same name
// that needs the TV.
mod apps {
    pub use crate::real_apps::*;

    pub fn version(_package: &str) -> String {
        "1.0.0".into()
    }

    /// The lines of `apps.txt`: the ID, the label, the Android package or `-`, the icon file or `-`, and `tv` for a
    /// firmware app.
    pub fn installed(_own_package: &str) -> Vec<App> {
        let root = crate::fixtures();
        let text = std::fs::read_to_string(root.join("apps.txt")).unwrap_or_default();
        let mut apps: Vec<App> = text
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| {
                let fields: Vec<&str> = line.split('\t').collect();
                let [id, label, android, icon, kind] = fields[..] else { return None };
                let path = root.join("icons").join(icon);
                Some(App {
                    id: id.into(),
                    source: None,
                    package: if android == "-" { id } else { android }.into(),
                    label: label.into(),
                    android: (android != "-").then(|| android.into()),
                    square: square(&path).filter(|p| p.is_file()),
                    icon: if icon == "-" { Default::default() } else { path },
                    preload: kind == "tv",
                })
            })
            .collect();
        if crate::EXTRA.with(|x| x.get()) {
            for i in 1..=24 {
                apps.push(App {
                    id: format!("extra{i}"),
                    package: format!("extra{i}"),
                    label: format!("Channel {i:02}"),
                    android: None,
                    icon: Default::default(),
                    square: None,
                    source: None,
                    preload: false,
                });
            }
        }
        apps.sort_by_key(|a| a.label.to_lowercase());
        apps
    }
}

mod clock {
    pub use crate::real_clock::*;

    /// One moment for all pictures.
    pub fn now(hours24: bool) -> Now {
        Now { minute: 19 * 60 + 42, time: time(19, 42, hours24), date: String::from("Friday, 18 September"), unix: 1_800_000_000 }
    }
}

mod controls {
    use tizenforge_packages::{AppState, ApplicationRunningContext};

    /// The first three favorites run.
    pub fn running(apps: &[crate::apps::App]) -> Vec<(usize, ApplicationRunningContext)> {
        let root = crate::fixtures();
        let conf = std::fs::read_to_string(root.join("launcher.conf")).unwrap_or_default();
        let favorites = crate::settings::Settings::parse(&conf).favorites;
        favorites
            .iter()
            .take(3)
            .filter_map(|id| apps.iter().position(|a| &a.id == id))
            .map(|i| {
                let context = ApplicationRunningContext {
                    application_id: apps[i].id.clone(),
                    package_id: apps[i].package.clone(),
                    process_id: 1,
                    state: AppState::Background,
                    is_sub_app: false,
                };
                (i, context)
            })
            .collect()
    }

    pub fn open(id: &str) -> bool {
        log::info!("preview: open {id}");
        true
    }

    pub fn close(_context: &ApplicationRunningContext) {}
    pub fn open_network_settings() {}
    pub fn play(_: tizenforge_system::UiSound) {}

    pub fn network() -> (i32, i32) {
        if crate::CONNECTING.with(|x| x.get()) { (3, 0) } else { (1, 3) }
    }

    pub fn inputs() -> Option<Vec<tizenforge_system::Input>> {
        use tizenforge_system::{Input, InputPower, InputSource};
        Some(vec![Input {
            source: InputSource::Hdmi(3),
            connected: true,
            name: Some("Game console".into()),
            detected_name: None,
            icon: None,
            power: InputPower::On,
        }])
    }

    pub fn switch_to(_: tizenforge_system::InputSource) -> bool {
        true
    }
    pub fn open_samsung_home() {}
}

mod download {
    /// The preview has no network.
    pub fn fetch(_url: &str) -> Result<Vec<u8>, &'static str> {
        Err("The preview has no network")
    }
}

mod wallpaper {
    pub use crate::real_wallpaper::*;
    use std::path::PathBuf;

    pub fn usb_roots() -> Vec<PathBuf> {
        Vec::new()
    }

    /// The pictures in the folder `usb` of the fixtures.
    pub fn usb_images() -> Vec<PathBuf> {
        let root = crate::fixtures();
        let mut images: Vec<PathBuf> =
            std::fs::read_dir(root.join("usb")).into_iter().flatten().filter_map(|e| e.ok().map(|e| e.path())).collect();
        images.sort();
        images
    }
}

thread_local! {
    static LAUNCHER: RefCell<Option<Launcher>> = const { RefCell::new(None) };
}

fn with(f: impl FnOnce(&mut Launcher)) {
    LAUNCHER.with_borrow_mut(|launcher| {
        if let Some(launcher) = launcher {
            f(launcher);
        }
    });
}

fn send(f: impl FnOnce(&mut Launcher) + Send + 'static) -> bool {
    slint::invoke_from_event_loop(move || with(f)).is_ok()
}

#[derive(Clone, Copy)]
enum Step {
    Press(Key),
    /// A long press of OK.
    Hold,
    /// The Home key.
    Home,
    Wait(u64),
}

struct Scene {
    name: String,
    settings: Vec<String>,
    steps: Vec<Step>,
}

/// A line of a scene file: the name, the settings lines with `;` between them, and the keys, with
/// `|` between the three parts.
fn scene(line: &str) -> Option<Scene> {
    let parts: Vec<&str> = line.split('|').map(str::trim).collect();
    let [name, settings, keys] = parts[..] else { return None };
    let steps = keys
        .split_whitespace()
        .map(|key| match key {
            "up" => Step::Press(Key::Up),
            "down" => Step::Press(Key::Down),
            "left" => Step::Press(Key::Left),
            "right" => Step::Press(Key::Right),
            "ok" => Step::Press(Key::Ok),
            "back" => Step::Press(Key::Back),
            "hold" => Step::Hold,
            "home" => Step::Home,
            other => Step::Wait(other.parse().unwrap_or_else(|_| panic!("{name}: the key {other} is unknown"))),
        })
        .collect();
    Some(Scene {
        name: name.into(),
        settings: settings.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        steps,
    })
}

/// Writes the settings file of a scene and starts the launcher with it.
fn start(scene: &Scene, root: &Path, out: &Path) -> HomeWindow {
    EXTRA.with(|x| x.set(scene.settings.iter().any(|s| s == "extra apps")));
    CONNECTING.with(|x| x.set(scene.settings.iter().any(|s| s == "connecting")));
    *FIXTURES.lock().unwrap() = Some(root.to_path_buf());
    let data = out.join(".data").join(&scene.name);
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).unwrap();
    let mut conf = std::fs::read_to_string(root.join("launcher.conf")).unwrap_or_default();
    for line in &scene.settings {
        if line == "favorites none" {
            conf = conf.lines().filter(|l| !l.starts_with("favorite ")).map(|l| format!("{l}\n")).collect();
        } else if let Some(picture) = line.strip_prefix("saved ") {
            // The saved wallpapers of the launcher, with a USB picture of the fixtures.
            std::fs::create_dir_all(data.join("wallpapers")).unwrap();
            std::fs::copy(root.join("usb").join(picture), data.join("wallpapers").join(picture)).unwrap();
        } else if line != "no system" && line != "connecting" {
            conf.push_str(line);
            conf.push('\n');
        }
    }
    if !scene.settings.iter().any(|l| l == "first start") {
        std::fs::write(data.join(settings::FILE), conf).unwrap();
    }
    let ui = HomeWindow::new().unwrap();
    ui.on_renamed(|text| with(|l| l.renamed(&text)));
    let mut service = service::Service::empty();
    service.system = (!scene.settings.iter().any(|line| line == "no system")).then(|| "io.github.tizenforge.system".into());
    let launcher = Launcher::new(ui.clone_strong(), String::from("io.github.tizenforge.launcher"), data, service);
    LAUNCHER.set(Some(launcher));
    ui.show().unwrap();
    ui
}

fn save(ui: &HomeWindow, file: &Path) {
    let picture = ui.window().take_snapshot().unwrap();
    image::save_buffer(file, picture.as_bytes(), picture.width(), picture.height(), image::ColorType::Rgba8).unwrap();
    println!("{}", file.display());
}

struct Run {
    scenes: Vec<Scene>,
    root: PathBuf,
    out: PathBuf,
    scene: usize,
    step: usize,
    ui: Option<HomeWindow>,
    wait: Instant,
    held: bool,
}

impl Run {
    /// Runs each 20 ms. Does one step when the time of the step before it has passed.
    fn tick(&mut self) {
        if Instant::now() < self.wait {
            return;
        }
        let pause = |ms| Instant::now() + Duration::from_millis(ms);
        let Some(scene) = self.scenes.get(self.scene) else {
            slint::quit_event_loop().unwrap();
            return;
        };
        let Some(ui) = &self.ui else {
            self.ui = Some(start(scene, &self.root, &self.out));
            self.step = 0;
            // The icons and the wallpaper decode on other threads.
            self.wait = pause(1200);
            return;
        };
        if self.held {
            with(|l| l.key_up(Key::Ok));
            self.held = false;
            self.wait = pause(400);
            return;
        }
        match scene.steps.get(self.step) {
            Some(step) => {
                self.step += 1;
                self.wait = pause(400);
                match *step {
                    Step::Press(key) => with(|l| {
                        l.key_down(key);
                        l.key_up(key);
                    }),
                    Step::Hold => {
                        with(|l| l.key_down(Key::Ok));
                        self.held = true;
                        self.wait = pause(LONG_PRESS.as_millis() as u64 + 150);
                    }
                    Step::Home => with(Launcher::home_request),
                    Step::Wait(ms) => self.wait = pause(ms),
                }
            }
            None if self.step == scene.steps.len() => {
                // Wait for the animations.
                self.step += 1;
                self.wait = pause(450);
            }
            None => {
                save(ui, &self.out.join(format!("{}.png", scene.name)));
                ui.hide().unwrap();
                LAUNCHER.set(None);
                self.ui = None;
                self.scene += 1;
            }
        }
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let [_, fixtures, scenes, out, only @ ..] = &arguments[..] else {
        eprintln!("use: launcher-preview <fixtures> <scene file> <out folder> [scene name...]");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(scenes).unwrap();
    let scenes: Vec<Scene> = text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| scene(l).unwrap_or_else(|| panic!("the scene line needs three parts: {l}")))
        .filter(|s| only.is_empty() || only.contains(&s.name))
        .collect();
    std::fs::create_dir_all(out).unwrap();
    let run = RefCell::new(Run {
        scenes,
        root: PathBuf::from(fixtures),
        out: PathBuf::from(out),
        scene: 0,
        step: 0,
        ui: None,
        wait: Instant::now(),
        held: false,
    });
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(20), move || run.borrow_mut().tick());
    slint::run_event_loop_until_quit().unwrap();
}
