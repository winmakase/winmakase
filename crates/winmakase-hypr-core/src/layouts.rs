//! Windows' keyboard layouts, as Hyprland tells of its own.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Windows' own number for it.
    pub handle: usize,
    /// As XKB calls it: us, gb, de.
    pub code: String,
    /// As XKB describes it: English (US), German.
    pub name: String,
}

/// The layouts to choose from, and the one the window in front types with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layouts {
    pub all: Vec<Layout>,
    pub active: usize,
}

impl Default for Layouts {
    /// What Hyprland has when nobody chose any.
    fn default() -> Self {
        let us = Layout {
            handle: 0,
            code: "us".into(),
            name: "English (US)".into(),
        };
        Self {
            all: vec![us],
            active: 0,
        }
    }
}

impl Layouts {
    pub fn name(&self) -> &str {
        self.all.get(self.active).map_or("", |layout| &layout.name)
    }
}
