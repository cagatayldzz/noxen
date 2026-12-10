//! Inline season and episode rows on a show's detail screen.

use super::{current, current_seed, focus::set_focus, play};
use crate::{
  api,
  html::{document, escape},
};
use noxen_tmdb::{image_url, parse_episodes, season_url, Episode, EpisodeNumber, Season};
use web_sys::Element;

pub(super) const SHELL: &str = r#"<section class="d-episode-section" aria-labelledby="d-episode-heading">
  <h2 id="d-episode-heading">Episodes</h2>
  <div id="d-episode-content"><p>Loading seasons…</p></div>
</section>"#;

fn element(id: &str) -> Option<Element> {
  document()?.get_element_by_id(id)
}

pub(super) fn status(message: &str) {
  if let Some(content) = element("d-episode-content") {
    content.set_inner_html(&format!("<p>{}</p>", escape(message)));
  }
}

pub(super) fn show(seasons: &[Season]) {
  let (Some(seed), Some(content)) = (current_seed(), element("d-episode-content")) else { return };
  let mut seasons: Vec<_> = seasons.iter().map(|season| season.season_number).collect();
  if seasons.is_empty() {
    return status("No seasons available");
  }
  seasons.sort_unstable_by_key(|&number| (number == 0, number));
  seasons.dedup();
  let sections: String = seasons
    .iter()
    .map(|&season| {
      let label = if season == 0 { "Specials".to_owned() } else { format!("Season {season}") };
      format!(
        r#"<section class="d-season" aria-labelledby="d-season-{season}">
        <h3 id="d-season-{season}">{label}</h3>
        <div class="d-row d-episode-row" data-season="{season}" aria-busy="true">{LOADING}</div></section>"#
      )
    })
    .collect();
  content.set_inner_html(&sections);
  let rows = content.children();
  let rows: Vec<_> = (0..rows.length()).filter_map(|index| rows.item(index)?.last_element_child()).collect();

  // Load the first rows together and keep the number of simultaneous requests bounded on TV.
  const PARALLEL_REQUESTS: usize = 3;
  for lane in 0..PARALLEL_REQUESTS.min(rows.len()) {
    let queue: Vec<_> = rows.iter().skip(lane).step_by(PARALLEL_REQUESTS).cloned().collect();
    wasm_bindgen_futures::spawn_local(async move {
      for row in queue {
        if !row.is_connected() {
          break;
        }
        load(seed.id, row).await;
      }
    });
  }
}

const LOADING: &str = r#"<div class="d-episode-status" data-action="episode-status">Loading episodes…</div>"#;

pub(super) fn activate(focused: &Element) {
  match focused.get_attribute("data-action").as_deref() {
    Some("episode") => {
      let Some(season) = focused.get_attribute("data-season").and_then(|n| n.parse().ok()) else { return };
      let Some(episode) = focused.get_attribute("data-number").and_then(|n| n.parse().ok()) else { return };
      play(Some(EpisodeNumber { season, episode }));
    }
    Some("retry-season") => {
      let (Some(seed), Some(row)) = (current_seed(), focused.parent_element()) else { return };
      let _ = row.set_attribute("aria-busy", "true");
      replace_row(&row, LOADING);
      wasm_bindgen_futures::spawn_local(load(seed.id, row));
    }
    _ => {}
  }
}

async fn load(id: u64, row: Element) {
  let Some(season) = row.get_attribute("data-season").and_then(|n| n.parse().ok()) else { return };
  let result = api::get(&season_url(id, season, api::LANGUAGE)).await.and_then(|body| parse_episodes(&body));
  if !row.is_connected() {
    return;
  }
  let markup = match result {
    Ok(mut items) if !items.is_empty() => {
      items.sort_unstable_by_key(|episode| episode.episode_number);
      items.iter().map(|episode| episode_html(season, episode)).collect()
    }
    Ok(_) => r#"<div class="d-episode-status" data-action="episode-status">No episodes available</div>"#.to_owned(),
    Err(_) => r#"<div class="d-button" data-action="retry-season">Could not load episodes. Press OK to retry.</div>"#.to_owned(),
  };
  let _ = row.remove_attribute("aria-busy");
  replace_row(&row, &markup);
}

fn replace_row(row: &Element, markup: &str) {
  let focused = current().and_then(|item| item.parent_element()).as_ref() == Some(row);
  row.set_inner_html(markup);
  if focused {
    if let Some(first) = row.first_element_child() {
      set_focus(&first);
    }
  }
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
