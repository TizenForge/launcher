//! The settings of the launcher. They are a text file with one setting on each line, so a user can read an export.
use std::collections::BTreeMap;
use std::path::Path;

pub const FILE: &str = "launcher.conf";
/// The settings before an import, or a file that the launcher could not read.
pub const BACKUP: &str = "launcher.conf.bak";

/// The result of a read of the settings file.
#[derive(Debug)]
pub enum Loaded {
    /// The file does not exist, which is the first start.
    New,
    Read(Settings),
    /// The file exists, but the launcher cannot read it.
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Shelf,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardSize {
    Small,
    Medium,
    Large,
}

impl CardSize {
    /// The tiles in one row of the dock and Library.
    pub fn columns(self) -> usize {
        match self {
            CardSize::Small => 7,
            CardSize::Medium => 6,
            CardSize::Large => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSize {
    Large,
    Small,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockFormat {
    System,
    Hours12,
    Hours24,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Custom,
    Name,
    Recent,
}

/// How a wallpaper fills the screen. The position is a percentage of the free space or of the crop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Framing {
    pub fit: bool,
    pub horizontal: u32,
    pub vertical: u32,
    /// The zoom of a filled wallpaper in percent, from 100 to 200.
    pub zoom: u32,
}

impl Default for Framing {
    fn default() -> Framing {
        Framing { fit: false, horizontal: 50, vertical: 50, zoom: 100 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub wallpaper: String,
    pub framing: Framing,
    /// The minutes that each wallpaper shows in the rotation.
    pub minutes: u32,
    /// The rotation is on, and the current wallpaper shows since this Unix time.
    pub rotating: Option<u64>,
    pub layout: Layout,
    pub size: CardSize,
    pub clock_size: ClockSize,
    pub clock: ClockFormat,
    pub reduced_motion: bool,
    pub sort: Sort,
    pub switcher: bool,
    /// Left and Right stay in a row of the Library. Otherwise they continue in the next row.
    pub same_row: bool,
    pub favorites: Vec<String>,
    pub order: Vec<String>,
    pub hidden: Vec<String>,
    pub folders: Vec<(String, Vec<String>)>,
    /// The names of the HDMI inputs. An app keeps the name of its developer.
    pub names: BTreeMap<String, String>,
    /// The apps that show their banner and not their square icon.
    pub banners: Vec<String>,
    pub used: BTreeMap<String, u64>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            wallpaper: crate::wallpaper::DEFAULT.name.into(),
            framing: Framing::default(),
            minutes: 30,
            rotating: None,
            layout: Layout::Shelf,
            size: CardSize::Medium,
            clock_size: ClockSize::Small,
            clock: ClockFormat::Hours24,
            reduced_motion: false,
            sort: Sort::Custom,
            switcher: true,
            same_row: false,
            favorites: Vec::new(),
            order: Vec::new(),
            hidden: Vec::new(),
            folders: Vec::new(),
            names: BTreeMap::new(),
            banners: Vec::new(),
            used: BTreeMap::new(),
        }
    }
}

fn on(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}

impl Settings {
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let (key, value) = line.split_once(' ').unwrap_or((line, ""));
            let mut fields = value.split('\t');
            let first = fields.next().unwrap_or_default().to_string();
            match key {
                "wallpaper" if crate::wallpaper::built_in(&first).is_some() || first.starts_with("wallpaper:") => s.wallpaper = first,
                "framing" => s.framing.fit = first == "fit",
                "position" => {
                    if let (Ok(h), Some(Ok(v))) = (first.parse::<u32>(), fields.next().map(str::parse::<u32>)) {
                        s.framing.horizontal = h.min(100);
                        s.framing.vertical = v.min(100);
                    }
                }
                "zoom" => s.framing.zoom = first.parse::<u32>().map_or(100, |z| z.clamp(100, 200)),
                "rotation" => {
                    s.minutes = first.parse::<u32>().ok().filter(|m| (1..=1440).contains(m)).unwrap_or(30);
                    s.rotating = fields.next().and_then(|since| since.parse().ok());
                }
                "layout" => s.layout = if first == "grid" { Layout::Grid } else { Layout::Shelf },
                "size" => {
                    s.size = match first.as_str() {
                        "small" => CardSize::Small,
                        "large" => CardSize::Large,
                        _ => CardSize::Medium,
                    }
                }
                "clock-size" => {
                    s.clock_size = match first.as_str() {
                        "large" => ClockSize::Large,
                        "off" => ClockSize::Off,
                        _ => ClockSize::Small,
                    }
                }
                "clock" => {
                    s.clock = match first.as_str() {
                        "12" => ClockFormat::Hours12,
                        "24" => ClockFormat::Hours24,
                        _ => ClockFormat::System,
                    }
                }
                "motion" => s.reduced_motion = first == "reduced",
                "sort" => {
                    s.sort = match first.as_str() {
                        "name" => Sort::Name,
                        "recent" => Sort::Recent,
                        _ => Sort::Custom,
                    }
                }
                "switcher" => s.switcher = first != "off",
                "row-end" => s.same_row = first == "same",
                "favorite" if !first.is_empty() => s.favorites.push(first),
                "order" if !first.is_empty() => s.order.push(first),
                "hidden" if !first.is_empty() => s.hidden.push(first),
                "banner" if !first.is_empty() => s.banners.push(first),
                "folder" if !first.is_empty() => s.folders.push((first, fields.map(String::from).collect())),
                "name" if first.starts_with(crate::apps::SOURCE) => {
                    if let Some(label) = fields.next().filter(|l| !l.is_empty()) {
                        s.names.insert(first, label.to_string());
                    }
                }
                "used" => {
                    if let Some(time) = fields.next().and_then(|t| t.parse().ok()) {
                        s.used.insert(first, time);
                    }
                }
                _ => {}
            }
        }
        s
    }

    pub fn text(&self) -> String {
        let mut lines = vec![
            String::from("# TizenForge launcher settings"),
            format!("wallpaper {}", self.wallpaper),
            format!("framing {}", if self.framing.fit { "fit" } else { "fill" }),
            format!("position {}\t{}", self.framing.horizontal, self.framing.vertical),
            format!("zoom {}", self.framing.zoom),
            self.rotating.map_or(format!("rotation {}", self.minutes), |since| format!("rotation {}\t{since}", self.minutes)),
            format!("layout {}", if self.layout == Layout::Grid { "grid" } else { "shelf" }),
            format!(
                "size {}",
                match self.size {
                    CardSize::Small => "small",
                    CardSize::Medium => "medium",
                    CardSize::Large => "large",
                }
            ),
            format!(
                "clock-size {}",
                match self.clock_size {
                    ClockSize::Large => "large",
                    ClockSize::Small => "small",
                    ClockSize::Off => "off",
                }
            ),
            format!(
                "clock {}",
                match self.clock {
                    ClockFormat::System => "system",
                    ClockFormat::Hours12 => "12",
                    ClockFormat::Hours24 => "24",
                }
            ),
            format!("motion {}", if self.reduced_motion { "reduced" } else { "full" }),
            format!(
                "sort {}",
                match self.sort {
                    Sort::Custom => "custom",
                    Sort::Name => "name",
                    Sort::Recent => "recent",
                }
            ),
            format!("switcher {}", on(self.switcher)),
            format!("row-end {}", if self.same_row { "same" } else { "next" }),
        ];
        lines.extend(self.favorites.iter().map(|id| format!("favorite {id}")));
        lines.extend(self.order.iter().map(|id| format!("order {id}")));
        lines.extend(self.hidden.iter().map(|id| format!("hidden {id}")));
        lines.extend(self.banners.iter().map(|id| format!("banner {id}")));
        lines.extend(self.folders.iter().map(|(name, ids)| format!("folder {name}\t{}", ids.join("\t"))));
        lines.extend(self.names.iter().map(|(id, label)| format!("name {id}\t{label}")));
        lines.extend(self.used.iter().map(|(id, time)| format!("used {id}\t{time}")));
        lines.push(String::new());
        lines.join("\n")
    }

    pub fn load(path: &Path) -> Loaded {
        match std::fs::read(path) {
            Ok(bytes) => Loaded::Read(Settings::parse(&String::from_utf8_lossy(&bytes))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Loaded::New,
            Err(e) => {
                log::error!("launcher: settings {}: {e}", path.display());
                Loaded::Failed
            }
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let temporary = path.with_extension("new");
        std::fs::write(&temporary, self.text())?;
        std::fs::rename(&temporary, path)
    }

    pub fn is_hidden(&self, id: &str) -> bool {
        self.hidden.iter().any(|h| h == id)
    }

    pub fn is_favorite(&self, id: &str) -> bool {
        self.favorites.iter().any(|f| f == id)
    }

    pub fn folder_of(&self, id: &str) -> Option<usize> {
        self.folders.iter().position(|(_, ids)| ids.iter().any(|i| i == id))
    }

    pub fn toggle(list: &mut Vec<String>, id: &str) {
        match list.iter().position(|i| i == id) {
            Some(index) => {
                list.remove(index);
            }
            None => list.push(id.to_string()),
        }
    }

    /// Puts `id` into the folder `name` and takes it out of all other folders. An empty folder is removed.
    pub fn move_to_folder(&mut self, id: &str, name: Option<&str>) {
        for (_, ids) in &mut self.folders {
            ids.retain(|i| i != id);
        }
        if let Some(name) = name {
            match self.folders.iter_mut().find(|(n, _)| n == name) {
                Some((_, ids)) => ids.push(id.to_string()),
                None => self.folders.push((name.to_string(), vec![id.to_string()])),
            }
        }
        self.folders.retain(|(_, ids)| !ids.is_empty());
    }

    /// The name of a new folder that does not exist yet.
    pub fn new_folder_name(&self) -> String {
        (1..).map(|n| format!("Folder {n}")).find(|name| self.folders.iter().all(|(n, _)| n != name)).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_wallpapers_survive_restart() {
        for wallpaper in crate::wallpaper::BUILT_IN {
            let settings = Settings { wallpaper: wallpaper.name.into(), ..Settings::default() };
            assert_eq!(Settings::parse(&settings.text()).wallpaper, wallpaper.name);
        }
    }

    #[test]
    fn the_text_gives_the_same_settings() {
        let mut s = Settings {
            clock_size: ClockSize::Small,
            same_row: true,
            sort: Sort::Recent,
            clock: ClockFormat::Hours12,
            ..Settings::default()
        };
        s.favorites = vec!["a.b".into(), "c.d".into()];
        s.hidden = vec!["x.y".into()];
        s.banners = vec!["c.d".into()];
        s.move_to_folder("e.f", Some("Games"));
        s.names.insert("source:HDMI2".into(), "Films and series".into());
        s.used.insert("c.d".into(), 1_700_000_000);
        s.wallpaper = "wallpaper:Lake-0123456789abcdef.jpg".into();
        s.framing = Framing { fit: true, horizontal: 20, vertical: 100, zoom: 150 };
        s.minutes = 5;
        s.rotating = Some(1_700_000_000);
        assert_eq!(Settings::parse(&s.text()), s);
    }

    #[test]
    fn only_an_input_keeps_its_name() {
        let s = Settings::parse("name source:HDMI3\tConsole\nname org.example.app\tMy app\n");
        assert_eq!(s.names.len(), 1);
        assert_eq!(s.names["source:HDMI3"], "Console");
    }

    #[test]
    fn unknown_and_broken_lines_keep_the_defaults() {
        let s = Settings::parse("colour red\nlayout\nfavorite \nused a.b\tnot-a-number\n");
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn an_app_is_in_one_folder_only() {
        let mut s = Settings::default();
        s.move_to_folder("a", Some("One"));
        s.move_to_folder("a", Some("Two"));
        assert_eq!(s.folders, vec![(String::from("Two"), vec![String::from("a")])]);
        s.move_to_folder("a", None);
        assert!(s.folders.is_empty());
        assert_eq!(s.new_folder_name(), "Folder 1");
    }
}
