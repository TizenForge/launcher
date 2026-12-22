//! The saved wallpapers in `wallpapers`, and the link of a wallpaper list that another device manages.
use crate::wallpaper::album;
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The prefix of the setting value that selects one saved wallpaper.
pub const PREFIX: &str = "wallpaper:";
/// The link can contain a secret, so it stays out of `launcher.conf` and its export.
const LIST: &str = "wallpaper-list";
const MAX_LINKS: usize = 64;
const MAX_LIST: usize = 64 * 1024;
const MAX_FOLDER: u64 = 512 * 1024 * 1024;
const MAX_TIME: Duration = Duration::from_secs(600);

pub type Fetch<'a> = &'a dyn Fn(&str) -> Result<Vec<u8>, &'static str>;

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Saved(String),
    List { saved: usize, failed: usize },
}

/// Gives the HTTPS address of an entered text. The scheme is optional, because it is slow to type with a remote.
pub fn link(text: &str) -> Result<String, &'static str> {
    let text = text.trim();
    let url = match text.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") => format!("https://{rest}"),
        Some(_) => return Err("Use an HTTPS link"),
        None => format!("https://{text}"),
    };
    let host = url["https://".len()..].split(['/', '?', '#']).next().unwrap_or_default();
    if url.len() > 4096 || host.is_empty() || host.contains('@') || url.chars().any(|c| c.is_whitespace() || c.is_control() || c == '\\') {
        return Err("Check the link");
    }
    Ok(url)
}

/// The file of a `wallpaper:` value. A wallpaper that a refresh saved in another format keeps its name without the extension.
pub fn file(data: &Path, value: &str) -> Option<PathBuf> {
    let name = Path::new(value.strip_prefix(PREFIX)?);
    if !matches!(name.components().collect::<Vec<_>>()[..], [Component::Normal(_)]) {
        return None;
    }
    let files = album(data);
    let exact = files.iter().find(|f| f.file_name() == Some(name.as_os_str()));
    exact.or_else(|| files.iter().find(|f| f.file_stem() == name.file_stem())).cloned()
}

/// The names that a setting can hold. The settings file separates its fields with tabs and its lines with line feeds.
pub fn names(data: &Path) -> Vec<String> {
    album(data)
        .iter()
        .filter_map(|p| p.file_name()?.to_str().map(String::from))
        .filter(|n| !n.is_empty() && n.len() <= 512 && !n.chars().any(char::is_control) && n.trim() == n)
        .collect()
}

/// A readable name without the extension and the hash of the link.
pub fn label(name: &str) -> String {
    let stem = Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    let short = match stem.rsplit_once('-') {
        Some((short, hash)) if hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()) => short,
        _ => stem,
    };
    let mut words = short.replace(['-', '_'], " ");
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}

fn hash(url: &str) -> String {
    format!("{:016x}", url.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)))
}

fn saved(data: &Path, url: &str) -> Vec<String> {
    let end = format!("-{}", hash(url));
    names(data).into_iter().filter(|n| Path::new(n).file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.ends_with(&end))).collect()
}

/// Writes through a temporary file, so a failure or a power loss keeps the old copy.
fn replace(path: &Path, temporary: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(temporary)?;
    let written = file.write_all(bytes).and_then(|_| file.sync_all()).and_then(|_| std::fs::rename(temporary, path));
    if written.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    written
}

/// The decoders fill a cut JPEG with grey, so a complete file must have an end marker after its last scan.
fn complete(jpeg: &[u8]) -> bool {
    let scan = jpeg.windows(2).rposition(|w| w == [0xff, 0xda]).unwrap_or(jpeg.len());
    jpeg[scan..].windows(2).any(|w| w == [0xff, 0xd9])
}

fn store(data: &Path, url: &str, bytes: &[u8], decoder: &Mutex<()>) -> Result<String, &'static str> {
    let extension = match image::guess_format(bytes) {
        Ok(image::ImageFormat::Jpeg) => "jpg",
        Ok(image::ImageFormat::Png) => "png",
        Ok(image::ImageFormat::WebP) => "webp",
        _ => return Err("This link is not a JPEG, PNG or WebP wallpaper"),
    };
    if extension == "jpg" && !complete(bytes) {
        return Err("This wallpaper is not complete");
    }
    {
        let _guard = decoder.lock().map_err(|_| "Could not open this wallpaper")?;
        crate::wallpaper::picture(bytes).map_err(|e| {
            log::info!("launcher: wallpaper: {e}");
            if e == crate::wallpaper::TOO_LARGE { crate::wallpaper::TOO_LARGE } else { "This wallpaper is damaged" }
        })?;
    }
    let old = saved(data, url);
    let used: u64 = album(data).iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum();
    if used + bytes.len() as u64 > MAX_FOLDER {
        return Err("The wallpaper folder is full");
    }
    let path = url.split(['?', '#']).next().unwrap_or_default().split("://").nth(1).unwrap_or_default();
    let last = path.split_once('/').map_or("", |(_, p)| p.rsplit('/').next().unwrap_or_default());
    let stem = last.rsplit_once('.').map_or(last, |(s, _)| s);
    let words: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(40).collect();
    let words = words.trim_matches('-');
    let name = format!("{}-{}.{extension}", if words.is_empty() { "Wallpaper" } else { words }, hash(url));
    let folder = data.join("wallpapers");
    std::fs::create_dir_all(&folder)
        .and_then(|_| replace(&folder.join(&name), &folder.join(".part"), bytes))
        .map_err(|_| "Could not save this wallpaper")?;
    for other in old.iter().filter(|o| **o != name) {
        let _ = std::fs::remove_file(folder.join(other));
    }
    Ok(name)
}

/// Copies a picture of a USB stick into the saved wallpapers, so it stays when the stick goes.
pub fn copy(data: &Path, source: &Path, decoder: &Mutex<()>) -> Result<String, &'static str> {
    let bytes = crate::wallpaper::read(source).map_err(|e| {
        log::warn!("launcher: read {}: {e}", source.display());
        match e.kind() {
            std::io::ErrorKind::FileTooLarge => "The picture is larger than 16 MiB",
            std::io::ErrorKind::NotFound => "The picture is not on the USB stick now",
            _ => "Could not read the picture on the USB stick",
        }
    })?;
    let name = source.file_name().and_then(|n| n.to_str()).unwrap_or("Wallpaper");
    store(data, &format!("usb://stick/{name}"), &bytes, decoder)
}

fn entries(text: &str) -> impl Iterator<Item = &str> {
    text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// The links of a list, or None for a file that is not a list. A text is a list when its first entry is a link.
/// An error tells what is wrong in a list.
fn links(bytes: &[u8]) -> Result<Option<Vec<String>>, &'static str> {
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    let first = entries(&start).next().unwrap_or_default();
    let scheme = first.split_once("://").map_or("", |(s, _)| s);
    if scheme.is_empty() || !scheme.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Ok(None);
    }
    if bytes.len() > MAX_LIST {
        return Err("The wallpaper list is larger than 64 KiB");
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "The wallpaper list is not UTF-8 text")?;
    let mut seen = BTreeSet::new();
    let mut links = Vec::new();
    for line in entries(text) {
        if !line.contains("://") {
            return Err("Each line of the wallpaper list must be one link");
        }
        let url = link(line).map_err(|e| match e {
            "Use an HTTPS link" => "The wallpaper list has a link that is not HTTPS",
            _ => "The wallpaper list has a link that is not correct",
        })?;
        if seen.insert(url.clone()) {
            links.push(url);
        }
    }
    if links.len() > MAX_LINKS {
        return Err("The wallpaper list has more than 64 links");
    }
    Ok(Some(links))
}

/// The link of the list and the wallpapers that came from it.
fn list(data: &Path) -> Option<(String, BTreeSet<String>)> {
    let text = std::fs::read_to_string(data.join(LIST)).ok()?;
    let mut lines = text.lines();
    Some((link(lines.next()?).ok()?, lines.map(String::from).collect()))
}

pub fn has_list(data: &Path) -> bool {
    list(data).is_some()
}

fn write_list(data: &Path, url: &str, owned: &BTreeSet<String>) -> Result<(), &'static str> {
    let text = std::iter::once(url).chain(owned.iter().map(String::as_str)).collect::<Vec<_>>().join("\n");
    replace(&data.join(LIST), &data.join("wallpaper-list.new"), text.as_bytes()).map_err(|_| "Could not save the wallpaper list")
}

/// Forgets the link. The saved wallpapers stay.
pub fn forget(data: &Path) -> bool {
    std::fs::remove_file(data.join(LIST)).is_ok()
}

pub fn remove(data: &Path, name: &str) -> bool {
    file(data, &format!("{PREFIX}{name}")).is_some_and(|f| std::fs::remove_file(f).is_ok())
}

/// Saves the wallpaper or the wallpaper list at `url`.
pub fn add(data: &Path, url: &str, keep: &[String], fetch: Fetch, decoder: &Mutex<()>) -> Result<Outcome, &'static str> {
    let bytes = fetch(url)?;
    match links(&bytes)? {
        Some(links) => sync(data, url, links, keep, fetch, decoder),
        None => store(data, url, &bytes, decoder).map(Outcome::Saved),
    }
}

/// Reads the saved list again. `keep` has the names that a setting uses.
pub fn refresh(data: &Path, keep: &[String], fetch: Fetch, decoder: &Mutex<()>) -> Result<Outcome, &'static str> {
    let (url, _) = list(data).ok_or("Add a wallpaper list first")?;
    let links = links(&fetch(&url)?)?.ok_or("The link does not give a wallpaper list now")?;
    sync(data, &url, links, keep, fetch, decoder)
}

fn sync(data: &Path, url: &str, links: Vec<String>, keep: &[String], fetch: Fetch, decoder: &Mutex<()>) -> Result<Outcome, &'static str> {
    let end = Instant::now() + MAX_TIME;
    let mut owned = list(data).map(|(_, owned)| owned).unwrap_or_default();
    write_list(data, url, &owned)?;
    let mut current = BTreeSet::new();
    let mut failed = 0;
    for link in &links {
        let old = saved(data, link);
        // A wallpaper that the user added before the list stays when the list drops it.
        let own = old.is_empty() || old.iter().any(|o| owned.contains(o));
        let result = if Instant::now() < end { fetch(link).and_then(|b| store(data, link, &b, decoder)) } else { Err("Timeout") };
        match result {
            Ok(name) => {
                if own {
                    owned.insert(name.clone());
                    write_list(data, url, &owned)?;
                }
                current.insert(name);
            }
            Err(_) => failed += 1,
        }
    }
    // Only a complete refresh removes wallpapers, so an outage cannot remove every saved wallpaper.
    if failed == 0 {
        owned.retain(|name| {
            current.contains(name) || keep.contains(name) || !remove(data, name) && data.join("wallpapers").join(name).exists()
        });
        write_list(data, url, &owned)?;
    }
    Ok(Outcome::List { saved: current.len(), failed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    struct Web {
        data: PathBuf,
        pages: RefCell<HashMap<String, Vec<u8>>>,
        lock: Mutex<()>,
    }

    impl Web {
        fn new(name: &str) -> Web {
            let data = std::env::temp_dir().join(format!("launcher-wallpapers-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&data);
            std::fs::create_dir_all(&data).unwrap();
            Web { data, pages: Default::default(), lock: Mutex::new(()) }
        }
        fn put(&self, url: &str, bytes: impl Into<Vec<u8>>) {
            self.pages.borrow_mut().insert(url.into(), bytes.into());
        }
        fn get(&self, url: &str) -> Result<Vec<u8>, &'static str> {
            self.pages.borrow().get(url).cloned().ok_or("Offline")
        }
        fn add(&self, url: &str) -> Result<Outcome, &'static str> {
            add(&self.data, url, &[], &|u| self.get(u), &self.lock)
        }
        fn refresh(&self, keep: &[String]) -> Result<Outcome, &'static str> {
            refresh(&self.data, keep, &|u| self.get(u), &self.lock)
        }
        fn labels(&self) -> Vec<String> {
            names(&self.data).iter().map(|n| label(n)).collect()
        }
    }

    impl Drop for Web {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.data);
        }
    }

    fn wallpaper(red: u8, format: image::ImageFormat) -> Vec<u8> {
        let mut out = Vec::new();
        image::RgbImage::from_pixel(16, 9, image::Rgb([red, 0, 0])).write_to(&mut std::io::Cursor::new(&mut out), format).unwrap();
        out
    }

    const PNG: image::ImageFormat = image::ImageFormat::Png;

    #[test]
    fn a_link_needs_no_scheme_and_accepts_only_https() {
        assert_eq!(link(" example.com/a.jpg ").unwrap(), "https://example.com/a.jpg");
        assert_eq!(link("Https://example.com/a.jpg").unwrap(), "https://example.com/a.jpg");
        for bad in ["", "http://example.com/a.jpg", "file:///etc/passwd", "user:key@example.com/a", "example.com/a b"] {
            assert!(link(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_bad_download_keeps_the_last_good_wallpaper() {
        let web = Web::new("bad");
        let url = "https://h/lake-view.png?token=secret";
        web.put(url, wallpaper(10, PNG));
        let Ok(Outcome::Saved(name)) = web.add(url) else { panic!() };
        assert!(!name.contains("secret"));
        assert_eq!(label(&name), "Lake view");
        let path = file(&web.data, &format!("{PREFIX}{name}")).unwrap();
        let good = std::fs::read(&path).unwrap();
        let mut cut = wallpaper(20, PNG);
        cut.truncate(40);
        let mut cut_jpeg = wallpaper(20, image::ImageFormat::Jpeg);
        cut_jpeg.truncate(cut_jpeg.len() - 2);
        for bad in [cut, cut_jpeg, b"<html>login</html>".to_vec(), Vec::new()] {
            web.put(url, bad);
            assert!(web.add(url).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), good);
        }
        web.pages.borrow_mut().clear();
        assert_eq!(web.add(url), Err("Offline"));
        assert_eq!(std::fs::read(&path).unwrap(), good);
        assert!(!web.data.join("wallpapers/.part").exists());
    }

    #[test]
    fn a_new_format_replaces_the_file_and_keeps_the_selection() {
        let web = Web::new("format");
        web.put("https://h/a", wallpaper(10, PNG));
        let Ok(Outcome::Saved(name)) = web.add("https://h/a") else { panic!() };
        web.put("https://h/a", wallpaper(10, image::ImageFormat::Jpeg));
        web.add("https://h/a").unwrap();
        assert_eq!(names(&web.data).len(), 1);
        assert!(file(&web.data, &format!("{PREFIX}{name}")).unwrap().ends_with(name.replace(".png", ".jpg")));
    }

    #[test]
    fn a_list_removes_only_its_own_wallpapers_after_a_complete_refresh() {
        let web = Web::new("list");
        for n in ["mine", "one", "two", "three"] {
            web.put(&format!("https://h/{n}.png"), wallpaper(10, PNG));
        }
        web.add("https://h/mine.png").unwrap();
        web.put("https://h/list", "# Living room\nhttps://h/one.png\n\nhttps://h/two.png\r\nhttps://h/mine.png\n");
        assert_eq!(web.add("https://h/list"), Ok(Outcome::List { saved: 3, failed: 0 }));
        assert_eq!(web.labels(), ["Mine", "One", "Two"]);

        web.put("https://h/list", "https://h/three.png\nhttps://h/gone.png\n");
        assert_eq!(web.refresh(&[]), Ok(Outcome::List { saved: 1, failed: 1 }));
        assert_eq!(web.labels(), ["Mine", "One", "Three", "Two"]);

        web.put("https://h/list", "<html>login</html>");
        assert_eq!(web.refresh(&[]), Err("The link does not give a wallpaper list now"));
        assert_eq!(web.labels().len(), 4);

        web.put("https://h/list", "https://h/three.png\n");
        let one = names(&web.data).into_iter().find(|n| label(n) == "One").unwrap();
        web.refresh(&[one]).unwrap();
        assert_eq!(web.labels(), ["Mine", "One", "Three"]);
        web.refresh(&[]).unwrap();
        assert_eq!(web.labels(), ["Mine", "Three"]);

        assert!(forget(&web.data) && !has_list(&web.data));
        assert_eq!(web.labels(), ["Mine", "Three"]);
    }

    #[test]
    fn a_bad_list_tells_the_reason() {
        let web = Web::new("reasons");
        for (text, reason) in [
            ("https://h/a.png\nhttp://h/b.png", "The wallpaper list has a link that is not HTTPS"),
            ("https://h/a.png\nb.png", "Each line of the wallpaper list must be one link"),
            ("# Mine\nhttps://h/a b.png", "The wallpaper list has a link that is not correct"),
        ] {
            web.put("https://h/list", text);
            assert_eq!(web.add("https://h/list"), Err(reason), "{text}");
        }
        let many: String = (0..65).map(|i| format!("https://h/{i}.png\n")).collect();
        web.put("https://h/list", many);
        assert_eq!(web.add("https://h/list"), Err("The wallpaper list has more than 64 links"));
        web.put("https://h/list", "<html>login</html>");
        assert_eq!(web.add("https://h/list"), Err("This link is not a JPEG, PNG or WebP wallpaper"));
    }

    #[test]
    fn the_list_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let web = Web::new("private");
        web.put("https://h/one.png", wallpaper(10, PNG));
        web.put("https://h/list?key=secret", "https://h/one.png");
        web.add("https://h/list?key=secret").unwrap();
        assert_eq!(web.data.join(LIST).metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn a_value_cannot_leave_the_saved_folder() {
        let web = Web::new("paths");
        std::fs::write(web.data.join("a.jpg"), b"x").unwrap();
        for bad in ["wallpaper:../a.jpg", "wallpaper:/etc/passwd", "wallpaper:", "wallpaper:..", "a.jpg"] {
            assert_eq!(file(&web.data, bad), None, "{bad}");
        }
        assert!(!remove(&web.data, "../a.jpg"));
    }
}
