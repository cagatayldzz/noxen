//! Player settings (quality, server, audio, subtitles) drawn by Noxen and driven by the remote. The lists come from the player's
//! own `vidrift:state` message; edits are staged until Save sends `vidrift:set`.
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
const SERVER_ROW: usize = 1;
const SAVE_ROW: usize = ROWS.len();
/// Row label, the state field with the current value and the state field with the list of choices.
const ROWS: [(&str, &str, &str); 4] =
  [("Kalite", "quality", "qualities"), ("Server", "server", "servers"), ("Ses", "audio", "audios"), ("Altyazı", "subtitle", "subtitles")];

#[derive(Default)]
struct Setting {
  /// (value, label) as the player lists them.
  options: Vec<(String, String)>,
  current: String,
  draft: Option<String>,
  listed: bool,
}

impl Setting {
  fn shown(&self) -> &str {
    self.draft.as_deref().unwrap_or(&self.current)
  }
}

#[derive(Default)]
struct Menu {
  settings: [Setting; ROWS.len()],
  row: usize,
  /// True once the player has sent its state (an empty audio list then means a single track).
  ready: bool,
}

impl Menu {
  // Stream-specific choices use IDs from the active server, so save them separately from server changes.
  fn can_edit(&self, row: usize) -> bool {
    if row == SERVER_ROW {
      self.settings.iter().enumerate().all(|(index, setting)| index == SERVER_ROW || setting.draft.is_none())
    } else {
      self.settings[SERVER_ROW].draft.is_none()
    }
  }

  fn discard(&mut self) {
    for setting in &mut self.settings {
      setting.draft = None;
    }
  }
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
    let previous_server = menu.settings[SERVER_ROW].current.clone();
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
      if setting.draft.as_ref().is_some_and(|draft| *draft == setting.current || !setting.options.iter().any(|(value, _)| value == draft)) {
        setting.draft = None;
      }
    }
    if !previous_server.is_empty() && menu.settings[SERVER_ROW].current != previous_server {
      for (index, setting) in menu.settings.iter_mut().enumerate() {
        if index != SERVER_ROW {
          setting.draft = None;
        }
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
  let Ok(panel) = document.create_element("div") else { return };
  panel.set_id(MENU);
  let _ = layer.append_child(&panel);
  with(|menu| {
    menu.row = 0;
    menu.discard();
  });
  render();
  player::request_state();
  wasm_bindgen_futures::spawn_local(async move {
    while panel.is_connected() {
      sleep(REFRESH_MS).await;
      if panel.is_connected() {
        player::request_state();
      }
    }
  });
}

pub fn close() {
  with(Menu::discard);
  if let Some(menu) = document().and_then(|d| d.get_element_by_id(MENU)) {
    menu.remove();
  }
}

/// Up and down: the row.
pub fn move_row(delta: i32) {
  with(|menu| {
    menu.row = if delta < 0 { menu.row.saturating_sub(1) } else { (menu.row + 1).min(SAVE_ROW) };
  });
  render();
}

/// Left and right stage the previous or next choice without changing playback.
pub fn change(delta: i32) {
  with(|menu| {
    let row = menu.row;
    if !menu.can_edit(row) {
      return;
    }
    let Some(setting) = menu.settings.get_mut(row) else { return };
    let count = setting.options.len();
    if count == 0 {
      return;
    }
    let at = setting.options.iter().position(|(value, _)| value == setting.shown());
    let next = if delta < 0 { at.map_or(count - 1, |at| (at + count - 1) % count) } else { at.map_or(0, |at| (at + 1) % count) };
    if let Some((value, _)) = setting.options.get(next) {
      setting.draft = (value != &setting.current).then(|| value.clone());
    }
  });
  render();
}

/// OK applies edits on the Save row. From a setting, OK moves focus to Save.
pub fn confirm() {
  let changes = with(|menu| {
    if menu.row != SAVE_ROW {
      menu.row = SAVE_ROW;
      return None;
    }
    Some(
      menu
        .settings
        .iter_mut()
        .zip(ROWS)
        .filter_map(|(setting, (_, field, _))| setting.draft.take().map(|value| (field, JsValue::from_str(&value))))
        .collect::<Vec<_>>(),
    )
  })
  .flatten();
  if let Some(changes) = changes {
    if !changes.is_empty() {
      player::set_options(&changes);
    }
    close();
  } else {
    render();
  }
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
          let label = setting.options.iter().find(|(value, _)| value == setting.shown()).map(|(_, label)| label.as_str());
          let shown = label.unwrap_or_else(|| setting.shown());
          escape(if shown == "Off" { "Kapalı" } else { shown })
        };
        let arrows = menu.can_edit(index) && setting.options.iter().any(|(value, _)| value != setting.shown());
        let (left, right) = if arrows { ("\u{25C0}", "\u{25B6}") } else { ("", "") };
        format!(
          "<div class=\"pm-row{}\"><span>{name}</span><b><i>{left}</i> {value} <i>{right}</i></b></div>",
          if index == menu.row { " focus" } else { "" }
        )
      })
      .collect();
    let hint = if !menu.can_edit(0) {
      "Save the server change to load its settings."
    } else if !menu.can_edit(SERVER_ROW) {
      "Save these settings before switching servers."
    } else {
      "▲▼ Move · ◀▶ Change · Back cancels"
    };
    let focus = if menu.row == SAVE_ROW { " focus" } else { "" };
    format!(r#"{rows}<div class="pm-row pm-save{focus}">Kaydet</div><p>{hint}</p>"#)
  });
  if let Some(html) = html {
    menu_element.set_inner_html(&html);
  }
}
