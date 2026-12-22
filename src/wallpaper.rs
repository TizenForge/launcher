//! The wallpapers: the built-in wallpapers, the saved wallpapers in `wallpapers`, and the framing of a wallpaper.
use crate::icon::{hsl, hue};
use crate::settings::Framing;
use slint::{Color, Rgba8Pixel, SharedPixelBuffer};
use std::path::{Path, PathBuf};
use tizenforge_system::{StorageManager, StorageState, StorageType};

/// A wallpaper in the package. It is an SVG, so only these wallpapers go through the SVG renderer.
pub struct BuiltIn {
    pub name: &'static str,
    pub label: &'static str,
    svg: &'static [u8],
}

macro_rules! wallpaper {
    ($name:literal, $label:literal) => {
        BuiltIn { name: $name, label: $label, svg: include_bytes!(concat!("../ui/wallpapers/", $name, ".svg")) }
    };
}

pub const BUILT_IN: &[BuiltIn] = &[
    wallpaper!("blue-hour", "Blue Hour"),
    wallpaper!("saffron", "Saffron"),
    wallpaper!("tea-garden", "Tea Garden"),
    wallpaper!("transit", "Transit"),
    wallpaper!("dune", "Dune"),
    wallpaper!("northwind", "Northwind"),
    wallpaper!("koi", "Koi"),
    wallpaper!("relay", "Relay"),
    wallpaper!("last-light", "Last Light"),
    wallpaper!("first-snow", "First Snow"),
    wallpaper!("sounding", "Sounding"),
    wallpaper!("loggia", "Loggia"),
    wallpaper!("vesper", "Vesper"),
    wallpaper!("headland", "Headland"),
    wallpaper!("eclipse", "Eclipse"),
    wallpaper!("drift", "Drift"),
    wallpaper!("copper", "Copper"),
    wallpaper!("pines", "Pines"),
    wallpaper!("halo", "Halo"),
    wallpaper!("ochre", "Ochre"),
];

pub fn built_in(name: &str) -> Option<&'static BuiltIn> {
    BUILT_IN.iter().find(|built_in| built_in.name == name)
}

impl BuiltIn {
    fn image(&self) -> Result<image::DynamicImage, String> {
        let start = std::time::Instant::now();
        let pixels = match self.native_pixels() {
            Some(pixels) => pixels,
            None => {
                let image = slint::Image::load_from_svg_data(self.svg).map_err(|_| format!("Invalid wallpaper: {}", self.label))?;
                image.to_rgba8().ok_or_else(|| format!("Cannot render {}", self.label))?
            }
        };
        log::debug!("launcher: rendered {} in {} ms", self.name, start.elapsed().as_millis());
        let (width, height) = (pixels.width(), pixels.height());
        let rgba = image::RgbaImage::from_raw(width, height, pixels.as_bytes().to_vec()).ok_or("Cannot render the wallpaper")?;
        Ok(image::DynamicImage::ImageRgba8(rgba))
    }

    /// The firmware draws SVGs with ThorVG. Slint also works on desktops and TVs without that library.
    fn native_pixels(&self) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
        use tizenforge_image::{Options, PixelFormat};
        // Every drawing has an opaque background. Keep the firmware format to avoid an alpha conversion.
        let options = Options::default().format(PixelFormat::Rgba8Premultiplied);
        let image = tizenforge_image::decode(self.svg, &options).ok()?;
        if (image.width(), image.height()) != (1920, 1080) {
            return None;
        }
        Some(SharedPixelBuffer::clone_from_slice(image.pixels()?, image.width(), image.height()))
    }
}

pub const DEFAULT: &BuiltIn = &BUILT_IN[0];

pub enum Wallpaper {
    BuiltIn(&'static BuiltIn),
    File(PathBuf),
}

impl Wallpaper {
    /// Decode off the event loop. A built-in wallpaper fits the screen, so the framing is only for the other wallpapers.
    pub fn load(&self, framing: &Framing) -> Result<(SharedPixelBuffer<Rgba8Pixel>, Theme), String> {
        let full = match self {
            Wallpaper::BuiltIn(built_in) => built_in.image()?.into_rgba8(),
            Wallpaper::File(path) => frame(picture(&read(path).map_err(|e| e.to_string())?)?, framing),
        };
        let theme = theme(full.as_raw(), full.width() as usize);
        Ok((SharedPixelBuffer::clone_from_slice(full.as_raw(), full.width(), full.height()), theme))
    }
}

/// The next turn of the rotation: the number of wallpapers to go forward, and the start time of the new wallpaper.
/// The TV can be off for many turns. A clock that goes back starts the turn again.
pub fn turn(since: u64, now: u64, minutes: u32) -> Option<(usize, u64)> {
    let period = u64::from(minutes.max(1)) * 60;
    match now.checked_sub(since) {
        None => Some((0, now)),
        Some(passed) if passed < period => None,
        Some(passed) => Some(((passed / period) as usize, now - passed % period)),
    }
}

/// The colour that follows the wallpaper. docs/design.md gives the rules.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub accent: Color,
}

fn colors(rgba: &[u8]) -> Theme {
    let (h, s) = hue(crate::icon::accent(rgba));
    // A fixed lightness keeps the accent legible on the panels, and a grey picture gives a grey accent.
    Theme { accent: hsl(h, (s * 1.6).min(0.85), 0.8) }
}

/// The colours of a wallpaper. A grid of samples is enough, and converting two million pixels takes long on the TV.
fn theme(rgba: &[u8], width: usize) -> Theme {
    let mut sample = Vec::with_capacity(120 * 68 * 4);
    for row in rgba.chunks_exact(width * 4).step_by(16) {
        for p in row.as_chunks::<4>().0.iter().step_by(16) {
            sample.extend_from_slice(p);
        }
    }
    colors(&sample)
}

pub const MAX_BYTES: u64 = 16 * 1024 * 1024;
/// The error of a picture with more than 16 megapixels, which takes too much memory to decode.
pub const TOO_LARGE: &str = "The picture has more than 16 megapixels";
const EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

/// The mounted USB sticks.
pub fn usb_roots() -> Vec<PathBuf> {
    StorageManager::storages()
        .unwrap_or_else(|e| {
            log::warn!("launcher: storages: {e}");
            Vec::new()
        })
        .into_iter()
        .filter(|s| s.kind == StorageType::External && matches!(s.state, StorageState::Mounted | StorageState::MountedReadOnly))
        .map(|s| s.root_directory)
        .collect()
}

/// The images in the top folder of each USB stick and in its folder `tizenforge/wallpapers`.
pub fn usb_images() -> Vec<PathBuf> {
    let mut images = Vec::new();
    for root in usb_roots() {
        for folder in [root.clone(), root.join("tizenforge/wallpapers")] {
            let Ok(entries) = std::fs::read_dir(&folder) else { continue };
            images.extend(
                entries
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))),
            );
        }
    }
    images.sort();
    images
}

/// The saved wallpapers. Only the launcher's own folder is read, so no other wallpaper of the TV shows.
pub fn album(data: &Path) -> Vec<PathBuf> {
    let mut files = std::fs::read_dir(data.join("wallpapers"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str())))
        .take(512)
        .collect::<Vec<_>>();
    files.sort();
    files
}

/// Decodes a PNG, JPEG or WebP picture. A very large picture is refused before it takes the memory of the TV.
pub fn picture(data: &[u8]) -> Result<image::DynamicImage, String> {
    let format = image::guess_format(data).map_err(|e| e.to_string())?;
    if !matches!(format, image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP) {
        return Err("Unsupported picture".into());
    }
    let (w, h) = image::ImageReader::with_format(std::io::Cursor::new(data), format).into_dimensions().map_err(|e| e.to_string())?;
    if w == 0 || h == 0 {
        return Err("The picture has no pixels".into());
    }
    if w.saturating_mul(h) > 16 * 1024 * 1024 {
        return Err(TOO_LARGE.into());
    }
    image::load_from_memory_with_format(data, format).map_err(|e| e.to_string())
}

/// The part of a picture that fills the screen after the zoom.
fn cropped((w, h): (u32, u32), zoom: u32) -> (u32, u32) {
    let zoom = zoom.clamp(100, 200);
    ((w.min(h * 16 / 9) * 100 / zoom).max(1), (h.min(w * 9 / 16) * 100 / zoom).max(1))
}

/// The picture has the shape of the screen, so fit and fill give the same result.
pub fn same_shape(size: (u32, u32)) -> bool {
    let (w, h) = cropped(size, 100);
    (size.0 - w) * 100 < size.0.max(100) && (size.1 - h) * 100 < size.1.max(100)
}

/// The directions in which the position moves the picture: horizontal and vertical.
pub fn movable(size: (u32, u32), framing: &Framing) -> (bool, bool) {
    if same_shape(size) {
        return (framing.zoom > 100, framing.zoom > 100);
    }
    let wide = size.0 * 9 > size.1 * 16;
    if framing.fit { (!wide, wide) } else { (wide || framing.zoom > 100, !wide || framing.zoom > 100) }
}

/// Reads only the header of a picture file.
pub fn size(path: &Path) -> Option<(u32, u32)> {
    let (w, h) = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_dimensions().ok()?;
    (w > 0 && h > 0 && w.saturating_mul(h) <= 16 * 1024 * 1024).then_some((w, h))
}

/// Puts a wallpaper on the screen. Fit shows the whole wallpaper, and fill crops it to the screen after the zoom.
/// The position moves the wallpaper in the free space, or the crop in the wallpaper.
fn frame(image: image::DynamicImage, framing: &Framing) -> image::RgbaImage {
    use image::imageops::{FilterType, overlay};
    let (w, h) = (image.width(), image.height());
    if (w, h) == (1920, 1080) && framing.zoom <= 100 {
        return image.into_rgba8();
    }
    let (horizontal, vertical) = (framing.horizontal.min(100), framing.vertical.min(100));
    if framing.fit && !same_shape((w, h)) {
        let mut canvas = image::RgbaImage::from_pixel(1920, 1080, image::Rgba([15, 20, 29, 255]));
        let scaled = image.resize(1920, 1080, FilterType::Triangle);
        let x = (1920 - scaled.width()) * horizontal / 100;
        let y = (1080 - scaled.height()) * vertical / 100;
        overlay(&mut canvas, &scaled, x as i64, y as i64);
        return canvas;
    }
    let (cw, ch) = cropped((w, h), framing.zoom);
    let (x, y) = ((w - cw) * horizontal / 100, (h - ch) * vertical / 100);
    image.crop_imm(x, y, cw, ch).resize_exact(1920, 1080, FilterType::Triangle).into_rgba8()
}

/// Reads a picture file of at most `MAX_BYTES`.
pub fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::other("Choose a picture file"));
    }
    let mut data = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_BYTES {
        return Err(std::io::Error::new(std::io::ErrorKind::FileTooLarge, "The picture is larger than 16 MiB"));
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_wallpapers_render_at_screen_size() {
        // The renderer is slow in qemu-arm, so each thread renders some of the wallpapers.
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(BUILT_IN.len());
        std::thread::scope(|scope| {
            for first in 0..threads {
                scope.spawn(move || {
                    for built_in in BUILT_IN.iter().skip(first).step_by(threads) {
                        let (pixels, _) = Wallpaper::BuiltIn(built_in).load(&Framing::default()).unwrap();
                        assert_eq!((pixels.width(), pixels.height()), (1920, 1080), "{}", built_in.name);
                        assert!(pixels.as_slice().iter().all(|pixel| pixel.a == 255), "{}", built_in.name);
                    }
                });
            }
        });
    }

    #[test]
    fn a_turn_comes_after_the_minutes_and_counts_the_time_that_the_tv_was_off() {
        assert_eq!(turn(1000, 1000, 1), None);
        assert_eq!(turn(1000, 1059, 1), None);
        assert_eq!(turn(1000, 1060, 1), Some((1, 1060)));
        assert_eq!(turn(1000, 1200, 1), Some((3, 1180)));
        assert_eq!(turn(1000, 10, 1), Some((0, 10)));
    }

    #[test]
    fn only_a_position_with_an_effect_is_movable() {
        let framing = |fit, zoom| Framing { fit, zoom, ..Default::default() };
        for size in [(1920, 1080), (3840, 2160), (1366, 768)] {
            assert!(same_shape(size));
            assert_eq!(movable(size, &framing(false, 100)), (false, false));
            assert_eq!(movable(size, &framing(false, 150)), (true, true));
        }
        assert!(!same_shape((1200, 1600)));
        assert_eq!(movable((1200, 1600), &framing(false, 100)), (false, true));
        assert_eq!(movable((1200, 1600), &framing(true, 100)), (true, false));
        assert_eq!(movable((3000, 1000), &framing(false, 100)), (true, false));
        assert_eq!(movable((3000, 1000), &framing(true, 100)), (false, true));
    }

    #[test]
    fn fit_keeps_the_whole_picture_and_fill_follows_the_position() {
        let picture = image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(20, 40, |_, y| {
            image::Rgba([if y < 20 { 255 } else { 0 }, 0, 0, 255])
        }));
        let mut framing = Framing { vertical: 0, ..Default::default() };
        assert_eq!(frame(picture.clone(), &framing).get_pixel(960, 540)[0], 255);
        framing.vertical = 100;
        assert_eq!(frame(picture.clone(), &framing).get_pixel(960, 540)[0], 0);
        framing.fit = true;
        let fitted = frame(picture, &framing);
        assert_eq!(fitted.get_pixel(960, 20)[0], 255);
        assert_eq!(fitted.get_pixel(960, 1040)[0], 0);
        assert_eq!(fitted.get_pixel(0, 0)[0], 15);
    }

    fn picture(top: u8, bottom: [u8; 3]) -> Vec<u8> {
        let mut rgba = Vec::new();
        for y in 0..108 {
            for _ in 0..192 {
                rgba.extend(if y < 40 { [top, top, top, 255] } else { [bottom[0], bottom[1], bottom[2], 255] });
            }
        }
        rgba
    }

    #[test]
    fn the_accent_follows_the_hue_of_the_picture() {
        let blue = theme(&picture(10, [20, 60, 200]), 192);
        let (r, g, b) = (blue.accent.red(), blue.accent.green(), blue.accent.blue());
        assert!(b > r && b > g && r > 120, "{:?}", blue.accent);
        let grey = theme(&picture(90, [90, 90, 90]), 192);
        assert_eq!(grey.accent.red(), grey.accent.blue());
    }
}
