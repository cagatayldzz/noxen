//! Season and episode picker within a show's detail screen.

use super::{current, current_seed, focus::set_focus, play, DETAILS};
use crate::{
  api,
  html::{document, escape},
  toast,
};
use noxen_tmdb::{image_url, parse_episodes, season_url, Episode, EpisodeNumber};
use web_sys::Element;

const PICKER: &str = "d-episode-picker";

fn element(id: &str) -> Option<Element> {
  document()?.get_element_by_id(id)
}

pub(super) fn open() {
  let (Some(detail), Some(document), Some(seed)) = (element(super::OVERLAY), document(), current_seed()) else { return };
  let Some(mut seasons) =
    DETAILS.with(|details| details.borrow().as_ref().map(|details| details.seasons.iter().map(|season| season.season_number).collect::<Vec<_>>()))
  else {
    return toast::show("Season information is unavailable");
  };
  if seasons.is_empty() {
    return toast::show("No seasons available");
  }
  // Put specials after regular seasons and start on the first regular season.
  seasons.sort_unstable_by_key(|&number| (number == 0, number));
  let buttons: String = seasons
    .into_iter()
    .map(|number| {
      let label = if number == 0 { "Specials".to_owned() } else { format!("Season {number}") };
      format!(r#"<div class="d-button" data-action="season" data-number="{number}">{label}</div>"#)
    })
    .collect();

  let Ok(picker) = document.create_element("section") else { return };
  picker.set_id(PICKER);
  picker.set_inner_html(&format!(
    r#"<h2>Episodes</h2><p class="d-picker-title">{}</p><div id="d-seasons" class="d-picker-row">{buttons}</div>
    <div id="d-episode-content"></div>"#,
    escape(&seed.title)
  ));
  let _ = detail.append_child(&picker);
  if let Some(first) = element("d-seasons").and_then(|row| row.first_element_child()) {
    set_focus(&first);
    load(&first, false);
  }
}

pub(super) fn close() -> bool {
  let Some(picker) = element(PICKER) else { return false };
  picker.remove();
  if let Some(button) = document().and_then(|d| d.query_selector(r#"#d-actions [data-action="episodes"]"#).ok().flatten()) {
    set_focus(&button);
  }
  true
}

pub(super) fn is_open() -> bool {
  element(PICKER).is_some()
}

pub(super) fn step(focused: &Element, rows: i32, columns: i32) -> Option<Element> {
  if columns > 0 {
    return focused.next_element_sibling();
  }
  if columns < 0 {
    return focused.previous_element_sibling();
  }
  match (focused.get_attribute("data-action").as_deref(), rows) {
    (Some("season"), 1) => first_episode(),
    (Some("episode"), -1) => element("d-seasons")?.query_selector(r#"[aria-current="true"]"#).ok().flatten(),
    _ => None,
  }
}

pub(super) fn activate(focused: &Element) {
  if focused.get_attribute("data-action").as_deref() == Some("season") {
    load(focused, true);
  } else if let (Some(season), Some(episode)) = (focused.get_attribute("data-season").and_then(|n| n.parse().ok()), number(focused)) {
    play(Some(EpisodeNumber { season, episode }));
  }
}

fn first_episode() -> Option<Element> {
  element("d-episodes")?.query_selector("[data-action=episode]").ok().flatten()
}

fn number(button: &Element) -> Option<u32> {
  button.get_attribute("data-number")?.parse().ok()
}

fn load(button: &Element, enter_list: bool) {
  let (Some(seed), Some(season), Some(content), Some(row)) = (current_seed(), number(button), element("d-episode-content"), button.parent_element())
  else {
    return;
  };
  if button.has_attribute("aria-current") {
    if let Some(first) = first_episode() {
      set_focus(&first);
      return;
    }
  }
  if let Ok(Some(previous)) = row.query_selector("[aria-current]") {
    let _ = previous.remove_attribute("aria-current");
  }
  let _ = button.set_attribute("aria-current", "true");
  // Each selection creates a new row. Old requests can only update their own detached row.
  content.set_inner_html(r#"<div id="d-episodes" class="d-picker-row"><p>Loading episodes…</p></div>"#);
  let Some(episodes) = content.first_element_child() else { return };
  let button = button.clone();
  wasm_bindgen_futures::spawn_local(async move {
    let result = api::get(&season_url(seed.id, season, api::LANGUAGE)).await.and_then(|body| parse_episodes(&body));
    let (markup, has_episodes) = match result {
      Ok(mut items) if !items.is_empty() => {
        items.sort_unstable_by_key(|episode| episode.episode_number);
        (items.iter().map(|episode| episode_html(season, episode)).collect(), true)
      }
      Ok(_) => ("<p>No episodes available</p>".to_owned(), false),
      Err(_) => ("<p>Could not load episodes. Press OK on the season to retry.</p>".to_owned(), false),
    };
    episodes.set_inner_html(&markup);
    if has_episodes && enter_list && episodes.is_connected() && current().as_ref() == Some(&button) {
      if let Some(first) = episodes.first_element_child() {
        set_focus(&first);
      }
    }
  });
}

fn episode_html(season: u32, episode: &Episode) -> String {
  let number = episode.episode_number;
  let image = episode
    .still_path
    .as_deref()
    .map_or_else(String::new, |path| format!(r#"<img loading="lazy" src="{}" alt="">"#, escape(&image_url(path, "w300"))));
  let runtime = episode.runtime.filter(|&minutes| minutes > 0).map_or_else(String::new, |minutes| format!(" · {minutes} min"));
  let name = if episode.name.is_empty() { format!("Episode {number}") } else { escape(&episode.name) };
  format!(
    r#"<div class="d-button d-episode" data-action="episode" data-season="{season}" data-number="{number}">
    <div class="d-episode-still">{image}</div><span>Episode {number}{runtime}</span><strong>{name}</strong></div>"#
  )
}
