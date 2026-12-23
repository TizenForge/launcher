//! The state of the launcher: the views, the focus and the keys.
use crate::apps::{self, App, Entry};
use crate::clock;
use crate::controls;
use crate::models::{self, APP, Art, FOLDER, List};
use crate::saved::{self, Outcome, PREFIX};
use crate::service::{Home as HomeState, Service};
use crate::settings::{CardSize, ClockFormat, ClockSize, Layout, Loaded, Settings, Sort};
use crate::wallpaper::{self, Wallpaper};
use crate::{Card, Hint, HomeWindow, InfoLine, MenuItem, SettingRow, Theme};
use slint::{ComponentHandle, Image, ModelRc, SharedString, VecModel};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tizenforge_packages::{AppState, ApplicationRunningContext};
use tizenforge_system::{SystemSettings, UiSound};

pub const LONG_PRESS: Duration = Duration::from_millis(800);
const DOUBLE_HOME: Duration = Duration::from_millis(700);
// A press while the launcher is in front comes as a key. The launch request for the same press can come up to a second later.
const SAME_PRESS: Duration = Duration::from_millis(1500);
// A toast shows for at least 3 s and at most 8 s. A long text needs more time to read.
const TOAST: (u64, u64) = (3000, 8000);
// A banner fills a tile: at most 338 × 190 px with focus, and the TV doubles each pixel. A larger icon costs only memory.
const ICON_SIZE: (u32, u32) = (672, 384);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Home = 0,
    Library = 1,
    Settings = 2,
    Switcher = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Folder {
    Top,
    Named(usize),
    Hidden,
}

/// The first level of Settings and the pages that its links open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Root,
    Wallpaper,
    Remove,
    Preferences,
    System,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Root => "Settings",
            Page::Wallpaper => "Wallpaper",
            Page::Remove => "Remove wallpapers",
            Page::Preferences => "Preferences",
            Page::System => "System",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Setting {
    Header(&'static str),
    Open(Page),
    HomeApp,
    Wallpaper,
    Rotate,
    Usb(usize),
    Framing,
    Zoom,
    Horizontal,
    Vertical,
    Interval,
    AddLink,
    Refresh,
    Forget,
    Saved(usize),
    Layout,
    CardSize,
    ClockSize,
    Pick,
    Sort,
    HiddenApps,
    Switcher,
    Clock,
    Motion,
    RowEnd,
    Export,
    Import,
    Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    Move,
    Favorite,
    Hide,
    ChooseFolder,
    ToFolder(Option<String>),
    NewFolder,
    Rename,
    Picture,
    /// Shows the version and the IDs of the app.
    Info,
    Uninstall,
    Close,
    Ungroup,
    Import,
    Export,
    Forget,
    RemoveWallpaper(String),
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    App(usize),
    Folder(usize),
    Running(usize),
    Link,
    /// A question before a settings action that replaces or removes something.
    Settings,
}

/// A job of the saved wallpapers. One job runs at a time.
enum SavedJob {
    Link(String),
    Refresh,
    Usb(PathBuf),
}

struct Menu {
    title: String,
    target: Target,
    /// The names and values above the items.
    info: Vec<(&'static str, String)>,
    items: Vec<(String, Action, bool)>,
}

// OK on an app is deferred until release. A key that already opened a
// different view must never activate the newly focused app on release.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Press {
    Pending,
    Consumed,
}

pub struct Launcher {
    ui: HomeWindow,
    package: String,
    data: PathBuf,
    settings: Settings,
    /// The settings file exists, but the launcher could not read it or move it. A save would replace it.
    keep_file: bool,
    picking: bool,
    gear: bool,
    scanning: bool,
    wallpaper_generation: std::sync::Arc<std::sync::atomic::AtomicU32>,
    /// The parts of the first frame that still load.
    first_wallpaper: bool,
    first_icons: bool,
    shown: bool,
    apps: Vec<App>,
    art: HashMap<String, Art>,
    generation: u32,
    pub service: Service,
    view: View,
    /// The apps of the dock. Down opens the Library.
    shelf: Vec<usize>,
    shelf_index: usize,
    folder: Folder,
    library: Vec<Entry>,
    library_index: usize,
    top_index: usize,
    running: Vec<(usize, ApplicationRunningContext)>,
    /// The apps that the user closed and that did not end yet.
    closing: Vec<Closing>,
    /// The apps of the TV that the user closed. The TV can start them again in the background.
    closed: HashSet<String>,
    recent_index: usize,
    rows: Vec<Setting>,
    setting_index: usize,
    page: Page,
    history: Vec<(Page, usize)>,
    /// The pictures on the USB sticks.
    usb: Vec<PathBuf>,
    /// The size of the current wallpaper, if the framing applies to it.
    picture_size: Option<(u32, u32)>,
    /// Decodes one picture at a time, because a wallpaper of 16 MiB takes much memory.
    decoder: Arc<Mutex<()>>,
    saved: Vec<String>,
    saved_busy: bool,
    /// The last link that did not work, so a small error does not need the whole text again.
    link: String,
    menu: Option<Menu>,
    menu_index: usize,
    moving: bool,
    rename: Option<Target>,
    ok: Option<Press>,
    long_press: slint::Timer,
    last_home: Option<Instant>,
    last_home_key: Option<Instant>,
    network: (i32, i32),
    /// The network icon has the focus in the top bar, and not the gear.
    wifi: bool,
    visible: bool,
    /// An app that the launcher started takes the screen. Then the launcher returns to its start view.
    leaving: bool,
    toast_until: Option<Instant>,
    now: clock::Now,
    presses: i32,
    shelf_model: List<Card>,
    library_model: List<Card>,
    recent_model: List<Card>,
    settings_model: List<SettingRow>,
    menu_model: List<MenuItem>,
}

fn toast_time(text: &str) -> Duration {
    Duration::from_millis((1500 + 70 * text.chars().count() as u64).clamp(TOAST.0, TOAST.1))
}

fn wrap(index: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (index as isize + delta).rem_euclid(len as isize) as usize
}

fn sound(key: Key, changed: bool) -> UiSound {
    match key {
        Key::Ok => UiSound::Select,
        _ if !changed => UiSound::Blocked,
        Key::Back => UiSound::Back,
        _ => UiSound::Move,
    }
}

/// An app that the user closed.
struct Closing {
    id: String,
    process: u32,
    since: Instant,
    /// TizenForge System got the request to end the process.
    forced: bool,
}

#[derive(Debug, PartialEq)]
enum Next {
    Wait,
    Done,
    Force,
    /// The user opened the app again before it ended.
    Reopened,
    Failed,
}

/// The time for an app to end by itself, for example to save its data.
const CLOSE_GRACE: Duration = Duration::from_secs(2);
const CLOSE_LIMIT: Duration = Duration::from_secs(8);

impl Closing {
    /// `state` is None when the process does not run any more.
    fn next(&self, state: Option<AppState>, launcher_visible: bool, now: Instant) -> Next {
        let time = now.saturating_duration_since(self.since);
        match state {
            None => Next::Done,
            Some(AppState::Foreground) if !launcher_visible => Next::Reopened,
            _ if time >= CLOSE_LIMIT => Next::Failed,
            _ if time >= CLOSE_GRACE && !self.forced => Next::Force,
            _ => Next::Wait,
        }
    }
}

fn step(index: usize, delta: isize, len: usize) -> usize {
    (index as isize + delta).clamp(0, len.saturating_sub(1) as isize) as usize
}

/// The last row can have fewer tiles.
fn step_in_row(index: usize, delta: isize, columns: usize, len: usize) -> usize {
    let first = index - index % columns;
    first + wrap(index - first, delta, columns.min(len.saturating_sub(first)))
}

fn cycle<T: Copy + PartialEq>(values: &[T], current: T, delta: isize) -> T {
    let index = values.iter().position(|v| *v == current).unwrap_or(0);
    values[wrap(index, delta, values.len())]
}

/// A text for the user about a file error on the USB stick. The log keeps the error.
fn usb_error(e: &std::io::Error) -> &'static str {
    use std::io::ErrorKind::*;
    match e.kind() {
        NotFound => "The file is not on the USB stick",
        PermissionDenied | ReadOnlyFilesystem => "The USB stick is read-only",
        StorageFull | QuotaExceeded => "The USB stick is full",
        _ => "Check the USB stick and try again",
    }
}

impl Launcher {
    pub fn new(ui: HomeWindow, package: String, data: PathBuf, service: Service) -> Launcher {
        let file = data.join(crate::settings::FILE);
        let (settings, first_run, keep_file) = match Settings::load(&file) {
            Loaded::New => (Settings::default(), true, false),
            Loaded::Read(settings) => (settings, false, false),
            // A save must not replace a file that the launcher did not read. A moved file is safe.
            Loaded::Failed => match std::fs::rename(&file, data.join(crate::settings::BACKUP)) {
                Ok(()) => {
                    log::warn!("launcher: moved the settings that the launcher cannot read to {}", crate::settings::BACKUP);
                    (Settings::default(), false, false)
                }
                Err(e) => {
                    log::error!("launcher: cannot move the settings: {e}. The launcher does not save its settings.");
                    (Settings::default(), false, true)
                }
            },
        };
        let now = clock::now(true);
        let mut launcher = Launcher {
            ui,
            package,
            data,
            settings,
            keep_file,
            picking: false,
            gear: false,
            scanning: false,
            wallpaper_generation: Default::default(),
            first_wallpaper: true,
            first_icons: false,
            shown: false,
            apps: Vec::new(),
            art: HashMap::new(),
            generation: 0,
            service,
            view: View::Home,
            shelf: Vec::new(),
            shelf_index: 0,
            folder: Folder::Top,
            library: Vec::new(),
            library_index: 0,
            top_index: 0,
            running: Vec::new(),
            closing: Vec::new(),
            closed: HashSet::new(),
            recent_index: 0,
            rows: Vec::new(),
            setting_index: 0,
            page: Page::Root,
            history: Vec::new(),
            usb: Vec::new(),
            picture_size: None,
            decoder: Arc::new(Mutex::new(())),
            saved: Vec::new(),
            saved_busy: false,
            link: String::new(),
            menu: None,
            menu_index: 0,
            moving: false,
            rename: None,
            ok: None,
            long_press: slint::Timer::default(),
            last_home: None,
            last_home_key: None,
            network: (-1, 0),
            wifi: false,
            visible: true,
            leaving: false,
            toast_until: None,
            now,
            presses: 0,
            shelf_model: List::new(),
            library_model: List::new(),
            recent_model: List::new(),
            settings_model: List::new(),
            menu_model: List::new(),
        };
        let ui = &launcher.ui;
        ui.set_shelf(launcher.shelf_model.rc());
        ui.set_library(launcher.library_model.rc());
        ui.set_recent(launcher.recent_model.rc());
        ui.set_settings(launcher.settings_model.rc());
        ui.set_menu(launcher.menu_model.rc());
        launcher.reload_apps();
        launcher.saved = saved::names(&launcher.data);
        launcher.turn_wallpaper();
        launcher.apply_look();
        launcher.tick_clock(true);
        launcher.sync_network();
        if first_run {
            launcher.settings.favorites = apps::initial_favorites(&launcher.apps, &launcher.settings);
            if !launcher.settings.favorites.is_empty() {
                launcher.save();
            }
        }
        launcher.show_home(true);
        if !launcher.grid() && launcher.apps.iter().any(|a| a.source.is_some()) {
            launcher.scan_inputs();
        }
        launcher
    }

    /// Shows the window when the wallpaper and the icons of the home screen are ready, so that the first frame is complete.
    fn first_frame(&mut self) {
        if !self.first_wallpaper && !self.first_icons {
            self.show_window();
        }
    }

    pub fn show_window(&mut self) {
        if std::mem::replace(&mut self.shown, true) {
            return;
        }
        log::info!("launcher: shows the window, wallpaper {}, icons {}", !self.first_wallpaper, !self.first_icons);
        let ui = self.ui.as_weak();
        // The window can send events at once, and they need the launcher, which is in use here.
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(Err(e)) = ui.upgrade().map(|ui| ui.show()) {
                log::error!("launcher: cannot show the window: {e}");
                let _ = slint::quit_event_loop();
            }
        });
    }

    // Apps, art and settings.

    fn save(&self) {
        if self.keep_file {
            return;
        }
        if let Err(e) = self.settings.save(&self.data.join(crate::settings::FILE)) {
            log::error!("launcher: save settings: {e}");
        }
    }

    /// Gives true when the list of apps changed.
    fn reload_apps(&mut self) -> bool {
        let mut apps = apps::installed(&self.package);
        apps.extend(self.apps.iter().filter(|a| a.source.is_some()).cloned());
        apps::include_pins(&mut apps, &self.settings);
        if apps == self.apps {
            return false;
        }
        self.art.retain(|id, _| apps.iter().any(|app| &app.id == id && self.apps.iter().any(|old| old == app)));
        self.apps = apps;
        self.load_icons();
        true
    }

    /// A package was installed, updated or removed.
    pub fn packages_changed(&mut self) {
        // A long press, dialog or move owns the indices of its snapshot. The next Home key loads the apps.
        if self.menu.is_some() || self.rename.is_some() || self.moving || self.ok == Some(Press::Pending) {
            return;
        }
        let focus = if self.view == View::Library {
            self.library.get(self.library_index).map(|&entry| apps::key(&self.apps, &self.settings, entry))
        } else {
            None
        };
        if !self.reload_apps() {
            return;
        }
        if let Some(focus) = focus {
            self.show_library();
            if let Some(i) = self.library.iter().position(|&e| apps::key(&self.apps, &self.settings, e) == focus) {
                self.library_index = i;
            }
        }
        self.refresh();
    }

    /// Source discovery uses the system bus, so never block the remote on it.
    fn scan_inputs(&mut self) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        std::thread::spawn(|| {
            let inputs = controls::inputs();
            crate::send(move |l| {
                l.scanning = false;
                let Some(inputs) = inputs else { return };
                // A long press, dialog or move owns the indices of its snapshot.
                if l.menu.is_some() || l.rename.is_some() || l.moving || l.ok == Some(Press::Pending) {
                    return;
                }
                let mut sources = apps::sources(inputs);
                apps::include_pins(&mut sources, &l.settings);
                if l.apps.iter().filter(|a| a.source.is_some()).eq(sources.iter()) {
                    return;
                }
                let focus = if l.view == View::Library {
                    l.library.get(l.library_index).map(|&entry| apps::key(&l.apps, &l.settings, entry))
                } else {
                    None
                };
                l.apps.retain(|a| a.source.is_none());
                l.apps.extend(sources);
                if let Some(focus) = focus {
                    l.show_library();
                    if let Some(i) = l.library.iter().position(|&e| apps::key(&l.apps, &l.settings, e) == focus) {
                        l.library_index = i;
                    }
                }
                l.refresh();
            });
        });
    }

    fn load_icons(&mut self) {
        self.generation += 1;
        let generation = self.generation;
        let mut jobs: Vec<(String, PathBuf)> = self
            .apps
            .iter()
            .filter(|a| !self.art.contains_key(&a.id) && !a.icon.as_os_str().is_empty())
            .map(|a| (a.id.clone(), apps::art(a, &self.settings).to_path_buf()))
            .collect();
        if jobs.is_empty() {
            return;
        }
        jobs.sort_by_key(|(id, _)| self.settings.favorites.iter().position(|f| f == id).unwrap_or(usize::MAX));
        // The favorites are first in the list. Without favorites, the home screen can need each icon.
        let first = match jobs.iter().filter(|(id, _)| self.settings.is_favorite(id)).count() {
            0 => jobs.len(),
            favorites => favorites,
        };
        self.first_icons = true;
        std::thread::spawn(move || {
            for (i, (id, path)) in jobs.into_iter().enumerate() {
                match crate::icon::load(&path, ICON_SIZE) {
                    Ok(icon) => {
                        let icon = if id == apps::STORE { crate::icon::banner(icon) } else { icon };
                        let shown = crate::send(move |launcher| {
                            if launcher.generation == generation {
                                let on_home = launcher.settings.is_favorite(&id);
                                launcher.art.insert(id, Art::new(icon));
                                if launcher.visible && (on_home || matches!(launcher.view, View::Library | View::Switcher)) {
                                    launcher.refresh();
                                }
                            }
                        });
                        if !shown {
                            return;
                        }
                    }
                    Err(e) => log::info!("launcher: icon {}: {e}", path.display()),
                }
                if i + 1 == first {
                    crate::send(|launcher| {
                        launcher.first_icons = false;
                        launcher.first_frame();
                    });
                }
            }
        });
    }

    fn label(&self, index: usize) -> &str {
        apps::label(&self.apps, &self.settings, index)
    }

    fn app_card(&self, index: usize, checked: bool) -> Card {
        let app = &self.apps[index];
        let mut card = models::card(APP, self.label(index), self.art.get(&app.id), checked);
        card.renamed = self.settings.names.contains_key(&app.id);
        if let Some(source) = app.source {
            card.kind = models::SOURCE;
            card.face = models::NEUTRAL;
            card.light = false;
            let port = apps::port_name(source);
            if port != self.label(index) {
                card.port = port.into();
            }
        }
        card
    }

    fn entry_card(&self, entry: Entry) -> Card {
        match entry {
            Entry::App(i) => self.app_card(i, self.picking && self.settings.is_favorite(&self.apps[i].id)),
            Entry::Folder(f) => models::card(FOLDER, &self.settings.folders[f].0, None, false),
        }
    }

    fn columns(&self) -> usize {
        self.settings.size.columns()
    }

    fn grid(&self) -> bool {
        self.settings.layout == Layout::Grid
    }

    fn apply_style(&mut self) {
        let s = &self.settings;
        let theme = self.ui.global::<Theme>();
        let time = |ms: i64| if s.reduced_motion { 0 } else { ms };
        theme.set_focus(time(160));
        theme.set_scroll(time(220));
        theme.set_slide(time(240));
        self.ui.set_columns(s.size.columns() as i32);
        self.ui.set_clock(s.clock_size as i32);
        self.ui.set_grid(s.layout == Layout::Grid);
    }

    fn apply_look(&mut self) {
        self.apply_style();
        let s = &self.settings;
        let current = self.wallpaper_generation.clone();
        let generation = current.fetch_add(1, std::sync::atomic::Ordering::Relaxed).wrapping_add(1);
        let picture = match s.wallpaper.as_str() {
            name if name.starts_with(PREFIX) => saved::file(&self.data, name).map(Wallpaper::File),
            name => wallpaper::built_in(name).map(Wallpaper::BuiltIn),
        };
        let framing = s.framing.clone();
        self.picture_size = match &picture {
            Some(Wallpaper::File(path)) => wallpaper::size(path),
            _ => None,
        };
        let decoder = self.decoder.clone();
        std::thread::spawn(move || {
            let Ok(_guard) = decoder.lock() else { return };
            // Skip previews that the user passed while the previous picture was rendering.
            if current.load(std::sync::atomic::Ordering::Relaxed) != generation {
                return;
            }
            let result = match picture {
                Some(picture) => picture.load(&framing),
                None => Err(String::from("No picture file")),
            };
            // A missing or damaged wallpaper gives the default wallpaper.
            let error = result.as_ref().err().cloned();
            let result = if error.is_some() { Wallpaper::BuiltIn(wallpaper::DEFAULT).load(&Default::default()) } else { result };
            let result = result.map(|picture| {
                let shade = wallpaper::shade(&picture);
                (picture, shade)
            });
            crate::send(move |launcher| {
                if current.load(std::sync::atomic::Ordering::Relaxed) != generation {
                    return;
                }
                if let Some(e) = error {
                    log::warn!("launcher: wallpaper: {e}");
                    if launcher.view == View::Settings {
                        launcher.toast(if e == wallpaper::TOO_LARGE { wallpaper::TOO_LARGE } else { "Could not open this picture" });
                    }
                }
                if let Ok((picture, shade)) = result {
                    launcher.ui.set_shade(shade);
                    launcher.ui.set_wallpaper(Image::from_rgba8(picture));
                    launcher.ui.set_has_wallpaper(true);
                }
                launcher.first_wallpaper = false;
                launcher.first_frame();
            });
        });
    }

    fn hours24(&self) -> bool {
        match self.settings.clock {
            ClockFormat::Hours12 => false,
            ClockFormat::Hours24 => true,
            ClockFormat::System => SystemSettings::locale_time_format_24_hour().unwrap_or(true),
        }
    }

    fn tick_clock(&mut self, force: bool) {
        let now = clock::now(self.hours24());
        if force || now.minute != self.now.minute {
            let (time, period) = now.time.split_once(' ').unwrap_or((&now.time, ""));
            self.ui.set_time(time.into());
            self.ui.set_period(period.into());
            self.ui.set_date(now.date.as_str().into());
            self.now = now;
        }
    }

    /// The firewall holds back the WiFi for a while after the TV starts.
    fn sync_network(&mut self) {
        let network = controls::network();
        if network != self.network {
            self.network = network;
            self.ui.set_network(network.0);
            self.ui.set_signal(network.1);
        }
    }

    /// Runs one time each second. Nothing draws unless a text changes.
    pub fn tick(&mut self) {
        if self.visible && self.turn_wallpaper() {
            let focused = self.rows.get(self.setting_index).copied();
            self.apply_look();
            if self.view == View::Settings {
                self.keep_focus(focused);
                self.show_settings();
            }
        }
        self.tick_clock(false);
        self.sync_network();
        self.check_closing();
        if self.service.tick() {
            self.service_changed();
        }
        if self.toast_until.is_some_and(|t| Instant::now() > t) {
            self.toast_until = None;
            self.ui.set_toast(SharedString::default());
        }
    }

    fn toast(&mut self, text: &str) {
        self.ui.set_toast(text.into());
        self.toast_until = Some(Instant::now() + toast_time(text));
    }

    // Showing the views.

    fn set_view(&mut self, view: View) {
        self.gear = false;
        self.wifi = false;
        if view == View::Switcher {
            self.update_running();
        }
        if view == View::Library && self.folder == Folder::Top {
            self.scan_inputs();
        }
        self.view = view;
        self.moving = false;
        self.ui.set_view(view as i32);
        self.ui.set_editing(false);
        self.refresh();
    }

    /// Writes all models and texts of the current state to the window.
    fn refresh(&mut self) {
        match self.view {
            View::Home => self.show_shelf(),
            View::Library => self.show_library(),
            View::Settings => self.show_settings(),
            View::Switcher => self.show_switcher(),
        }
        // Home stays visible behind a panel: the dock, or the Library in the Grid layout.
        if self.view == View::Settings {
            if self.grid() {
                self.show_library();
            } else {
                self.show_shelf();
            }
        }
        self.sync_focus();
        self.show_menu();
        self.ui.set_editing(self.moving);
        self.ui.set_hints(slint::ModelRc::new(slint::VecModel::from(self.hints())));
    }

    /// Moving focus never needs to re-sort the library or query a native service.
    fn sync_focus(&mut self) {
        self.ui.set_gear(self.gear);
        self.ui.set_wifi(self.gear && self.wifi);
        self.ui.set_shelf_index(self.shelf_index as i32);
        self.ui.set_library_index(self.library_index as i32);
        self.ui.set_recent_index(self.recent_index as i32);
        self.ui.set_setting_index(self.setting_index as i32);
    }

    /// The key hints. They show only in a mode where a key does something else than usual, or on an empty screen.
    fn hints(&self) -> Vec<Hint> {
        let key = |key: &str, label: &str| Hint { key: key.into(), label: label.into() };
        if self.moving {
            let move_keys = key(if self.view == View::Home { "" } else { "Arrows" }, "Move");
            return vec![move_keys, key("OK", "Done")];
        }
        match self.view {
            View::Library if self.picking => vec![key("OK", "Add or remove"), key("Back", "Save")],
            View::Library if self.library.is_empty() => vec![key("Back", "Return")],
            View::Switcher if self.running.is_empty() => vec![key("Back", "Home")],
            _ => Vec::new(),
        }
    }

    fn show_shelf(&mut self) {
        self.shelf = apps::shelf(&self.apps, &self.settings);
        self.shelf_index = self.shelf_index.min(self.shelf.len().saturating_sub(1));
        let cards = self.shelf.iter().map(|&i| self.app_card(i, false)).collect();
        self.shelf_model.set(cards);
    }

    fn show_library(&mut self) {
        self.library = match (self.picking, self.folder) {
            (true, _) => apps::pick(&self.apps, &self.settings),
            (_, Folder::Top) => apps::library(&self.apps, &self.settings),
            (_, Folder::Named(f)) if f < self.settings.folders.len() => apps::folder(&self.apps, &self.settings, Some(f)),
            (_, Folder::Named(_)) => Vec::new(),
            (_, Folder::Hidden) => apps::folder(&self.apps, &self.settings, None),
        };
        self.library_index = self.library_index.min(self.library.len().saturating_sub(1));
        let cards = self.library.iter().map(|e| self.entry_card(*e)).collect();
        self.library_model.set(cards);
        let (title, note) = match (self.picking, self.folder) {
            (true, _) => {
                let selected = self.settings.favorites.iter().filter(|id| self.apps.iter().any(|a| &a.id == *id)).count();
                (String::from("Choose favorites"), format!("{selected} selected"))
            }
            // In the Grid layout this is the Home screen.
            (_, Folder::Top) if self.grid() => (String::new(), String::new()),
            (_, Folder::Top) => (String::from("Library"), String::new()),
            (_, Folder::Named(f)) => {
                let count = match self.library.len() {
                    1 => String::from("1 app"),
                    n => format!("{n} apps"),
                };
                (self.settings.folders.get(f).map(|(n, _)| n.clone()).unwrap_or_default(), count)
            }
            (_, Folder::Hidden) => (String::from("Hidden apps"), String::from("Hold OK on an app to show it again")),
        };
        let note = if self.library.is_empty() { "Nothing here yet".into() } else { note };
        self.ui.set_library_title(title.into());
        self.ui.set_library_note(note.into());
    }

    fn update_running(&mut self) {
        let mut running = controls::running(&self.apps);
        // Samsung keeps services such as the store demo and the on-screen remote running as visible apps.
        running.retain(|(i, context)| {
            let app = &self.apps[*i];
            app.id != self.package
                // Samsung Home always runs, and the TV starts it again.
                && app.id != crate::service::SAMSUNG_HOME
                && (!app.preload || self.settings.used.contains_key(&app.id))
                && !self.closed.contains(&app.id)
                && !self.closing.iter().any(|closing| closing.id == app.id && closing.process == context.process_id)
        });
        running.sort_by_key(|(i, _)| std::cmp::Reverse(self.settings.used.get(&self.apps[*i].id).copied().unwrap_or(0)));
        self.running = running;
    }

    /// Hides the app at once. `check_closing` makes sure that it ends.
    fn close(&mut self, running: usize) {
        let Some((app, context)) = self.running.get(running) else { return };
        controls::close(context);
        let app = &self.apps[*app];
        self.closing.push(Closing { id: app.id.clone(), process: context.process_id, since: Instant::now(), forced: false });
        if app.preload {
            self.closed.insert(app.id.clone());
        }
        self.update_running();
        self.refresh();
    }

    fn check_closing(&mut self) {
        if self.closing.is_empty() {
            return;
        }
        let running = controls::running(&self.apps);
        let now = Instant::now();
        for mut closing in std::mem::take(&mut self.closing) {
            let state =
                running.iter().find(|(_, c)| c.application_id == closing.id && c.process_id == closing.process).map(|(_, c)| c.state);
            match closing.next(state, self.visible, now) {
                Next::Done => {}
                Next::Wait => self.closing.push(closing),
                Next::Force => {
                    log::info!("launcher: {} still runs as {}", closing.id, closing.process);
                    self.service.close_app(&closing.id, closing.process);
                    closing.forced = true;
                    self.closing.push(closing);
                }
                Next::Reopened => {
                    self.closed.remove(&closing.id);
                }
                Next::Failed => {
                    log::warn!("launcher: {} did not end", closing.id);
                    self.closed.remove(&closing.id);
                    if let Some(app) = self.apps.iter().position(|a| a.id == closing.id) {
                        self.toast(&format!("{} does not close", self.label(app)));
                    }
                    if self.view == View::Switcher {
                        self.update_running();
                        self.refresh();
                    }
                }
            }
        }
    }

    fn show_switcher(&mut self) {
        self.recent_index = self.recent_index.min(self.running.len().saturating_sub(1));
        let cards = self.running.iter().map(|(i, _)| self.app_card(*i, false)).collect();
        self.recent_model.set(cards);
        self.ui.set_recent_note(if self.running.is_empty() { "No apps are running" } else { "" }.into());
    }

    fn setting_rows(&self) -> Vec<Setting> {
        use Setting::*;
        match self.page {
            Page::Root => {
                let mut rows =
                    vec![Open(Page::Wallpaper), Layout, CardSize, ClockSize, Header(""), Open(Page::Preferences), Open(Page::System)];
                // Below Layout, so the Layout row does not move when it changes.
                if !self.grid() {
                    rows.insert(2, Pick);
                }
                rows
            }
            Page::Wallpaper => {
                let mut rows = vec![Wallpaper, Rotate];
                if self.settings.rotating.is_some() {
                    rows.push(Interval);
                }
                // Only the rows that change this picture.
                if let Some(size) = self.picture_size {
                    let framing = &self.settings.framing;
                    let same_shape = wallpaper::same_shape(size);
                    let (horizontal, vertical) = wallpaper::movable(size, framing);
                    let fit = [(!same_shape, Framing), (same_shape || !framing.fit, Zoom), (horizontal, Horizontal), (vertical, Vertical)];
                    rows.push(Header("Picture"));
                    rows.extend(fit.into_iter().filter(|(shown, _)| *shown).map(|(_, row)| row));
                }
                if !self.usb.is_empty() {
                    rows.push(Header("USB"));
                    rows.extend((0..self.usb.len()).map(Usb));
                }
                rows.extend([Header(""), AddLink]);
                if saved::has_list(&self.data) {
                    rows.extend([Refresh, Forget]);
                }
                if !self.saved.is_empty() {
                    rows.push(Open(Page::Remove));
                }
                rows
            }
            Page::Remove => (0..self.saved.len()).map(Saved).collect(),
            Page::Preferences => {
                let mut rows = vec![Sort, RowEnd, Motion, Switcher];
                if self.clock_size() != crate::settings::ClockSize::Off {
                    rows.insert(1, Clock);
                }
                if !self.settings.hidden.is_empty() {
                    rows.push(HiddenApps);
                }
                rows
            }
            Page::System => {
                vec![HomeApp, Header("Launcher"), Export, Import, Version]
            }
        }
    }

    /// The name of the Home app of the TV. The launcher is not in its own list of apps.
    fn home_app(&self) -> String {
        match &self.service.home {
            HomeState::Asking => String::from("Checking…"),
            HomeState::Unavailable(_) => String::new(),
            HomeState::App(id) if *id == self.package => String::from("Launcher"),
            HomeState::App(id) => match self.apps.iter().position(|app| app.id == *id) {
                Some(app) => self.label(app).to_string(),
                None => id.clone(),
            },
        }
    }

    fn wallpaper_label(&self, value: &str) -> String {
        if let Some(built_in) = wallpaper::built_in(value) {
            return built_in.label.into();
        }
        if let Some(name) = value.strip_prefix(PREFIX) {
            return saved::label(name);
        }
        wallpaper::DEFAULT.label.into()
    }

    fn row(&self, setting: Setting) -> SettingRow {
        let s = &self.settings;
        let (kind, label, value, checked, enabled): (i32, &str, String, bool, bool) = match setting {
            Setting::Header(title) => (4, title, String::new(), false, false),
            Setting::Open(Page::Wallpaper) => (5, "Wallpaper", self.wallpaper_label(&s.wallpaper), false, true),
            Setting::Open(page) => (5, page.title(), String::new(), false, true),
            Setting::HomeApp => (5, "Home app", self.home_app(), false, self.service.settings_app().is_some()),
            Setting::Switcher => (0, "Double Home to switch", String::new(), s.switcher, true),
            Setting::Wallpaper => (1, "Wallpaper", self.wallpaper_label(&s.wallpaper), false, true),
            Setting::Rotate => (0, "Rotate wallpapers", String::new(), s.rotating.is_some(), true),
            Setting::Usb(i) => {
                let name = self.usb.get(i).and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
                let label = name.unwrap_or_default().into();
                return SettingRow { kind: 2, label, value: "".into(), checked: false, enabled: true };
            }
            Setting::Layout => (1, "Layout", String::from(if s.layout == Layout::Grid { "Grid" } else { "Dock" }), false, true),
            Setting::CardSize => (
                1,
                "Tile size",
                String::from(match s.size {
                    CardSize::Small => "Small",
                    CardSize::Medium => "Medium",
                    CardSize::Large => "Large",
                }),
                false,
                true,
            ),
            Setting::ClockSize => (
                1,
                "Clock",
                String::from(match self.clock_size() {
                    ClockSize::Large => "Large",
                    ClockSize::Small => "Top bar",
                    ClockSize::Off => "Off",
                }),
                false,
                true,
            ),
            Setting::Clock => (
                1,
                "Time format",
                String::from(match s.clock {
                    ClockFormat::System => "As the TV",
                    ClockFormat::Hours12 => "12 hours",
                    ClockFormat::Hours24 => "24 hours",
                }),
                false,
                true,
            ),
            Setting::RowEnd => (1, "Row ends", String::from(if s.same_row { "Same row" } else { "Next row" }), false, true),
            Setting::Motion => (0, "Reduce motion", String::new(), s.reduced_motion, true),
            Setting::Sort => (
                1,
                "Sort library",
                String::from(match s.sort {
                    Sort::Custom => "Your order",
                    Sort::Name => "Name",
                    Sort::Recent => "Recent use",
                }),
                false,
                true,
            ),
            Setting::HiddenApps => (2, "Hidden apps", format!("{}", s.hidden.len()), false, true),
            Setting::Export => (2, "Export to USB", String::new(), false, true),
            Setting::Import => (2, "Import from USB", String::new(), false, true),
            Setting::Version => (3, "Version", String::from(env!("CARGO_PKG_VERSION")), false, true),
            Setting::Pick => (5, "Choose favorites", String::new(), false, true),
            Setting::Framing => (1, "Framing", String::from(if s.framing.fit { "Fit" } else { "Fill" }), false, true),
            Setting::Zoom => (1, "Zoom", format!("{}%", s.framing.zoom), false, true),
            Setting::Horizontal => (1, "Horizontal", format!("{}%", s.framing.horizontal), false, true),
            Setting::Vertical => (1, "Vertical", format!("{}%", s.framing.vertical), false, true),
            Setting::Interval => (
                1,
                "Change every",
                match s.minutes {
                    60 => String::from("1 hour"),
                    minutes if minutes % 60 == 0 => format!("{} hours", minutes / 60),
                    minutes => format!("{minutes} min"),
                },
                false,
                true,
            ),
            Setting::AddLink => (5, "Add wallpaper from link", String::from(if self.saved_busy { "Loading…" } else { "" }), false, true),
            Setting::Refresh => (2, "Refresh wallpaper list", String::from(if self.saved_busy { "Loading…" } else { "" }), false, true),
            Setting::Forget => (2, "Forget wallpaper list", String::new(), false, true),
            Setting::Saved(i) => {
                let name = self.saved.get(i).map(String::as_str).unwrap_or_default();
                return SettingRow { kind: 2, label: saved::label(name).into(), value: "".into(), checked: false, enabled: true };
            }
        };
        SettingRow { kind, label: label.into(), value: value.into(), checked, enabled }
    }

    /// The Grid layout has no place for the large clock, so Large gives the small clock there.
    fn clock_size(&self) -> ClockSize {
        match self.settings.clock_size {
            ClockSize::Large if self.grid() => ClockSize::Small,
            size => size,
        }
    }

    fn show_settings(&mut self) {
        self.rows = self.setting_rows();
        if matches!(self.rows.get(self.setting_index), None | Some(Setting::Header(_))) {
            self.setting_index = self.rows.iter().position(|r| !matches!(r, Setting::Header(_))).unwrap_or(0);
        }
        let rows = self.rows.iter().map(|r| self.row(*r)).collect();
        self.settings_model.set(rows);
        self.ui.set_setting_index(self.setting_index as i32);
        self.ui.set_panel_title(self.page.title().into());
        let notice = match self.service.fallback_notice() {
            "" if self.page == Page::System => String::from(self.service.problem()),
            text => String::from(text),
        };
        self.ui.set_notice(notice.into());
    }

    fn show_menu(&mut self) {
        match &self.menu {
            Some(menu) => {
                let items = menu.items.iter().map(|(l, _, e)| MenuItem { label: l.as_str().into(), enabled: *e }).collect();
                self.menu_model.set(items);
                let info = menu.info.iter().map(|(name, value)| InfoLine { name: (*name).into(), value: value.as_str().into() });
                self.ui.set_menu_info(ModelRc::new(VecModel::from_iter(info)));
                self.ui.set_menu_title(menu.title.as_str().into());
                self.ui.set_menu_index(self.menu_index as i32);
                self.ui.set_menu_open(true);
            }
            None => self.ui.set_menu_open(false),
        }
    }

    // Opening views.

    /// Shows Home, or the library in the grid layout.
    fn show_home(&mut self, first: bool) {
        self.picking = false;
        self.menu = None;
        if self.rename.take().is_some() {
            self.ui.set_rename_open(false);
            self.ui.invoke_focus_keys();
        }
        if first {
            self.shelf_index = 0;
            self.library_index = 0;
            self.top_index = 0;
        }
        if self.settings.layout == Layout::Grid {
            self.folder = Folder::Top;
            self.set_view(View::Library);
        } else {
            self.set_view(View::Home);
        }
    }

    fn open_library(&mut self, folder: Folder) {
        if self.view == View::Library && self.folder == Folder::Top && folder != Folder::Top {
            self.top_index = self.library_index;
        }
        self.library_index = if folder == Folder::Top { self.top_index } else { 0 };
        self.folder = folder;
        self.set_view(View::Library);
    }

    fn open_settings(&mut self) {
        self.folder = Folder::Top;
        self.history.clear();
        self.page = Page::Root;
        self.setting_index = 0;
        self.service.refresh();
        self.list_wallpapers();
        self.set_view(View::Settings);
    }

    // Events.

    /// The Home key while the launcher is in front. The TV drops a fast second press of Home as a launch request.
    pub fn home_press(&mut self) {
        log::debug!("launcher: Home key");
        self.last_home_key = Some(Instant::now());
        self.home_key();
    }

    /// A launch request for the launcher, which the Home key also sends.
    pub fn home_request(&mut self) {
        if self.last_home_key.is_some_and(|t| t.elapsed() < SAME_PRESS) {
            log::debug!("launcher: the start request repeats the Home key");
            return;
        }
        self.home_key();
    }

    fn home_key(&mut self) {
        let now = Instant::now();
        let twice = self.last_home.is_some_and(|t| now.duration_since(t) < DOUBLE_HOME);
        log::debug!("launcher: Home, second press {twice}, view {:?}", self.view);
        self.last_home = Some(now);
        self.ok = None;
        self.long_press.stop();
        self.reload_apps();
        let first = self.visible && self.view == View::Home && self.menu.is_none();
        if self.picking || self.moving {
            self.save();
        }
        self.menu = None;
        self.picking = false;
        if twice && self.settings.switcher {
            if self.rename.take().is_some() {
                self.ui.set_rename_open(false);
                self.ui.invoke_focus_keys();
            }
            self.recent_index = 0;
            self.set_view(View::Switcher);
            return;
        }

        self.show_home(first);
    }

    pub fn set_visible(&mut self, visible: bool) {
        if visible == self.visible {
            return;
        }
        self.visible = visible;
        if visible {
            self.leaving = false;
            if self.view == View::Library || self.apps.iter().any(|a| a.source.is_some()) {
                self.scan_inputs();
            }
            if self.view == View::Switcher {
                self.update_running();
            }
            self.refresh();
        } else {
            self.ok = None;
            self.long_press.stop();
            // A dialog of the TV also pauses the launcher, and it must keep its view.
            if std::mem::take(&mut self.leaving) {
                self.show_home(true);
            }
        }
    }

    pub fn key_down(&mut self, key: Key) {
        if key == Key::Ok {
            if self.ok.is_some() {
                return;
            }
            if self.can_hold() {
                self.ok = Some(Press::Pending);
                self.long_press.start(slint::TimerMode::SingleShot, LONG_PRESS, || {
                    crate::with(|launcher| {
                        if launcher.ok == Some(Press::Pending) {
                            launcher.ok = Some(Press::Consumed);
                            launcher.hold();
                            controls::play(UiSound::Select);
                        }
                    })
                });
                return;
            }
            self.ok = Some(Press::Consumed);
        } else if self.ok == Some(Press::Pending) {
            self.ok = Some(Press::Consumed);
            self.long_press.stop();
        }
        self.key(key);
    }

    pub fn key_up(&mut self, key: Key) {
        if key != Key::Ok {
            return;
        }
        self.long_press.stop();
        if self.ok.take() == Some(Press::Pending) && self.can_hold() {
            self.key(Key::Ok);
        }
    }

    /// True when OK waits for its release, because a long press opens the options.
    fn can_hold(&self) -> bool {
        self.menu.is_none()
            && self.rename.is_none()
            && !self.moving
            && !self.picking
            && !self.gear
            && match self.view {
                View::Home => self.shelf_index < self.shelf.len(),
                View::Library => matches!(self.library.get(self.library_index), Some(Entry::App(_) | Entry::Folder(_))),
                View::Switcher => self.recent_index < self.running.len(),
                View::Settings => false,
            }
    }

    fn key(&mut self, key: Key) {
        let before = (self.focus(), self.settings.clone());
        self.handle_key(key);
        controls::play(sound(key, before != (self.focus(), self.settings.clone())));
    }

    /// Everything that a key can change on the screen, apart from the settings.
    fn focus(&self) -> impl PartialEq + use<> {
        let indices = [self.shelf_index, self.library_index, self.setting_index, self.recent_index, self.menu_index];
        let modes = [self.gear, self.wifi, self.moving, self.picking, self.menu.is_some(), self.rename.is_some()];
        (self.view, self.folder, self.page, indices, modes)
    }

    fn handle_key(&mut self, key: Key) {
        if self.rename.is_some() {
            if key == Key::Back {
                self.close_rename();
            }
            return;
        }
        let before = self.view;
        let focus_only = !self.moving
            && self.menu.is_none()
            && match key {
                Key::Left | Key::Right => self.view != View::Settings,
                Key::Up | Key::Down => true,
                _ => false,
            };
        if self.menu.is_some() {
            self.menu_key(key);
        } else if self.moving {
            self.move_key(key);
        } else if self.gear {
            match key {
                Key::Down | Key::Back => {
                    self.gear = false;
                    self.wifi = false;
                }
                Key::Left if self.network.0 >= 0 => self.wifi = true,
                Key::Right => self.wifi = false,
                Key::Ok if self.wifi => controls::open_network_settings(),
                Key::Ok => self.open_settings(),
                _ => {}
            }
        } else {
            match self.view {
                View::Home => self.home_view_key(key),
                View::Library => self.library_key(key),
                View::Settings => self.settings_key(key),
                View::Switcher => self.switcher_key(key),
            }
        }
        if key == Key::Ok {
            self.presses += 1;
            self.ui.set_presses(self.presses);
        }
        if self.view == before {
            if focus_only {
                self.sync_focus();
            } else {
                self.refresh();
            }
        }
    }

    fn launch(&mut self, index: usize) {
        let id = self.apps[index].id.clone();
        log::info!("launcher: start {id}");
        // A new start must not end with the old one.
        self.closing.retain(|closing| closing.id != id);
        self.closed.remove(&id);
        self.settings.used.insert(id.clone(), self.now.unix.max(clock::now(true).unix));
        self.save();
        if let Some(source) = self.apps[index].source {
            std::thread::spawn(move || {
                if !controls::switch_to(source) {
                    crate::send(move |l| l.toast(&format!("Could not switch to {}", apps::port_name(source))));
                }
            });
        } else {
            // A failed start shows a dialog of the TV, which must not reset the view.
            self.leaving = controls::open(&id);
        }
    }

    fn home_view_key(&mut self, key: Key) {
        let len = self.shelf.len();
        match key {
            Key::Left => self.shelf_index = wrap(self.shelf_index, -1, len),
            Key::Right => self.shelf_index = wrap(self.shelf_index, 1, len),
            Key::Up => self.gear = true,
            Key::Down => self.open_library(Folder::Top),
            Key::Ok => {
                if let Some(&i) = self.shelf.get(self.shelf_index) {
                    self.launch(i);
                }
            }
            Key::Back => self.shelf_index = 0,
        }
    }

    fn library_key(&mut self, key: Key) {
        let len = self.library.len();
        let i = self.library_index;
        let columns = self.columns();
        match key {
            Key::Left | Key::Right => {
                let delta = if key == Key::Left { -1 } else { 1 };
                self.library_index = if self.settings.same_row { step_in_row(i, delta, columns, len) } else { step(i, delta, len) };
            }
            Key::Up if i < columns => {
                if self.folder == Folder::Top && !self.picking {
                    if self.grid() {
                        self.gear = true;
                    } else {
                        self.top_index = i;
                        self.show_home(false);
                    }
                }
            }
            Key::Up => self.library_index = i - columns,
            Key::Down if i + columns < len => self.library_index = i + columns,
            Key::Down if i / columns < len.saturating_sub(1) / columns => self.library_index = len - 1,
            Key::Down => {}
            Key::Ok => match self.library.get(i).copied() {
                Some(Entry::App(a)) if self.picking => {
                    let id = self.apps[a].id.clone();
                    Settings::toggle(&mut self.settings.favorites, &id);
                }
                Some(Entry::App(a)) => self.launch(a),
                Some(Entry::Folder(f)) => self.open_library(Folder::Named(f)),
                None => {}
            },
            Key::Back if self.picking => {
                self.picking = false;
                self.save();
                self.set_view(View::Settings);
            }
            Key::Back if self.folder == Folder::Hidden => {
                self.folder = Folder::Top;
                self.library_index = self.top_index;
                // The row is gone when no app is hidden now.
                self.setting_index = self.setting_index.min(self.setting_rows().len() - 1);
                self.set_view(View::Settings);
            }
            Key::Back if self.folder != Folder::Top => self.open_library(Folder::Top),
            Key::Back => {
                self.top_index = self.library_index;
                self.show_home(false);
            }
        }
    }

    fn switcher_key(&mut self, key: Key) {
        let len = self.running.len();
        match key {
            Key::Left => self.recent_index = wrap(self.recent_index, -1, len),
            Key::Right => self.recent_index = wrap(self.recent_index, 1, len),
            Key::Ok => {
                if let Some((app, _)) = self.running.get(self.recent_index) {
                    let app = *app;
                    self.show_home(false);
                    self.launch(app);
                }
            }
            Key::Down => {}
            Key::Back | Key::Up => self.show_home(false),
        }
    }

    fn settings_key(&mut self, key: Key) {
        let selectable = |r: &Setting| !matches!(r, Setting::Header(_));
        match key {
            Key::Up => {
                if let Some(i) = self.rows[..self.setting_index].iter().rposition(selectable) {
                    self.setting_index = i;
                }
            }
            Key::Down => {
                if let Some(i) = self.rows.iter().skip(self.setting_index + 1).position(selectable) {
                    self.setting_index += 1 + i;
                }
            }
            Key::Left => self.change(-1),
            Key::Right => self.change(1),
            Key::Ok => self.change(0),
            Key::Back if self.page != Page::Root => {
                if let Some((page, index)) = self.history.pop() {
                    self.page = page;
                    self.setting_index = index;
                }
            }
            Key::Back => self.show_home(false),
        }
    }

    /// Changes the focused setting. `delta` is -1 or 1 for Left and Right, and 0 for OK.
    fn change(&mut self, delta: isize) {
        let Some(setting) = self.rows.get(self.setting_index).copied() else { return };
        let forward = if delta == 0 { 1 } else { delta };
        if let Setting::Open(page) = setting {
            if delta >= 0 {
                self.history.push((self.page, self.setting_index));
                self.page = page;
                self.setting_index = 0;
            }
            return;
        }
        if setting == Setting::HomeApp {
            if let Some(app) = self.service.settings_app().filter(|_| delta >= 0) {
                self.leaving = controls::open(&app);
            }
            return;
        }
        let shown_clock = self.clock_size();
        let s = &mut self.settings;
        match setting {
            Setting::Switcher if delta == 0 => s.switcher = !s.switcher,
            Setting::RowEnd => s.same_row = !s.same_row,
            Setting::Motion if delta == 0 => s.reduced_motion = !s.reduced_motion,
            Setting::ClockSize if s.layout == Layout::Grid => {
                s.clock_size = cycle(&[ClockSize::Small, ClockSize::Off], shown_clock, forward)
            }
            Setting::ClockSize => s.clock_size = cycle(&[ClockSize::Small, ClockSize::Large, ClockSize::Off], s.clock_size, forward),
            Setting::Layout => {
                s.layout = cycle(&[Layout::Shelf, Layout::Grid], s.layout, forward);
                // The page behind the panel changes between the dock and the Library.
                if s.layout == Layout::Grid {
                    self.scan_inputs();
                }
                self.folder = Folder::Top;
                self.library_index = 0;
            }
            Setting::CardSize => s.size = cycle(&[CardSize::Small, CardSize::Medium, CardSize::Large], s.size, forward),
            Setting::Clock => s.clock = cycle(&[ClockFormat::System, ClockFormat::Hours12, ClockFormat::Hours24], s.clock, forward),
            Setting::Sort => s.sort = cycle(&[Sort::Custom, Sort::Name, Sort::Recent], s.sort, forward),
            Setting::Wallpaper => {
                let names = self.wallpaper_names();
                let i = names.iter().position(|name| *name == self.settings.wallpaper).unwrap_or(0);
                return self.choose_wallpaper(names[wrap(i, forward, names.len())].clone());
            }
            Setting::Rotate if delta == 0 => s.rotating = if s.rotating.is_some() { None } else { Some(clock::now(true).unix) },
            Setting::Usb(i) if delta == 0 => {
                let Some(path) = self.usb.get(i).cloned() else { return };
                // The copy takes a moment. Until it is done, Home keeps the old picture.
                return self.saved_job(SavedJob::Usb(path));
            }
            Setting::Framing => s.framing.fit = !s.framing.fit,
            Setting::Zoom => s.framing.zoom = (s.framing.zoom as isize + forward * 10).clamp(100, 200) as u32,
            Setting::Horizontal => s.framing.horizontal = (s.framing.horizontal as isize + forward * 10).clamp(0, 100) as u32,
            Setting::Vertical => s.framing.vertical = (s.framing.vertical as isize + forward * 10).clamp(0, 100) as u32,
            Setting::Interval => {
                s.minutes = cycle(&[1, 5, 15, 30, 60, 120, 360, 1440], s.minutes, forward);
                s.rotating = Some(clock::now(true).unix);
            }
            Setting::AddLink if delta == 0 && self.saved_busy => return self.toast("Wait for the current download"),
            Setting::AddLink if delta == 0 => return self.open_link(),
            Setting::Refresh if delta == 0 => return self.saved_job(SavedJob::Refresh),
            Setting::Forget if delta == 0 && self.saved_busy => return self.toast("Wait for the current download"),
            Setting::Forget if delta == 0 => {
                return self.confirm("Forget the wallpaper list?", "Forget the list", Action::Forget);
            }
            Setting::Saved(i) if delta == 0 => {
                let Some(name) = self.saved.get(i).cloned() else { return };
                let title = format!("Remove {}?", saved::label(&name));
                return self.confirm(&title, "Remove the wallpaper", Action::RemoveWallpaper(name));
            }
            Setting::HiddenApps if delta == 0 => {
                if self.grid() {
                    self.top_index = self.library_index;
                }
                return self.open_library(Folder::Hidden);
            }
            Setting::Export if delta == 0 => return self.ask_export(),
            Setting::Import if delta == 0 => return self.ask_import(),
            Setting::Pick if delta == 0 => {
                self.picking = true;
                self.library_index = 0;
                return self.set_view(View::Library);
            }
            _ => return,
        }
        self.save();
        if matches!(setting, Setting::Framing | Setting::Zoom | Setting::Horizontal | Setting::Vertical) {
            self.apply_look();
        } else {
            self.apply_style();
        }
        self.keep_focus(Some(setting));
        self.tick_clock(true);
    }

    /// Follows the focused setting when a change adds or removes the rows above it.
    fn keep_focus(&mut self, focused: Option<Setting>) {
        if let Some(i) = self.setting_rows().iter().position(|row| Some(*row) == focused) {
            self.setting_index = i;
        }
    }

    fn list_wallpapers(&mut self) {
        self.saved = saved::names(&self.data);
        self.usb = wallpaper::usb_images();
    }

    /// The built-in wallpapers, then the saved wallpapers. The rotation has the same order.
    fn wallpaper_names(&self) -> Vec<String> {
        let built_in = wallpaper::BUILT_IN.iter().map(|built_in| String::from(built_in.name));
        built_in.chain(self.saved.iter().map(|n| format!("{PREFIX}{n}"))).collect()
    }

    /// Shows a wallpaper. The rotation continues from it after the full time.
    fn choose_wallpaper(&mut self, name: String) {
        self.settings.wallpaper = name;
        if let Some(since) = &mut self.settings.rotating {
            *since = clock::now(true).unix;
        }
        self.save();
        self.apply_look();
    }

    /// Goes to the next wallpaper of the rotation when its time comes. Gives true when the wallpaper changed.
    fn turn_wallpaper(&mut self) -> bool {
        let Some(since) = self.settings.rotating else { return false };
        let Some((steps, since)) = wallpaper::turn(since, clock::now(true).unix, self.settings.minutes) else { return false };
        let names = self.wallpaper_names();
        let i = names.iter().position(|name| *name == self.settings.wallpaper).unwrap_or(0);
        let next = names[(i + steps) % names.len()].clone();
        let changed = next != self.settings.wallpaper;
        self.settings.wallpaper = next;
        self.settings.rotating = Some(since);
        self.save();
        changed
    }

    fn open_link(&mut self) {
        self.rename = Some(Target::Link);
        self.ui.set_rename_title("Wallpaper or wallpaper list link".into());
        self.ui.set_rename_hint("A wallpaper, or a text file with one wallpaper link on each line. HTTPS only.".into());
        self.ui.set_rename_text(self.link.as_str().into());
        self.ui.set_rename_open(true);
    }

    /// Runs a job of the saved wallpapers off the event loop.
    fn saved_job(&mut self, job: SavedJob) {
        if self.saved_busy {
            return self.toast("Wait for the current download");
        }
        self.saved_busy = true;
        if self.view == View::Settings {
            self.show_settings();
        }
        let (data, decoder) = (self.data.clone(), self.decoder.clone());
        let keep: Vec<String> = self.settings.wallpaper.strip_prefix(PREFIX).map(String::from).into_iter().collect();
        std::thread::spawn(move || {
            let fetch = &crate::download::fetch;
            let result = match &job {
                SavedJob::Link(url) => saved::add(&data, url, &keep, fetch, &decoder),
                SavedJob::Refresh => saved::refresh(&data, &keep, fetch, &decoder),
                SavedJob::Usb(path) => saved::copy(&data, path, &decoder).map(Outcome::Saved),
            };
            crate::send(move |l| l.saved_done(result));
        });
    }

    fn saved_done(&mut self, result: Result<Outcome, &'static str>) {
        self.saved_busy = false;
        match result {
            Ok(Outcome::Saved(name)) => {
                self.link.clear();
                self.saved = saved::names(&self.data);
                self.choose_wallpaper(format!("{PREFIX}{name}"));
                self.toast("Wallpaper saved");
            }
            Ok(Outcome::List { saved, failed }) => {
                self.link.clear();
                if self.settings.wallpaper.starts_with(PREFIX) {
                    self.apply_look();
                }
                let wallpapers = if saved == 1 { "wallpaper" } else { "wallpapers" };
                match failed {
                    0 => self.toast(&format!("{saved} {wallpapers} up to date")),
                    _ => self.toast(&format!("{saved} {wallpapers} up to date, {failed} failed. The old copies stay")),
                }
            }
            Err(e) => self.toast(e),
        }
        self.list_wallpapers();
        if self.view == View::Settings {
            self.show_settings();
        }
    }

    /// Asks before an action that replaces or removes something. Cancel has the focus.
    fn confirm(&mut self, title: &str, yes: &str, action: Action) {
        let items = vec![(String::from("Cancel"), Action::Cancel, true), (String::from(yes), action, true)];
        self.open_menu(title.to_string(), Target::Settings, items);
    }

    fn forget(&mut self) {
        if self.saved_busy {
            return self.toast("Wait for the current download");
        }
        if !saved::forget(&self.data) {
            return self.toast("Could not forget the wallpaper list");
        }
        self.toast("The wallpaper list is forgotten. Its wallpapers stay");
        self.setting_index = self.setting_index.min(self.setting_rows().len().saturating_sub(1));
        self.show_settings();
    }

    /// Removes a saved wallpaper. A selection of it changes to the default wallpaper.
    fn remove_wallpaper(&mut self, name: &str) {
        if self.saved_busy {
            return self.toast("Wait for the current download");
        }
        let name = name.to_string();
        if !saved::remove(&self.data, &name) {
            return self.toast("Could not remove this wallpaper");
        }
        if self.settings.wallpaper == format!("{PREFIX}{name}") {
            self.choose_wallpaper(String::from(wallpaper::DEFAULT.name));
        }
        self.list_wallpapers();
        if self.saved.is_empty()
            && let Some((page, index)) = self.history.pop()
        {
            self.page = page;
            self.setting_index = index;
        }
        self.setting_index = self.setting_index.min(self.setting_rows().len().saturating_sub(1));
        self.toast("Wallpaper removed");
        self.show_settings();
    }

    fn backup_file() -> Option<PathBuf> {
        wallpaper::usb_roots().into_iter().next().map(|root| root.join("tizenforge").join(crate::settings::FILE))
    }

    fn ask_export(&mut self) {
        let Some(file) = Self::backup_file() else { return self.toast("Connect a USB stick first") };
        if file.exists() {
            return self.confirm("Replace the file on USB?", "Replace the file", Action::Export);
        }
        self.export();
    }

    fn export(&mut self) {
        let Some(file) = Self::backup_file() else { return self.toast("Connect a USB stick first") };
        let result = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&file, self.settings.text()));
        match result {
            Ok(()) => self.toast("Exported to tizenforge/launcher.conf on the USB stick"),
            Err(e) => {
                log::warn!("launcher: export {}: {e}", file.display());
                self.toast(&format!("Export failed. {}", usb_error(&e)));
            }
        }
    }

    fn ask_import(&mut self) {
        let Some(file) = Self::backup_file() else { return self.toast("Connect a USB stick first") };
        if !file.exists() {
            return self.toast("The USB stick has no tizenforge/launcher.conf");
        }
        self.confirm("Replace your layout?", "Import and replace", Action::Import);
    }

    /// Replaces the settings with the file on the USB stick. The old settings stay in `launcher.conf.bak`.
    fn import(&mut self) {
        let Some(file) = Self::backup_file() else { return self.toast("Connect a USB stick first") };
        let text = match std::fs::read(&file) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e) => {
                log::warn!("launcher: import {}: {e}", file.display());
                return self.toast(&format!("Import failed. {}", usb_error(&e)));
            }
        };
        if let Err(e) = self.settings.save(&self.data.join(crate::settings::BACKUP)) {
            log::error!("launcher: settings backup: {e}");
            return self.toast("Import stopped. The launcher could not keep a copy of the current settings");
        }
        let used = std::mem::take(&mut self.settings.used);
        let icons = std::mem::take(&mut self.settings.banners);
        self.settings = Settings::parse(&text);
        let now = &self.settings.banners;
        for id in icons.iter().chain(now).filter(|id| icons.contains(id) != now.contains(id)) {
            self.art.remove(id);
        }
        self.settings.used.extend(used);
        apps::include_pins(&mut self.apps, &self.settings);
        self.save();
        self.apply_look();
        self.load_icons();
        self.tick_clock(true);
        self.toast("Imported the settings from the USB stick");
    }

    // Options of a card: the menu after a long press of OK.

    fn hold(&mut self) {
        let target = match self.view {
            View::Home => match self.shelf.get(self.shelf_index) {
                Some(&i) => Target::App(i),
                _ => return,
            },
            View::Library => match self.library.get(self.library_index) {
                Some(Entry::App(i)) => Target::App(*i),
                Some(Entry::Folder(f)) => Target::Folder(*f),
                _ => return,
            },
            View::Switcher if self.recent_index < self.running.len() => Target::Running(self.recent_index),
            _ => return,
        };
        let removable = self.service.can_remove();
        let s = &self.settings;
        let library = self.view == View::Library;
        let (title, items) = match target {
            Target::App(i) => {
                let app = &self.apps[i];
                let favorite = s.is_favorite(&app.id);
                let hidden = s.is_hidden(&app.id);
                let mut items = Vec::new();
                let mut add = |name: &str, action| items.push((name.to_owned(), action, true));
                if hidden {
                    add("Show in Library", Action::Hide);
                } else {
                    if (self.view == View::Home && self.shelf.len() > 1) || (library && self.folder == Folder::Top) {
                        add("Move", Action::Move);
                    }
                    if !self.grid() {
                        add(if favorite { "Remove from Home" } else { "Add to Home" }, Action::Favorite);
                    }
                    if library {
                        match (s.folder_of(&app.id).is_some(), s.folders.len()) {
                            (false, 0) => add("New folder", Action::NewFolder),
                            (false, _) => add("Add to folder", Action::ChooseFolder),
                            (true, folders) => {
                                add("Remove from folder", Action::ToFolder(None));
                                if folders > 1 {
                                    add("Move to another folder", Action::ChooseFolder);
                                }
                            }
                        }
                    }
                    // Only an HDMI input has a generic name. An app keeps the name of its developer.
                    if app.source.is_some() {
                        add("Rename", Action::Rename);
                    }
                    if app.square.is_some() {
                        add(if s.banners.contains(&app.id) { "Show icon" } else { "Show banner" }, Action::Picture);
                    }
                    if library {
                        add("Hide", Action::Hide);
                    }
                }
                if app.source.is_none() {
                    add("App info", Action::Info);
                }
                if app.source.is_none() && !app.preload && removable {
                    add("Uninstall", Action::Uninstall);
                }
                (self.label(i).to_string(), items)
            }
            Target::Folder(f) => {
                let items = vec![
                    (String::from("Move"), Action::Move, true),
                    (String::from("Rename"), Action::Rename, true),
                    (String::from("Ungroup"), Action::Ungroup, true),
                ];
                (s.folders[f].0.clone(), items)
            }
            Target::Running(r) => {
                let app = self.running[r].0;
                (self.label(app).to_string(), vec![(String::from("Close app"), Action::Close, true)])
            }
            Target::Link | Target::Settings => return,
        };
        self.open_menu(title, target, items);
        self.refresh();
    }

    fn open_menu(&mut self, title: String, target: Target, items: Vec<(String, Action, bool)>) {
        self.menu_index = items.iter().position(|(_, _, enabled)| *enabled).unwrap_or(0);
        self.menu = Some(Menu { title, target, info: Vec::new(), items });
    }

    fn menu_key(&mut self, key: Key) {
        let Some(menu) = &self.menu else { return };
        let len = menu.items.len();
        match key {
            Key::Up => {
                if let Some(i) = menu.items[..self.menu_index].iter().rposition(|i| i.2) {
                    self.menu_index = i;
                }
            }
            Key::Down => {
                if let Some(i) = menu.items.iter().skip(self.menu_index + 1).position(|i| i.2) {
                    self.menu_index = (self.menu_index + 1 + i).min(len - 1);
                }
            }
            Key::Back => self.menu = None,
            Key::Ok => {
                let target = menu.target;
                let (_, action, enabled) = menu.items[self.menu_index].clone();
                if enabled {
                    self.menu = None;
                    self.act(target, action);
                }
            }
            _ => {}
        }
    }

    fn act(&mut self, target: Target, action: Action) {
        match (target, action) {
            (Target::Running(i), Action::Close) => {
                return self.close(i);
            }
            (_, Action::Move) => self.moving = true,
            (Target::App(i), Action::Favorite) => {
                let id = self.apps[i].id.clone();
                Settings::toggle(&mut self.settings.favorites, &id);
            }
            (Target::App(i), Action::Hide) => {
                let id = self.apps[i].id.clone();
                Settings::toggle(&mut self.settings.hidden, &id);
                if self.settings.is_hidden(&id) {
                    self.settings.favorites.retain(|f| *f != id);
                    self.toast("Settings → Preferences shows the hidden apps");
                }
            }
            (Target::App(i), Action::ChooseFolder) => {
                let current = self.settings.folder_of(&self.apps[i].id);
                let folders = self.settings.folders.iter().enumerate().filter(|(f, _)| Some(*f) != current);
                let mut items: Vec<(String, Action, bool)> =
                    folders.map(|(_, (name, _))| (name.clone(), Action::ToFolder(Some(name.clone())), true)).collect();
                items.push((String::from("New folder"), Action::NewFolder, true));
                let title = format!("Folder for {}", self.label(i));
                return self.open_menu(title, target, items);
            }
            (Target::App(i), Action::ToFolder(name)) => {
                let id = self.apps[i].id.clone();
                self.settings.move_to_folder(&id, name.as_deref());
            }
            (Target::App(i), Action::NewFolder) => {
                let id = self.apps[i].id.clone();
                let name = self.settings.new_folder_name();
                self.settings.move_to_folder(&id, Some(&name));
                if let Some(f) = self.settings.folders.iter().position(|(n, _)| *n == name) {
                    return self.open_rename(Target::Folder(f), name);
                }
            }
            (Target::App(i), Action::Rename) => {
                let label = self.label(i).to_string();
                return self.open_rename(target, label);
            }
            (Target::Folder(f), Action::Rename) => {
                let name = self.settings.folders[f].0.clone();
                return self.open_rename(target, name);
            }
            (Target::Folder(f), Action::Ungroup) => {
                let key = format!("folder:{}", self.settings.folders[f].0);
                self.settings.order.retain(|o| *o != key);
                self.settings.folders.remove(f);
            }
            (Target::App(i), Action::Picture) => {
                let id = self.apps[i].id.clone();
                Settings::toggle(&mut self.settings.banners, &id);
                self.art.remove(&id);
                self.load_icons();
            }
            (Target::App(i), Action::Info) => {
                let info = apps::details(&self.apps[i], &apps::version(&self.apps[i].package));
                self.open_menu(self.label(i).to_string(), target, vec![(String::from("Close"), Action::Cancel, true)]);
                if let Some(menu) = &mut self.menu {
                    menu.info = info;
                }
                return;
            }
            (Target::App(i), Action::Uninstall) => {
                let package = self.apps[i].package.clone();
                self.service.remove(&package);
                let text = self.service.removal.take().unwrap_or_else(|| String::from("Confirm the removal on the TV"));
                return self.toast(&text);
            }
            (Target::Settings, Action::Import) => return self.import(),
            (Target::Settings, Action::Export) => return self.export(),
            (Target::Settings, Action::Forget) => return self.forget(),
            (Target::Settings, Action::RemoveWallpaper(name)) => return self.remove_wallpaper(&name),
            _ => return,
        }
        self.save();
    }

    fn open_rename(&mut self, target: Target, text: String) {
        self.save();
        self.rename = Some(target);
        self.ui.set_rename_title("Rename".into());
        let hint = match target {
            Target::App(_) => "An empty name gives the name from the TV",
            _ => "",
        };
        self.ui.set_rename_hint(hint.into());
        self.ui.set_rename_text(text.into());
        self.ui.set_rename_open(true);
    }

    fn close_rename(&mut self) {
        self.rename = None;
        self.ui.set_rename_open(false);
        self.ui.invoke_focus_keys();
        self.refresh();
    }

    pub fn renamed(&mut self, text: &str) {
        let text = text.trim();
        if self.rename == Some(Target::Link) {
            self.close_rename();
            if !text.is_empty() {
                self.link = text.chars().take(4096).collect();
                match saved::link(text) {
                    Ok(url) => self.saved_job(SavedJob::Link(url)),
                    Err(e) => self.toast(e),
                }
            }
            return;
        }
        match self.rename {
            Some(Target::App(i)) => {
                let id = self.apps[i].id.clone();
                if text.is_empty() || text == self.apps[i].label {
                    self.settings.names.remove(&id);
                } else {
                    self.settings.names.insert(id, text.to_string());
                }
            }
            Some(Target::Folder(f)) if text == self.settings.folders[f].0 => {}
            Some(Target::Folder(_)) if text.is_empty() => self.toast("A folder needs a name"),
            Some(Target::Folder(_)) if self.settings.folders.iter().any(|(n, _)| n == text) => {
                self.toast(&format!("The folder {text} exists already"))
            }
            Some(Target::Folder(f)) => {
                let old = format!("folder:{}", self.settings.folders[f].0);
                let new = format!("folder:{text}");
                self.settings.order.iter_mut().filter(|o| **o == old).for_each(|o| *o = new.clone());
                self.settings.folders[f].0 = text.to_string();
            }
            _ => {}
        }
        self.save();
        self.close_rename();
    }

    // Move mode.

    fn move_key(&mut self, key: Key) {
        let delta: isize = match key {
            Key::Left => -1,
            Key::Right => 1,
            Key::Up if self.view == View::Library => -(self.columns() as isize),
            Key::Down if self.view == View::Library => self.columns() as isize,
            Key::Ok | Key::Back => {
                self.moving = false;
                return self.save();
            }
            _ => return,
        };
        match self.view {
            View::Home => {
                let Some(&i) = self.shelf.get(self.shelf_index) else { return };
                let favorites = &mut self.settings.favorites;
                let Some(from) = favorites.iter().position(|f| *f == self.apps[i].id) else { return };
                // The shelf skips favorites that are not installed, so the next shelf app is the swap partner.
                let target = (self.shelf_index as isize + delta).clamp(0, self.shelf.len() as isize - 1) as usize;
                let Some(&j) = self.shelf.get(target) else { return };
                let Some(to) = favorites.iter().position(|f| *f == self.apps[j].id) else { return };
                favorites.swap(from, to);
                self.shelf_index = target;
            }
            View::Library => {
                let movable = self.library.iter().take_while(|e| matches!(e, Entry::App(_) | Entry::Folder(_))).count();
                let to = (self.library_index as isize + delta).clamp(0, movable as isize - 1) as usize;
                if to == self.library_index {
                    return;
                }
                let mut keys: Vec<String> = self.library[..movable].iter().map(|e| apps::key(&self.apps, &self.settings, *e)).collect();
                let key = keys.remove(self.library_index);
                keys.insert(to, key);
                self.settings.order = keys;
                self.library_index = to;
                if self.settings.sort != Sort::Custom {
                    self.settings.sort = Sort::Custom;
                    self.toast("The Library sort is now Your order");
                }
            }
            _ => {}
        }
    }

    /// A service answer can change the settings page.
    pub fn service_changed(&mut self) {
        if let Some(text) = self.service.removal.take() {
            self.toast(&text);
            self.reload_apps();
        }
        if self.view == View::Settings {
            self.show_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_cycles_over_its_own_tiles() {
        assert_eq!(step_in_row(5, 1, 6, 15), 0);
        assert_eq!(step_in_row(6, -1, 6, 15), 11);
        assert_eq!(step_in_row(14, 1, 6, 15), 12, "a short last row");
        assert_eq!(step_in_row(0, 1, 6, 0), 0, "an empty Library");
    }

    #[test]
    fn a_closed_app_gets_time_and_then_ends() {
        let since = Instant::now();
        let mut closing = Closing { id: "org.example.app".into(), process: 7, since, forced: false };
        let background = Some(AppState::Background);
        assert_eq!(closing.next(background, true, since), Next::Wait);
        assert_eq!(closing.next(None, true, since), Next::Done);
        assert_eq!(closing.next(background, true, since + CLOSE_GRACE), Next::Force);
        closing.forced = true;
        assert_eq!(closing.next(background, true, since + CLOSE_GRACE), Next::Wait);
        assert_eq!(closing.next(background, true, since + CLOSE_LIMIT), Next::Failed);
        assert_eq!(closing.next(Some(AppState::Foreground), false, since + CLOSE_GRACE), Next::Reopened);
    }

    #[test]
    fn a_key_without_an_effect_sounds_blocked() {
        assert!(matches!(sound(Key::Right, true), UiSound::Move));
        assert!(matches!(sound(Key::Right, false), UiSound::Blocked));
        assert!(matches!(sound(Key::Back, true), UiSound::Back));
        assert!(matches!(sound(Key::Ok, false), UiSound::Select));
    }
}
