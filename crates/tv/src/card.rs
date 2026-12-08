//! Poster cards: one markup for the home rows and the detail screen's "similar titles" row.

use crate::{html::escape, store};
use noxen_tmdb::{image_url, Title};

/// A card with everything the banner and the detail screen need in `data-*` attributes. `class` is `poster` on the
/// home screen and `rec` on the detail screen. Titles without a poster give `None`. `list_path` says where the title
/// came from (it decides movie or show when TMDB does not).
pub fn html(title: &Title, list_path: &str, class: &str) -> Option<String> {
  let poster = image_url(title.poster_path.as_deref()?, "w342");
  let backdrop = title.backdrop_path.as_deref().or(title.poster_path.as_deref()).map(|p| image_url(p, "w1280")).unwrap_or_default();
  let seen = if store::is_watched(title.kind(list_path), title.id) { "<i class=\"seen\">\u{2713}</i>" } else { "" };
  Some(format!(
    "<div class=\"{class}\" data-id=\"{}\" data-kind=\"{}\" data-title=\"{}\" data-meta=\"{}\" data-overview=\"{}\" data-backdrop=\"{}\">\
     <img src=\"{poster}\" alt=\"\" decoding=\"async\" loading=\"lazy\">{seen}<span>{}</span></div>",
    title.id,
    title.kind(list_path).as_str(),
    escape(&title.title),
    escape(&title.meta(list_path)),
    escape(&title.overview),
    escape(&backdrop),
    escape(&title.title)
  ))
}
