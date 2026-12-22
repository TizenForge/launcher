//! The installed apps and how the settings arrange them into the shelf, the library and its folders.
use crate::settings::{Settings, Sort};
use std::path::{Path, PathBuf};
use tizenforge_packages::{ApplicationManager, PackageManager};
use tizenforge_system::{Input, InputSource};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    pub id: String,
    pub package: String,
    pub label: String,
    pub source: Option<InputSource>,
    pub android: Option<String>,
    pub icon: PathBuf,
    /// The square icon beside the banner. TizenForge apps and newer ATL wrappers have one.
    pub square: Option<PathBuf>,
    /// The app is part of the TV firmware. The library shows only the ones in `TV_APPS`.
    pub preload: bool,
}

/// The Samsung app store. Its square icon contains the name, so the tile shows the icon as a banner.
pub const STORE: &str = "com.samsung.tv.store";

/// The firmware apps that a person can use, with their names. The firmware marks about 170 apps as visible, but most of
/// them are internal parts, tests and hotel tools with labels such as "App".
const TV_APPS: [(&str, &str); 5] = [
    (STORE, "Apps"),
    ("com.samsung.tv.cobalt-yt", "YouTube"),
    ("com.samsung.tv.mycontents", "My Contents"),
    ("org.tizen.emanual-app", "E-Manual"),
    (crate::service::SAMSUNG_HOME, "Samsung Home"),
];

fn tv_app(id: &str) -> Option<&'static str> {
    TV_APPS.iter().find(|(known, _)| *known == id).map(|(_, name)| *name)
}

/// The icons of the apps in the system image are pictures of the Tizen SDK, such as the word TIZEN.
fn placeholder(icon: &Path) -> bool {
    icon.starts_with("/usr/apps") || icon.starts_with("/usr/share/icons")
}

/// The apps that the user can start, without the launcher itself. The labels are the ones of the TV.
pub fn installed(own_package: &str) -> Vec<App> {
    let apps = ApplicationManager::installed_applications().unwrap_or_else(|e| {
        log::error!("launcher: installed apps: {e}");
        Vec::new()
    });
    let mut apps: Vec<App> = apps
        .into_iter()
        .filter(|a| !a.is_no_display && a.package_id != own_package)
        .map(|a| {
            let label = if let Some(name) = tv_app(&a.application_id) {
                name.into()
            } else if a.label.trim().is_empty() {
                a.application_id.rsplit('.').next().unwrap_or(&a.application_id).to_string()
            } else {
                a.label
            };
            let android = a.metadata.get("http://tizenforge.github.io/metadata/apk.package").cloned();
            let (icon, square) = pictures(a.icon_path);
            App {
                source: None,
                android,
                id: a.application_id,
                package: a.package_id,
                label,
                icon: if a.is_preload && placeholder(&icon) { PathBuf::new() } else { icon },
                square,
                preload: a.is_preload,
            }
        })
        .collect();
    apps.sort_by_key(|a| a.label.to_lowercase());
    apps
}

/// The version of a package. Empty when the TV gives none.
pub fn version(package: &str) -> String {
    match PackageManager::package(package) {
        Ok(package) => package.map(|package| package.version).unwrap_or_default(),
        Err(e) => {
            log::warn!("launcher: version of {package}: {e}");
            String::new()
        }
    }
}

/// The lines of the page "App info": a name and a value. Two apps can have the same label, but never the same ID.
pub fn details(app: &App, version: &str) -> Vec<(&'static str, String)> {
    let android = app.android.clone().filter(|android| *android != app.package);
    [
        ("Version", Some(version.to_string()).filter(|version| !version.is_empty())),
        ("App ID", Some(app.id.clone())),
        ("Package", Some(app.package.clone())),
        ("Android app", android),
        ("Origin", Some(String::from(if app.preload { "Part of the TV" } else { "Installed" }))),
    ]
    .into_iter()
    .filter_map(|(name, value)| Some((name, value?)))
    .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    App(usize),
    Folder(usize),
}

pub fn port_name(source: InputSource) -> String {
    match source {
        InputSource::Tv => "Live TV".into(),
        InputSource::Hdmi(port) => format!("HDMI {port}"),
        InputSource::Other(_) => unreachable!("only TV and HDMI are launch targets"),
    }
}

/// The prefix of the ID of a TV input.
pub const SOURCE: &str = "source:";

fn device(source: InputSource, name: Option<String>) -> App {
    let port = port_name(source);
    let id = format!("{SOURCE}{}", port.replace(' ', ""));
    App {
        id,
        label: name.filter(|s| !s.trim().is_empty()).unwrap_or(port),
        source: Some(source),
        android: None,
        package: String::new(),
        icon: PathBuf::new(),
        square: None,
        preload: false,
    }
}

/// The main picture and the square icon. The icon of the package can be the square one, with the banner `<id>-banner.png`
/// beside it.
fn pictures(icon: PathBuf) -> (PathBuf, Option<PathBuf>) {
    let banner = icon.file_stem().and_then(|s| s.to_str()).map(|stem| icon.with_file_name(format!("{stem}-banner.png")));
    match banner.filter(|p| p.is_file()) {
        Some(banner) => (banner, Some(icon)),
        None => {
            let square = square(&icon).filter(|p| p.is_file());
            (icon, square)
        }
    }
}

/// ATL puts `<id>-icon.png` beside the banner `<id>.png`.
pub fn square(icon: &Path) -> Option<PathBuf> {
    let stem = icon.file_stem()?.to_str()?;
    if stem.ends_with("-icon") {
        return None;
    }
    Some(icon.with_file_name(format!("{stem}-icon.png")))
}

/// The picture that the tile of the app shows: the square icon, or the banner when the user chose it or no icon exists.
pub fn art<'a>(app: &'a App, s: &Settings) -> &'a Path {
    match &app.square {
        Some(square) if !s.banners.contains(&app.id) => square,
        _ => &app.icon,
    }
}

/// The port is the identity. Switching off a box must not remove its shortcut.
pub fn include_pins(apps: &mut Vec<App>, settings: &Settings) {
    for source in std::iter::once(InputSource::Tv).chain((1..=4).map(InputSource::Hdmi)) {
        let app = device(source, None);
        if settings.is_favorite(&app.id) && find(apps, &app.id).is_none() {
            apps.push(app);
        }
    }
}

pub fn sources(inputs: Vec<Input>) -> Vec<App> {
    inputs
        .into_iter()
        .filter(|input| match input.source {
            InputSource::Hdmi(_) => input.connected,
            InputSource::Tv => true,
            InputSource::Other(_) => false,
        })
        .map(|i| device(i.source, i.name.or(i.detected_name)))
        .collect()
}

pub fn label<'a>(apps: &'a [App], s: &'a Settings, index: usize) -> &'a str {
    let app = &apps[index];
    s.names.get(&app.id).map_or(app.label.as_str(), String::as_str)
}

fn find(apps: &[App], id: &str) -> Option<usize> {
    apps.iter().position(|a| a.id == id)
}

/// Seed the shelf once. Match the Android package, since display names vary
/// between installations. Never pin a missing app.
pub fn initial_favorites(apps: &[App], settings: &Settings) -> Vec<String> {
    const MEDIA: [&str; 5] =
        ["org.smarttube.stable", "org.jellyfin.androidtv", "com.limelight", "org.schabi.newpipe", "com.github.damontecres.wholphin"];
    let mut candidates: Vec<_> = apps.iter().filter(|a| a.source.is_none() && !a.preload && !settings.is_hidden(&a.id)).collect();
    candidates.sort_by_key(|app| {
        let rank = MEDIA.iter().position(|&id| Some(id) == app.android.as_deref());
        (rank.unwrap_or(MEDIA.len()), app.icon.as_os_str().is_empty(), app.android.is_none())
    });
    candidates.into_iter().take(5).map(|a| a.id.clone()).collect()
}

/// The favorites that are still installed, in the order of the user.
pub fn shelf(apps: &[App], s: &Settings) -> Vec<usize> {
    s.favorites.iter().filter(|id| !s.is_hidden(id)).filter_map(|id| find(apps, id)).collect()
}

/// The key of an entry in the custom order.
pub fn key(apps: &[App], s: &Settings, entry: Entry) -> String {
    match entry {
        Entry::App(i) => apps[i].id.clone(),
        Entry::Folder(f) => format!("folder:{}", s.folders[f].0),
    }
}

/// The apps in folder `f`, or the hidden apps when `f` is None, sorted by the sort order of the user.
pub fn folder(apps: &[App], s: &Settings, f: Option<usize>) -> Vec<Entry> {
    let mut entries: Vec<Entry> = match f {
        Some(f) => s.folders[f].1.iter().filter_map(|id| find(apps, id)).map(Entry::App).collect(),
        None => (0..apps.len()).filter(|&i| s.is_hidden(&apps[i].id)).map(Entry::App).collect(),
    };
    sort(apps, s, &mut entries);
    entries
}

fn loose(apps: &[App], s: &Settings, i: usize) -> bool {
    !s.is_hidden(&apps[i].id) && s.folder_of(&apps[i].id).is_none()
}

fn listed(app: &App) -> bool {
    !app.preload || tv_app(&app.id).is_some()
}

/// The top level of the library: the installed apps outside folders and the folders.
pub fn library(apps: &[App], s: &Settings) -> Vec<Entry> {
    let mut entries: Vec<Entry> = (0..apps.len()).filter(|&i| listed(&apps[i]) && loose(apps, s, i)).map(Entry::App).collect();
    entries.extend((0..s.folders.len()).filter(|&f| s.folders[f].1.iter().any(|id| find(apps, id).is_some())).map(Entry::Folder));
    sort(apps, s, &mut entries);
    entries
}

/// The favorites picker: the apps by name.
pub fn pick(apps: &[App], s: &Settings) -> Vec<Entry> {
    (0..apps.len()).filter(|&i| !s.is_hidden(&apps[i].id) && listed(&apps[i])).map(Entry::App).collect()
}

fn sort(apps: &[App], s: &Settings, entries: &mut [Entry]) {
    let name = |e: &Entry| match *e {
        Entry::App(i) => label(apps, s, i).to_lowercase(),
        Entry::Folder(f) => s.folders[f].0.to_lowercase(),
    };
    let used = |e: &Entry| match *e {
        Entry::App(i) => s.used.get(&apps[i].id).copied().unwrap_or(0),
        Entry::Folder(f) => s.folders[f].1.iter().filter_map(|id| s.used.get(id)).copied().max().unwrap_or(0),
    };
    match s.sort {
        Sort::Name => entries.sort_by_cached_key(name),
        Sort::Recent => entries.sort_by_cached_key(|e| (std::cmp::Reverse(used(e)), name(e))),
        Sort::Custom => entries.sort_by_cached_key(|e| {
            let k = key(apps, s, *e);
            (s.order.iter().position(|o| *o == k).unwrap_or(usize::MAX), name(e))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, label: &str) -> App {
        App {
            source: None,
            android: None,
            id: id.into(),
            package: id.into(),
            label: label.into(),
            icon: PathBuf::new(),
            square: None,
            preload: false,
        }
    }

    fn apps() -> Vec<App> {
        vec![app("a", "Alpha"), app("b", "Beta"), app("c", "Gamma"), app("d", "Delta")]
    }

    fn input(source: InputSource, connected: bool) -> Input {
        Input { source, connected, name: None, detected_name: None, power: tizenforge_system::InputPower::Unknown, icon: None }
    }

    #[test]
    fn a_banner_beside_the_square_icon_stays_an_option() {
        let folder = std::env::temp_dir().join(format!("launcher-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (icon, banner) = (folder.join("app.png"), folder.join("app-banner.png"));
        assert_eq!(pictures(icon.clone()), (icon.clone(), None));
        std::fs::write(&banner, "").unwrap();
        assert_eq!(pictures(icon.clone()), (banner, Some(icon)));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_details_tell_two_apps_with_one_label_apart() {
        let app = |id: &str| App { package: "org.example.player".into(), android: Some("org.example.player".into()), ..app(id, "Player") };
        let names = |app: &App| details(app, "1.2.0").into_iter().map(|(name, _)| name).collect::<Vec<_>>();
        assert_eq!(names(&app("one")), ["Version", "App ID", "Package", "Origin"], "the Android name is the same as the package");
        assert_ne!(details(&app("one"), "1.2.0"), details(&app("two"), "1.2.0"));
        assert_eq!(details(&app("one"), "")[0].0, "App ID", "the TV gave no version");
    }

    #[test]
    fn only_tv_and_attached_devices_appear_and_none_are_auto_pinned() {
        let mut console = input(InputSource::Hdmi(3), true);
        console.detected_name = Some("Console".into());
        console.name = Some("Games".into());
        let devices =
            sources(vec![input(InputSource::Tv, false), input(InputSource::Hdmi(2), false), console, input(InputSource::Other(30), true)]);
        let s = Settings::default();
        assert_eq!(devices.len(), 2);
        assert_eq!(label(&devices, &s, 0), "Live TV");
        assert_eq!(label(&devices, &s, 1), "Games");
        assert!(initial_favorites(&devices, &s).is_empty());
        assert_eq!(library(&devices, &s), vec![Entry::App(1), Entry::App(0)]);
    }

    #[test]
    fn a_named_hdmi_favorite_survives_disconnect_and_reconnection() {
        let mut console = input(InputSource::Hdmi(3), true);
        console.detected_name = Some("Console".into());
        let mut devices = sources(vec![console]);
        assert_eq!(devices[0].label, "Console");
        let mut s = Settings::default();
        s.favorites.push(devices[0].id.clone());
        s.names.insert(devices[0].id.clone(), "Living room".into());
        let s = Settings::parse(&s.text());
        let mut offline = Vec::new();
        include_pins(&mut offline, &s);
        include_pins(&mut devices, &s);
        for list in [&offline, &devices] {
            assert_eq!(list.len(), 1);
            assert_eq!(shelf(list, &s), vec![0]);
            assert_eq!(list[0].source, Some(InputSource::Hdmi(3)));
            assert_eq!(label(list, &s, 0), "Living room");
        }
    }

    #[test]
    fn hidden_and_folder_apps_leave_the_top_level() {
        let apps = apps();
        let mut s = Settings::default();
        s.hidden.push("b".into());
        s.move_to_folder("c", Some("Games"));
        assert_eq!(library(&apps, &s), vec![Entry::App(0), Entry::App(3), Entry::Folder(0)]);
        assert_eq!(folder(&apps, &s, None), vec![Entry::App(1)]);
        assert_eq!(folder(&apps, &s, Some(0)), vec![Entry::App(2)]);
    }

    #[test]
    fn useful_firmware_apps_are_in_the_library() {
        let mut apps = apps();
        apps[0].id = "com.samsung.tv.store".into();
        apps[0].preload = true;
        apps[1].preload = true;
        let mut s = Settings::default();
        s.hidden.push("b".into());
        assert_eq!(library(&apps, &s), vec![Entry::App(0), Entry::App(3), Entry::App(2)]);
        assert_eq!(pick(&apps, &s), vec![Entry::App(0), Entry::App(2), Entry::App(3)]);
    }

    #[test]
    fn internal_firmware_apps_show_only_where_the_user_put_them() {
        let mut apps = apps();
        apps[0].preload = true;
        let mut s = Settings::default();
        assert_eq!(library(&apps, &s), vec![Entry::App(1), Entry::App(3), Entry::App(2)]);
        assert_eq!(pick(&apps, &s), vec![Entry::App(1), Entry::App(2), Entry::App(3)]);
        s.favorites.push("a".into());
        assert_eq!(shelf(&apps, &s), vec![0]);
    }

    #[test]
    fn only_the_icons_of_the_system_image_are_placeholders() {
        assert!(placeholder(Path::new("/usr/apps/org.tizen.emanual-app/shared/res/org.tizen.emanual-app.png")));
        assert!(!placeholder(Path::new("/opt/usr/apps/com.samsung.tv.store/shared/res/home_i_icon_apps.png")));
    }

    #[test]
    fn the_custom_order_comes_first_and_the_rest_by_name() {
        let apps = apps();
        let s = Settings { order: vec!["d".into(), "c".into()], ..Settings::default() };
        assert_eq!(library(&apps, &s), vec![Entry::App(3), Entry::App(2), Entry::App(0), Entry::App(1)]);
    }

    #[test]
    fn recent_use_and_new_names_sort_the_library() {
        let apps = apps();
        let mut s = Settings { sort: Sort::Recent, ..Settings::default() };
        s.used.insert("c".into(), 20);
        s.used.insert("b".into(), 10);
        assert_eq!(library(&apps, &s), vec![Entry::App(2), Entry::App(1), Entry::App(0), Entry::App(3)]);
        s.sort = Sort::Name;
        s.names.insert("a".into(), "Zeta".into());
        assert_eq!(library(&apps, &s), vec![Entry::App(1), Entry::App(3), Entry::App(2), Entry::App(0)]);
    }

    #[test]
    fn first_run_prefers_wrappers_and_skips_firmware() {
        let mut apps = apps();
        apps[0].preload = true;
        apps[1].android = Some("org.example.test".into());
        apps[2].android = Some("org.jellyfin.androidtv".into());
        apps[3].android = Some("org.smarttube.stable".into());
        assert_eq!(initial_favorites(&apps, &Settings::default()), ["d", "c", "b"]);
        let s = Settings { hidden: vec!["d".into()], ..Settings::default() };
        assert_eq!(initial_favorites(&apps, &s), ["c", "b"]);
    }

    #[test]
    fn the_shelf_skips_removed_and_hidden_apps() {
        let apps = apps();
        let s = Settings {
            favorites: vec!["c".into(), "gone".into(), "b".into(), "a".into()],
            hidden: vec!["b".into()],
            ..Settings::default()
        };
        assert_eq!(shelf(&apps, &s), vec![2, 0]);
    }

    #[test]
    fn the_square_icon_shows_only_when_chosen() {
        assert_eq!(square(Path::new("/res/org.a.png")), Some(PathBuf::from("/res/org.a-icon.png")));
        assert_eq!(square(Path::new("/res/org.a-icon.png")), None);
        let mut a = app("org.a", "A");
        a.icon = "/res/org.a.png".into();
        let mut s = Settings::default();
        s.banners.push("org.a".into());
        assert_eq!(art(&a, &s), Path::new("/res/org.a.png"));
        a.square = square(&a.icon);
        assert_eq!(art(&a, &s), Path::new("/res/org.a.png"));
        assert_eq!(art(&a, &Settings::default()), Path::new("/res/org.a-icon.png"));
    }
}
