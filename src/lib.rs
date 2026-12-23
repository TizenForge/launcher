mod apps;
mod clock;
mod controls;
mod download;
mod home;
mod icon;
mod models;
mod saved;
mod service;
mod settings;
mod wallpaper;

use home::{Key, Launcher};
use service::Service;
use slint::platform::Key as SlintKey;
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::error::Error;
use std::time::{Duration, Instant};
use tizenforge_app::{Application, Event};
use tizenforge_packages::{PackageEventState, PackageManager, PackagesEvent};
use tizenforge_system::AvOutput;

/// The window shows after this time also when a part of the first frame still loads.
const FIRST_FRAME: Duration = Duration::from_millis(1500);
const FONTS: [&str; 3] = ["LexendDeca-Light.ttf", "LexendDeca-Regular.ttf", "LexendDeca-SemiBold.ttf"];

slint::include_modules!();

tizenforge_app::app_main!(main);

thread_local! {
    static LAUNCHER: RefCell<Option<Launcher>> = const { RefCell::new(None) };
}

/// Runs `f` with the launcher on the thread of the event loop.
fn with(f: impl FnOnce(&mut Launcher)) {
    LAUNCHER.with_borrow_mut(|launcher| {
        if let Some(launcher) = launcher {
            f(launcher);
        }
    });
}

/// Runs `f` with the launcher from another thread. Gives false when the event loop has ended.
fn send(f: impl FnOnce(&mut Launcher) + Send + 'static) -> bool {
    slint::invoke_from_event_loop(move || with(f)).is_ok()
}

// tizenforge-slint gives a key without a Slint name as U+F0000 plus its code. XF86Home has the code 63.
const HOME_KEY: &str = "\u{F003F}";

fn key(text: &str) -> Option<Key> {
    let c = text.chars().next()?;
    [
        (SlintKey::UpArrow, Key::Up),
        (SlintKey::DownArrow, Key::Down),
        (SlintKey::LeftArrow, Key::Left),
        (SlintKey::RightArrow, Key::Right),
        (SlintKey::Return, Key::Ok),
        (SlintKey::Escape, Key::Back),
    ]
    .into_iter()
    .find_map(|(k, m)| (char::from(k) == c && text.chars().count() == 1).then_some(m))
}

// The TV keeps its Home picture mode until the Home app reports that it is not in front, as Samsung's Home does.
fn set_home_shown(shown: bool) {
    if let Err(e) = AvOutput::set_home_shown(shown) {
        log::error!("launcher: home shown {shown}: {e}");
    }
}

fn event(event: &Event) {
    if let Some(PackagesEvent::PackageChanged(change)) = PackagesEvent::from_event(event) {
        if change.state == PackageEventState::Completed {
            with(Launcher::packages_changed);
        }
        return;
    }
    match event {
        Event::AppControl(_) | Event::RaiseRequested => with(Launcher::home_request),
        Event::Visible | Event::Resume => {
            set_home_shown(true);
            with(|l| l.set_visible(true));
        }
        Event::Pause => {
            set_home_shown(false);
            with(|l| l.set_visible(false));
        }
        Event::MessageReceived(_) => with(|l| {
            if l.service.response(event) {
                l.service_changed();
            }
        }),
        _ => {}
    }
}

/// The CPU time of all threads of the process.
fn cpu_time() -> Duration {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: the call writes only to `time`, which lives until the call ends.
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut time) };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

/// The time and the CPU time of each startup step. A step with little CPU time waits for the system.
struct Steps {
    started: Instant,
    last: (Duration, Duration),
    text: String,
}

impl Steps {
    fn start() -> Steps {
        Steps { started: Instant::now(), last: (Duration::ZERO, cpu_time()), text: String::new() }
    }

    fn done(&mut self, name: &str) {
        let now = (self.started.elapsed(), cpu_time());
        let (wall, cpu) = (now.0.saturating_sub(self.last.0), now.1.saturating_sub(self.last.1));
        self.text += &format!(", {name} {} (CPU {})", wall.as_millis(), cpu.as_millis());
        self.last = now;
    }
}

fn main(app: &Application) -> Result<(), Box<dyn Error>> {
    let mut steps = Steps::start();
    let package = app.package_id().to_string();
    let directories = app.directory_info();
    let fonts = directories.resource.join("fonts");
    let fonts: Vec<String> = FONTS.iter().map(|name| fonts.join(name).display().to_string()).collect();
    // Set before Slint starts, which is the only reader of this variable.
    unsafe { std::env::set_var("SLINT_FONT_PATH", fonts.join(":")) };
    tizenforge_slint::init(app)?;
    // The file `debug` in the data folder adds the frame times of tizenforge-slint to the log.
    if directories.data.join("debug").exists() {
        log::set_max_level(log::LevelFilter::Debug);
    }
    steps.done("init");
    let ui = HomeWindow::new()?;
    steps.done("window");
    ui.on_key(|text, repeat| match key(&text) {
        Some(k) => with(|l| l.key_down(k)),
        None if text == HOME_KEY && !repeat => with(Launcher::home_press),
        None => log::info!("launcher: key {text:?}"),
    });
    ui.on_key_up(|text| {
        if let Some(k) = key(&text) {
            with(|l| l.key_up(k));
        }
    });
    ui.on_renamed(|text| with(|l| l.renamed(&text)));
    let launcher = Launcher::new(ui.clone_strong(), package, directories.data.clone(), Service::new(app));
    steps.done("state");
    LAUNCHER.set(Some(launcher));
    tizenforge_slint::on_app_event(event);
    let _packages = PackageManager::watch(app).inspect_err(|e| log::error!("launcher: package watch: {e}")).ok();
    let clock = Timer::default();
    clock.start(TimerMode::Repeated, Duration::from_secs(1), || with(Launcher::tick));
    // The launcher shows the window when the first frame is complete.
    Timer::single_shot(FIRST_FRAME, || with(Launcher::show_window));
    log::info!("launcher: ready in {} ms{}", steps.last.0.as_millis(), steps.text);
    slint::run_event_loop()?;
    LAUNCHER.set(None);
    log::info!("launcher: stop");
    Ok(())
}
