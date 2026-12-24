//! The emergency card: one page to print, with blank lines to fill in by hand. The app never asks for what goes on it.
use crate::facts::Read;
use crate::moving::new_page;
use crate::passwords_system as system;
use std::path::PathBuf;

const PAGE: &str = include_str!("data/card.html");

#[derive(Default)]
pub struct Card { page: Option<PathBuf> }

impl Card {
    /// Put the card on the desktop and open it. Asking again opens the same one.
    pub fn make(&mut self) -> Read<String> {
        let path = match &self.page {
            Some(p) => p.clone(),
            None => new_page(&system::desktop()?, "Emergency card")?,
        };
        std::fs::write(&path, PAGE).map_err(|e| format!("The card couldn't be saved on your desktop ({:?}).", e.kind()))?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        system::open_file(&path)?;
        self.page = Some(path);
        Ok(name)
    }
}
