//! Cards: one markup for the home rows, the search results, the profile lists and the detail screen's "similar titles" row.

use crate::{html::escape, store};
use noxen_tmdb::{image_url, Title};

/// How a card looks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Style {
  /// A home row card: a small landscape picture, a tall poster in the row that has focus, and a big landscape picture
  /// (with title and tag) on the card that has focus.
  Wide,
  /// Like `Wide`, with a big rank number beside it: the "İlk 10" row.
  Ranked(usize),
  /// A plain poster in a grid: the search results and the profile lists.
  Tile,
  /// A small poster on the detail screen.
  Rec,
}

/// The tag over a card: what makes the title worth a look.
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

/// "2 sa. 35 dk. kaldı" for a title that was left in the middle.
fn time_left(seconds: f64) -> String {
  let minutes = (seconds / 60.0).ceil() as u64;
  if minutes >= 60 {
    format!("{} sa. {} dk. kaldı", minutes / 60, minutes % 60)
  } else {
    format!("{minutes} dk. kaldı")
  }
}

/// A card with everything the detail screen and the row's text need in `data-*` attributes. Titles without a usable
/// image give `None`. `list_path` says where the title came from (it decides movie or show when TMDB does not).
pub fn html(title: &Title, list_path: &str, style: Style) -> Option<String> {
  let poster = title.poster_path.as_deref().map(|path| image_url(path, "w342"));
  let wide = title.backdrop_path.as_deref().map(|path| image_url(path, "w780")).or_else(|| poster.clone());
  let kind = title.kind(list_path);
  let preview = title.backdrop_path.as_deref().map(|path| image_url(path, "w1280")).or_else(|| poster.clone()).unwrap_or_default();
  let seen = if store::is_watched(kind, title.id) { "<i class=\"seen\">\u{2713}</i>" } else { "" };
  let tag = badge(title).map(|text| format!("<em class=\"badge\">{text}</em>")).unwrap_or_default();
  // What the row prints under the focused card: the facts and the story (or, for a title left in the middle, the time).
  let (mut meta, mut overview) = (title.meta(list_path), title.overview.clone());
  let mut bar = String::new();
  if let Some((time, length)) = store::progress_info(&format!("{}:{}", kind.as_str(), title.id)).filter(|_| list_path == crate::library::CONTINUE) {
    meta = title.title.clone();
    overview = time_left((length - time).max(0.0));
    bar = format!("<div class=\"bar\"><i style=\"width:{:.0}%\"></i></div>", (time / length.max(1.0) * 100.0).clamp(0.0, 100.0));
  }
  let (class, inner) = match style {
    Style::Tile => ("poster tile", format!("<img src=\"{}\" alt=\"\" decoding=\"async\" loading=\"lazy\">{tag}{seen}", poster?)),
    Style::Rec => ("rec", format!("<img src=\"{}\" alt=\"\" decoding=\"async\" loading=\"lazy\">", poster?)),
    Style::Wide | Style::Ranked(_) => {
      let rank = if let Style::Ranked(n) = style { format!("<b class=\"rank\">{n}</b>") } else { String::new() };
      let class = if matches!(style, Style::Ranked(_)) { "poster wide ranked" } else { "poster wide" };
      let ph = poster.map(|url| format!("<img class=\"ph\" src=\"{url}\" alt=\"\" decoding=\"async\" loading=\"lazy\">")).unwrap_or_default();
      (
        class,
        format!(
          "{rank}<div class=\"pic\">{ph}<img class=\"ls\" src=\"{}\" alt=\"\" decoding=\"async\" loading=\"lazy\">{seen}{bar}\
           <div class=\"ov\"><b>{}</b>{tag}</div></div>",
          wide?,
          escape(&title.title)
        ),
      )
    }
  };
  Some(format!(
    "<div class=\"{class}\" data-id=\"{}\" data-kind=\"{}\" data-title=\"{}\" data-meta=\"{}\" data-overview=\"{}\" data-backdrop=\"{}\">{inner}</div>",
    title.id,
    kind.as_str(),
    escape(&title.title),
    escape(&meta),
    escape(&overview),
    escape(&preview),
  ))
}
