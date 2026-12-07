//! The Noxen Mac interface: a step-by-step guide to the TV, the history of work done on this Mac, and Settings.

mod format;
mod guide_view;
mod history_view;
pub mod i18n;
mod settings_view;
mod sidebar;
mod theme;
mod widgets;
mod workspace;

use gpui_kit::{component::Theme, *};
use std::borrow::Cow;

pub use workspace::Workspace;

actions!(noxen, [Quit]);

pub const TITLE_BAR_HEIGHT: Pixels = px(40.);
pub const MIN_WIDTH: f32 = 860.;
pub const MIN_HEIGHT: f32 = 540.;

/// The Geist typeface (SIL Open Font License, see `assets/fonts/OFL.txt`).
const GEIST: [&[u8]; 4] = [
  include_bytes!("../assets/fonts/Geist-Regular.ttf"),
  include_bytes!("../assets/fonts/Geist-Medium.ttf"),
  include_bytes!("../assets/fonts/Geist-SemiBold.ttf"),
  include_bytes!("../assets/fonts/Geist-Bold.ttf"),
];

/// Makes Geist the interface font. Without it the system font stays, so a failure is only logged.
pub fn install_fonts(cx: &mut App) {
  match cx.text_system().add_fonts(GEIST.iter().map(|font| Cow::Borrowed(*font)).collect()) {
    Ok(()) => Theme::update(cx, |theme| theme.font_family = "Geist".into()),
    Err(error) => eprintln!("Could not load the Geist font: {error}"),
  }
}

pub struct Assets;

impl AssetSource for Assets {
  fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
    gpui_kit_assets::AllAssets.load(path)
  }

  fn list(&self, path: &str) -> Result<Vec<SharedString>> {
    gpui_kit_assets::AllAssets.list(path)
  }
}
