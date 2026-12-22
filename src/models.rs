//! The Slint models. They stay the same while the window lives, and an update changes only the rows that differ, so
//! Slint keeps the elements and their animations.
use crate::Card;
use crate::icon::{self, Icon};
use slint::{Color, Image, Model, ModelRc, VecModel};
use std::rc::Rc;

pub const APP: i32 = 0;
pub const FOLDER: i32 = 1;
pub const SOURCE: i32 = 4;

#[derive(Clone)]
pub struct Art {
    pub image: Image,
    pub aspect: f32,
    face: Color,
    whole: bool,
    /// The picture is a 16:9 banner that fills the tile.
    banner: bool,
}

impl Art {
    pub fn new(icon: Icon) -> Art {
        let ratio = |icon: &Icon| icon.width as f32 / icon.height.max(1) as f32;
        if ratio(&icon) >= 1.5 {
            return Art { aspect: ratio(&icon), image: Image::from_rgba8(icon.pixels), face: NEUTRAL, whole: false, banner: true };
        }
        let logo = icon::logo(icon);
        Art { aspect: ratio(&logo.icon), image: Image::from_rgba8(logo.icon.pixels), face: logo.face, whole: logo.whole, banner: false }
    }
}

/// The face of a folder, a device and a banner that is not decoded yet.
pub const NEUTRAL: Color = Color::from_rgb_u8(0x3b, 0x45, 0x60);

/// The faces of apps without an icon.
const FACES: [Color; 8] = [
    Color::from_rgb_u8(0x2f, 0x6d, 0xb5),
    Color::from_rgb_u8(0x1f, 0x7f, 0x7a),
    Color::from_rgb_u8(0x6a, 0x4f, 0xb3),
    Color::from_rgb_u8(0xb0, 0x4a, 0x6d),
    Color::from_rgb_u8(0xb5, 0x5a, 0x2c),
    Color::from_rgb_u8(0x3f, 0x7d, 0x4a),
    Color::from_rgb_u8(0x46, 0x59, 0xa8),
    Color::from_rgb_u8(0x8a, 0x46, 0x9c),
];

/// The same app always gets the same face.
fn plain(label: &str) -> Color {
    let hash = label.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    FACES[(hash >> 16) as usize % FACES.len()]
}

/// Puts a zero-width space between a lower-case and an upper-case letter, so a long word such as "TizenBrewStandalone"
/// wraps at a word of its own and not in the middle of a word.
fn breakable(label: &str) -> String {
    let mut out = String::with_capacity(label.len() + 8);
    let mut previous = None;
    for c in label.chars() {
        if previous.is_some_and(char::is_lowercase) && c.is_uppercase() {
            out.push('\u{200B}');
        }
        out.push(c);
        previous = Some(c);
    }
    out
}

pub fn card(kind: i32, label: &str, art: Option<&Art>, checked: bool) -> Card {
    let letter: String = label.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    let face = match art {
        Some(art) => art.face,
        None if kind == APP => plain(label),
        None => NEUTRAL,
    };
    Card {
        label: breakable(label).into(),
        word: label.split_whitespace().max_by_key(|word| word.chars().count()).unwrap_or_default().into(),
        letter: letter.into(),
        icon: art.map(|a| a.image.clone()).unwrap_or_default(),
        has_icon: art.is_some(),
        aspect: art.map_or(1.0, |a| a.aspect),
        face,
        light: icon::light(face),
        whole: art.is_some_and(|a| a.whole),
        banner: art.is_some_and(|a| a.banner),
        port: Default::default(),
        renamed: false,
        kind,
        checked,
    }
}

pub struct List<T: Clone + 'static> {
    pub model: Rc<VecModel<T>>,
}

impl<T: Clone + PartialEq + 'static> List<T> {
    pub fn new() -> List<T> {
        List { model: Rc::new(VecModel::default()) }
    }

    pub fn rc(&self) -> ModelRc<T> {
        ModelRc::from(self.model.clone())
    }

    /// Makes the model equal to `items` with the fewest changes.
    pub fn set(&self, items: Vec<T>) {
        let old = self.model.row_count();
        for (i, item) in items.iter().enumerate() {
            if i < old {
                if self.model.row_data(i).as_ref() != Some(item) {
                    self.model.set_row_data(i, item.clone());
                }
            } else {
                self.model.push(item.clone());
            }
        }
        for i in (items.len()..old).rev() {
            self.model.remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camel_case_label_breaks_between_its_words() {
        assert_eq!(breakable("TizenBrewStandalone"), "Tizen\u{200B}Brew\u{200B}Standalone");
        assert_eq!(breakable("HDMI 3"), "HDMI 3");
        assert_eq!(breakable("YouTube TV"), "You\u{200B}Tube TV");
        assert_eq!(breakable("Plex"), "Plex");
    }
}
