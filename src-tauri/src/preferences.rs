//! One persisted coat, pointer and animation model for all desktop hosts.
use crate::settings;
use serde::{Deserialize, Serialize};
pub const BLACK: u32 = 0x101016;
pub const ORANGE: u32 = 0xe87828;
pub const CORAL: u32 = 0xed7651;
pub const DESIGNS: [&str; 5] = ["Solid", "Bullseye", "Star", "Stripes", "Yarn"];

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct Ball {
    pub color: u32,
    pub design: u8,
}

impl Ball {
    fn valid(self) -> bool {
        self.color <= 0xffffff && (self.design as usize) < DESIGNS.len()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub size: u8,
    pub color: u32,
    pub sound: bool,
    pub outline: bool,
    pub stripes: bool,
    pub park_on_edit: bool,
    pub recording: bool,
    pub pointer: Ball,
    pub toy: Ball,
    pub studio: settings::Studio,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            studio: settings::Studio::default(),
            size: 100,
            color: BLACK,
            sound: true,
            outline: true,
            stripes: false,
            park_on_edit: true,
            recording: false,
            pointer: Ball {
                color: BLACK,
                design: 0,
            },
            toy: Ball {
                color: CORAL,
                design: 4,
            },
        }
    }
}

impl Settings {
    pub fn valid(self) -> bool {
        (65..=140).contains(&self.size)
            && self.color <= 0xffffff
            && self.pointer.valid()
            && self.toy.valid()
            && self.studio.valid()
    }
}

impl Settings {
    pub fn canvas_config(&self) -> serde_json::Result<String> {
        Ok(format!(
            "window.configureCat?.({}, {}, {}, {}, {}, {}, {}, {}, {})",
            self.size,
            self.color,
            self.outline,
            self.pointer.color,
            self.pointer.design,
            self.toy.color,
            self.toy.design,
            self.stripes,
            serde_json::to_string(&self.studio)?
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrade_and_remember_outline() {
        let mut prefs: Settings =
            serde_json::from_str(r#"{"color":35,"size":75,"sound":false}"#).unwrap();
        assert!(prefs.outline && prefs.color == 35 && prefs.size == 75 && !prefs.sound);
        prefs.outline = false;
        assert!(!prefs.stripes);
        assert!(prefs.park_on_edit && !prefs.recording);
        prefs.park_on_edit = false;
        prefs.recording = true;
        prefs.stripes = true;
        assert_eq!(prefs.pointer.color, BLACK);
        assert_eq!(prefs.toy.design, 4);
        prefs.pointer = Ball {
            color: 0x001abc,
            design: 2,
        };
        prefs.toy = Ball {
            color: 0x1c9957,
            design: 3,
        };
        let loaded: Settings =
            serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert!(!loaded.outline && loaded.stripes);
        assert!(!loaded.park_on_edit && loaded.recording);
        assert!(loaded.pointer == prefs.pointer && loaded.toy == prefs.toy);
    }
}
