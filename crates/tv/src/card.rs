//! Cards: one markup for the home rows, the search results and the detail screen's "similar titles" row.

use crate::{html::escape, store};
use noxen_tmdb::{image_url, Title};

/// How a card looks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Style {
  /// A tall poster with a badge ("YENİ", "EN ÇOK BEĞENİLEN"): the home rows and the search results.
  Poster,
  /// A wide (16:9) card with the title and rating under it: the home rows.
  Wide,
  /// A wide card with a big rank number beside it: the "İlk 10" row.
  Ranked(usize),
  /// A small poster on the detail screen.
  Rec,
}

/// The badge over a poster's corner: what makes the title worth a look.
fn badge(title: &Title) -> Option<&'static str> {
  let this_year = js_sys::Date::new_0().get_full_year().to_string();
  if title.year() == Some(this_year.as_str()) {
    Some("YENİ")
  } else if title.vote_average >= 8.0 {
    Some("EN ÇOK BEĞENİLEN")
  } else {
    None
  }
}

/// A card with everything the hero and the detail screen need in `data-*` attributes. Titles without a usable image
/// give `None`. `list_path` says where the title came from (it decides movie or show when TMDB does not).
pub fn html(title: &Title, list_path: &str, style: Style) -> Option<String> {
  let poster = title.poster_path.as_deref().map(|path| image_url(path, "w342"));
  let wide = title.backdrop_path.as_deref().map(|path| image_url(path, "w300"));
  let (class, image) = match style {
    Style::Poster => ("poster", poster.clone()?),
    Style::Wide => ("poster wide", wide.or_else(|| poster.clone())?),
    Style::Ranked(_) => ("poster ranked", wide.or_else(|| poster.clone())?),
    Style::Rec => ("rec", poster.clone()?),
  };
  let preview = title.backdrop_path.as_deref().map(|path| image_url(path, "w1280")).or_else(|| poster.clone()).unwrap_or_default();
  let seen = if store::is_watched(title.kind(list_path), title.id) { "<i class=\"seen\">\u{2713}</i>" } else { "" };
  let tag = match (style, badge(title)) {
    (Style::Poster | Style::Wide, Some(text)) => format!("<em class=\"badge\">{text}</em>"),
    _ => String::new(),
  };
  let thumb = format!("<img src=\"{image}\" alt=\"\" decoding=\"async\" loading=\"lazy\">{tag}{seen}<span>{}</span>", escape(&title.title));
  let caption = format!(
    "<div class=\"cap\"><b>{}</b><i>\u{2605} {:.1}{}</i></div>",
    escape(&title.title),
    title.vote_average,
    title.year().map(|year| format!(" \u{B7} {year}")).unwrap_or_default()
  );
  let inner = match style {
    Style::Wide => format!("<div class=\"thumb\">{thumb}</div>{caption}"),
    Style::Ranked(rank) => format!("<b class=\"rank\">{rank}</b><div class=\"thumb\">{thumb}</div>"),
    _ => thumb,
  };
  Some(format!(
    "<div class=\"{class}\" data-id=\"{}\" data-kind=\"{}\" data-title=\"{}\" data-meta=\"{}\" data-overview=\"{}\" data-backdrop=\"{}\">{inner}</div>",
    title.id,
    title.kind(list_path).as_str(),
    escape(&title.title),
    escape(&title.meta(list_path)),
    escape(&title.overview),
    escape(&preview),
  ))
}
