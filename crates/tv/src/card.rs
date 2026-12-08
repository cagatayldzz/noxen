//! Cards: one markup for the home rows, the search results and the detail screen's "similar titles" row.

use crate::{html::escape, store};
use noxen_tmdb::{image_url, Title};

/// A card with everything the info band and the detail screen need in `data-*` attributes. `class` is `poster` on
/// the home and search screens (a wide card with the title on it) and `rec` on the detail screen (a small poster).
/// Titles without a usable image give `None`. `list_path` says where the title came from (it decides movie or show
/// when TMDB does not).
pub fn html(title: &Title, list_path: &str, class: &str) -> Option<String> {
  let poster = title.poster_path.as_deref().map(|path| image_url(path, "w342"));
  let wide = title.backdrop_path.as_deref().map(|path| image_url(path, "w300"));
  // Wide cards show the backdrop (the poster, cropped, when there is none); the detail screen's row shows posters.
  let image = if class == "rec" { poster.clone()? } else { wide.or_else(|| poster.clone())? };
  let preview = title.backdrop_path.as_deref().map(|path| image_url(path, "w780")).or_else(|| poster.clone()).unwrap_or_default();
  let seen = if store::is_watched(title.kind(list_path), title.id) { "<i class=\"seen\">\u{2713}</i>" } else { "" };
  Some(format!(
    "<div class=\"{class}\" data-id=\"{}\" data-kind=\"{}\" data-title=\"{}\" data-meta=\"{}\" data-overview=\"{}\" data-backdrop=\"{}\" data-poster=\"{}\">\
     <img src=\"{image}\" alt=\"\" decoding=\"async\" loading=\"lazy\">{seen}<span>{}</span></div>",
    title.id,
    title.kind(list_path).as_str(),
    escape(&title.title),
    escape(&title.meta(list_path)),
    escape(&title.overview),
    escape(&preview),
    escape(&poster.unwrap_or_default()),
    escape(&title.title)
  ))
}
