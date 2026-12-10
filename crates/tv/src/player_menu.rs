//! Player settings (quality, server, audio, subtitles) drawn by Noxen and driven by the remote. The lists come from the player's
//! own `vidrift:state` message; a choice goes back as `vidrift:set`.
//!
//! Nothing here may panic: in WebAssembly a panic leaves the app stuck for good. So lists can be empty, indexes are
//! never clamped between values that can cross, and the state is only borrowed for short, separate steps.

use crate::{
  html::{document, escape, sleep},
  player,
};
use std::cell::RefCell;
use wasm_bindgen::JsValue;

const MENU: &str = "player-menu";
/// While the menu is open the player is asked for its lists again this often: they fill in as the stream loads.
const REFRESH_MS: i32 = 1500;
/// Row label, the state field with the current value and the state field with the list of choices.
const ROWS: [(&str, &str, &str); 4] =
  [("Kalite", "quality", "qualities"), ("Server", "server", "servers"), ("Ses", "audio", "audios"), ("Altyazı", "subtitle", "subtitles")];

#[derive(Default)]
struct Setting {
  /// (value, label) as the player lists them.
  options: Vec<(String, String)>,
  current: String,
  listed: bool,
}

#[derive(Default)]
struct Menu {
  settings: [Setting; ROWS.len()],
  row: usize,
  /// True once the player has sent its state (an empty audio list then means a single track).
  ready: bool,
}

thread_local! {
  static MENU_STATE: RefCell<Menu> = RefCell::new(Menu::default());
}

/// Runs `action` on the state; `None` when it is busy (never a panic).
fn with<R>(action: impl FnOnce(&mut Menu) -> R) -> Option<R> {
  MENU_STATE.with(|menu| menu.try_borrow_mut().ok().map(|mut menu| action(&mut menu)))
}

pub fn is_open() -> bool {
  document().and_then(|d| d.get_element_by_id(MENU)).is_some()
}

fn text(value: &JsValue) -> Option<String> {
  value.as_string().or_else(|| value.as_f64().map(|number| number.to_string()))
}

fn get(object: &JsValue, key: &str) -> JsValue {
  js_sys::Reflect::get(object, &key.into()).unwrap_or(JsValue::UNDEFINED)
}

/// Takes the lists and current choices from a `vidrift:state` message.
pub fn update(state: &JsValue) {
  if !state.is_object() {
    return;
  }
  with(|menu| {
    menu.ready = true;
    for (setting, (_, current, list)) in menu.settings.iter_mut().zip(ROWS) {
      let items = get(state, list);
      if js_sys::Array::is_array(&items) {
        setting.listed = true;
        setting.options = js_sys::Array::from(&items)
          .iter()
          .filter(|item| current != "server" || text(&get(item, "state")).as_deref() != Some("failed"))
          .filter_map(|item| {
            let value = text(&get(&item, "value"))?;
            let label = text(&get(&item, "label")).unwrap_or_else(|| value.clone());
            Some((value, label))
          })
          .collect();
      }
      if let Some(value) = text(&get(state, current)) {
        setting.current = value;
      }
    }
  });
  render();
}

/// Drops the previous video's settings before its replacement starts loading.
pub fn reset() {
  with(|menu| *menu = Menu::default());
}

/// Opens the menu (the first row selected) and keeps asking the player for its lists while it is open.
pub fn open() {
  if is_open() {
    return;
  }
  let (Some(document), Some(layer)) = (document(), document().and_then(|d| d.get_element_by_id("player"))) else { return };
  let Ok(menu) = document.create_element("div") else { return };
  menu.set_id(MENU);
  let _ = layer.append_child(&menu);
  with(|menu| menu.row = 0);
  render();
  player::request_state();
  wasm_bindgen_futures::spawn_local(async {
    while is_open() {
      sleep(REFRESH_MS).await;
      if is_open() {
        player::request_state();
      }
    }
  });
}

pub fn close() {
  if let Some(menu) = document().and_then(|d| d.get_element_by_id(MENU)) {
    menu.remove();
  }
}

/// Up and down: the row.
pub fn move_row(delta: i32) {
  with(|menu| {
    let last = ROWS.len() - 1;
    menu.row = if delta < 0 { menu.row.saturating_sub(1) } else { (menu.row + 1).min(last) };
  });
  render();
}

/// Left and right: the previous or next choice of the row (around at the ends), applied at once.
pub fn change(delta: i32) {
  let picked = with(|menu| {
    let row = menu.row;
    let setting = menu.settings.get_mut(row)?;
    let count = setting.options.len();
    if count == 0 {
      return None;
    }
    let at = setting.options.iter().position(|(value, _)| *value == setting.current);
    let next = if delta < 0 { at.map_or(count - 1, |at| (at + count - 1) % count) } else { at.map_or(0, |at| (at + 1) % count) };
    let value = setting.options.get(next)?.0.clone();
    if value == setting.current {
      return None;
    }
    setting.current = value.clone();
    Some((ROWS.get(row)?.1, value))
  })
  .flatten();
  if let Some((field, value)) = picked {
    player::set(field, JsValue::from_str(&value));
  }
  render();
}

fn render() {
  let Some(menu_element) = document().and_then(|d| d.get_element_by_id(MENU)) else { return };
  let html = with(|menu| {
    let rows: String = menu
      .settings
      .iter()
      .zip(ROWS)
      .enumerate()
      .map(|(index, (setting, (name, field, _)))| {
        let value = if setting.options.is_empty() && field == "audio" && menu.ready {
          // The player leaves the audio list empty when the title has only one track.
          "Tek ses".to_string()
        } else if field == "server" && setting.listed && setting.options.is_empty() {
          "No servers available".to_string()
        } else if setting.options.is_empty() {
          "Yükleniyor\u{2026}".to_string()
        } else {
          let label = setting.options.iter().find(|(value, _)| *value == setting.current).map(|(_, label)| label.as_str());
          let shown = label.unwrap_or(setting.current.as_str());
          escape(if shown == "Off" { "Kapalı" } else { shown })
        };
        let arrows = setting.options.iter().any(|(value, _)| *value != setting.current);
        let (left, right) = if arrows { ("\u{25C0}", "\u{25B6}") } else { ("", "") };
        format!(
          "<div class=\"pm-row{}\"><span>{name}</span><b><i>{left}</i> {value} <i>{right}</i></b></div>",
          if index == menu.row { " focus" } else { "" }
        )
      })
      .collect();
    format!("{rows}<p>\u{25B2}\u{25BC} seç \u{00B7} \u{25C0}\u{25B6} değiştir \u{00B7} Tamam kapat</p>")
  });
  if let Some(html) = html {
    menu_element.set_inner_html(&html);
  }
}
