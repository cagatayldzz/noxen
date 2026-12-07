//! The Noxen Mac interface: the history of the work done on this Mac, with buttons to run the next step.

mod format;
mod workspace;

use gpui_kit::*;
use std::borrow::Cow;

pub use workspace::Workspace;

actions!(noxen, [Quit]);

pub const TITLE_BAR_HEIGHT: Pixels = px(40.);
pub const MIN_WIDTH: f32 = 800.;
pub const MIN_HEIGHT: f32 = 500.;

pub struct Assets;

impl AssetSource for Assets {
  fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
    gpui_kit_assets::AllAssets.load(path)
  }

  fn list(&self, path: &str) -> Result<Vec<SharedString>> {
    gpui_kit_assets::AllAssets.list(path)
  }
}
