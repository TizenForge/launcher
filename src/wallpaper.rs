//! The wallpapers: the built-in wallpapers, the saved wallpapers in `wallpapers`, and the framing of a wallpaper.
use crate::settings::Framing;
use slint::{Rgba8Pixel, SharedPixelBuffer};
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
    pub fn load(&self, framing: &Framing) -> Result<SharedPixelBuffer<Rgba8Pixel>, String> {
        let full = match self {
            Wallpaper::BuiltIn(built_in) => built_in.image()?.into_rgba8(),
            Wallpaper::File(path) => frame(picture(&read(path).map_err(|e| e.to_string())?)?, framing),
        };
        Ok(SharedPixelBuffer::clone_from_slice(full.as_raw(), full.width(), full.height()))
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

/// The colour of the shade: `Theme.back` of tizenforge-ui.
const BACK: [f32; 3] = [13.0, 15.0, 19.0];

/// The contrast of white text on a pixel under a shade.
fn contrast(pixel: &Rgba8Pixel, shade: f32) -> f32 {
    let light = |value: u8, back: f32| {
        let c = (f32::from(value) * (1.0 - shade) + back * shade) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    1.05 / (0.2126 * light(pixel.r, BACK[0]) + 0.7152 * light(pixel.g, BACK[1]) + 0.0722 * light(pixel.b, BACK[2]) + 0.05)
}

/// The weakest shade that gives the large clock and its date a contrast of 4.5 to 1. A dark wallpaper needs none.
pub fn shade(picture: &SharedPixelBuffer<Rgba8Pixel>) -> f32 {
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let mut shade = 0.0;
    // The clock stays in this part of the screen with each tile size. A grid of samples is enough.
    for row in picture.as_slice().chunks_exact(width.max(1)).take(height * 82 / 100).skip(height * 54 / 100).step_by(4) {
        for pixel in row[..width * 27 / 100].iter().skip(width * 4 / 100).step_by(4) {
            while contrast(pixel, shade) < 4.8 {
                shade += 0.02;
            }
        }
    }
    shade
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
                        let pixels = Wallpaper::BuiltIn(built_in).load(&Framing::default()).unwrap();
                        assert_eq!((pixels.width(), pixels.height()), (1920, 1080), "{}", built_in.name);
                        assert!(pixels.as_slice().iter().all(|pixel| pixel.a == 255), "{}", built_in.name);
                    }
                });
            }
        });
    }

    #[test]
    fn the_shade_keeps_the_clock_legible_and_leaves_a_dark_picture_alone() {
        let picture = |value: u8| SharedPixelBuffer::clone_from_slice(&[value, value, value, 255].repeat(192 * 108), 192, 108);
        assert_eq!(shade(&picture(40)), 0.0);
        let white = shade(&picture(255));
        assert!((0.5..0.65).contains(&white), "{white}");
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
}
