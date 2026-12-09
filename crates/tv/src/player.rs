//! Full-screen player: the vidrift.net embed in an iframe over everything else.

use crate::{
  detail,
  html::{document, escape},
  store,
};
use noxen_tmdb::{player_url, Kind, Title, PLAYER_ORIGIN};
use std::cell::Cell;
use std::cell::RefCell;
use wasm_bindgen::{prelude::*, JsCast};

const PLAYER: &str = "player";
const SKIP_SECONDS: f64 = 10.0;
/// Subtitle size in percent (the player's default is 100; a TV is read from far away).
const SUBTITLE_SIZE: f64 = 170.0;
/// Below this many seconds a title is simply started again; within `END_MARGIN` of the end it counts as finished.
const MIN_RESUME: f64 = 30.0;
const END_MARGIN: f64 = 90.0;

thread_local! {
  /// The title being played, so it can be marked watched when the player says it ended.
  static PLAYING: RefCell<Option<Title>> = const { RefCell::new(None) };
  static PAUSED: Cell<bool> = const { Cell::new(false) };
  /// Key of the title being played ("movie:603"), under which its position is kept.
  static KEY: RefCell<String> = const { RefCell::new(String::new()) };
  /// True once the subtitle size was sent for this playback.
  static STYLED: Cell<bool> = const { Cell::new(false) };
  /// True once the title was put in the "continue watching" list during this playback.
  static LISTED: Cell<bool> = const { Cell::new(false) };
  /// The address of the embed, to load it again.
  static URL: RefCell<String> = const { RefCell::new(String::new()) };
  /// Where the next load of the frame seeks to.
  static RESUME: Cell<Option<f64>> = const { Cell::new(None) };
  /// The last position the player reported, in seconds.
  static LAST_TIME: Cell<f64> = const { Cell::new(0.0) };
  /// True from a play command until the player says it plays.
  static WANT_PLAY: Cell<bool> = const { Cell::new(false) };
}

pub fn is_open() -> bool {
  document().and_then(|d| d.get_element_by_id(PLAYER)).is_some()
}

pub fn close() {
  if let Some(element) = document().and_then(|d| d.get_element_by_id(PLAYER)) {
    element.remove();
  }
}

/// Plays a title in the full-screen player.
pub fn open(kind: Kind, id: u64, title: &str, snapshot: Option<Title>) {
  PLAYING.with(|playing| *playing.borrow_mut() = snapshot);
  let key = format!("{}:{id}", kind.as_str());
  let resume_at = store::progress(&key).filter(|seconds| *seconds >= MIN_RESUME);
  KEY.with(|current| *current.borrow_mut() = key);
  STYLED.set(false);
  LISTED.set(false);
  let Some(document) = document() else { return };
  let Some(root) = document.get_element_by_id("app") else { return };
  close();
  let Ok(layer) = document.create_element("div") else { return };
  layer.set_id(PLAYER);
  // No `sandbox`: the player does not work inside one. `autoplay` and `fullscreen` are required by its docs.
  let url = player_url(kind, id, title);
  URL.with(|current| *current.borrow_mut() = url.clone());
  RESUME.set(resume_at);
  LAST_TIME.set(0.0);
  WANT_PLAY.set(false);
  layer.set_inner_html(&format!("<iframe src=\"{}\" allow=\"autoplay; fullscreen\" allowfullscreen></iframe>", escape(&url)));
  let _ = root.append_child(&layer);
  // Keyboard focus stays on this page (the iframe is never focused), so the remote's keys reach `keys.rs` and
  // control the player through messages (`player_menu.rs` for quality, audio and subtitles).
  PAUSED.set(false);
  // The player lists its qualities, audios and subtitles once it has loaded.
  if let Some(frame) = document.query_selector("#player iframe").ok().flatten() {
    let _ = frame.set_attribute("tabindex", "-1");
    let ask = Closure::<dyn FnMut()>::new(move || {
      keep_focus();
      request_state();
      if let Some(seconds) = RESUME.take() {
        // Safe before the video is ready: the player applies it once it is.
        send("vidrift:resume", &[("currentTime", seconds.into())]);
        crate::toast::show(&format!("Kaldığın yerden devam: {}", clock(seconds)));
      }
    });
    let _ = frame.add_event_listener_with_callback("load", ask.as_ref().unchecked_ref());
    ask.forget();
  }
}

/// Takes the keyboard back from the player's frame: the remote's keys must reach `keys.rs`, and once the frame has
/// focus they never do (the menu then seems dead).
pub fn keep_focus() {
  if let Some(frame) =
    document().and_then(|d| d.query_selector("#player iframe").ok().flatten()).and_then(|f| f.dyn_into::<web_sys::HtmlElement>().ok())
  {
    let _ = frame.blur();
  }
  if let Some(window) = web_sys::window() {
    let _ = window.focus();
  }
}

/// Asks the player for its state (and to send it again whenever it changes).
pub fn request_state() {
  send("vidrift:get-state", &[]);
}

/// Changes one player setting (`quality`, `audio`, `subtitle`, ...).
pub fn set(field: &str, value: JsValue) {
  send("vidrift:set", &[(field, value)]);
}

/// Listens for messages from the player: its Exit button closes it.
pub fn listen() {
  let handler = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(|event: web_sys::MessageEvent| {
    if event.origin() != PLAYER_ORIGIN {
      return;
    }
    let kind = js_sys::Reflect::get(&event.data(), &"type".into()).ok().and_then(|value| value.as_string());
    match kind.as_deref() {
      Some("vidrift:exit") => close(),
      Some("vidrift:paused") => {
        remember_time(&event.data());
        PAUSED.set(true);
      }
      Some("vidrift:unpaused") => {
        remember_time(&event.data());
        PAUSED.set(false);
        WANT_PLAY.set(false);
      }
      // The player refuses `play` until someone clicked inside it, and a TV remote cannot click: load it again.
      Some("vidrift:command-error") => {
        let command = js_sys::Reflect::get(&event.data(), &"command".into()).ok().and_then(|value| value.as_string()).unwrap_or_default();
        if command.contains("play") && WANT_PLAY.get() {
          reload();
        }
      }
      Some("vidrift:state") => {
        // The player says whether it is paused; the flag follows it instead of guessing from key presses.
        remember_time(&event.data());
        if let Some(paused) = js_sys::Reflect::get(&event.data(), &"paused".into()).ok().and_then(|value| value.as_bool()) {
          PAUSED.set(paused);
          if !paused {
            WANT_PLAY.set(false);
          }
        }
        crate::player_menu::update(&event.data());
        // Big subtitles, once per playback (the player keeps the choice afterwards).
        if !STYLED.replace(true) {
          let style = js_sys::Object::new();
          let _ = js_sys::Reflect::set(&style, &"size".into(), &SUBTITLE_SIZE.into());
          set("subtitleStyle", style.into());
        }
      }
      Some("vidrift:progress") => {
        let number = |name: &str| js_sys::Reflect::get(&event.data(), &name.into()).ok().and_then(|value| value.as_f64());
        if let (Some(time), Some(length)) = (number("currentTime"), number("duration")) {
          let finished = length > 0.0 && time > length - END_MARGIN;
          let started = time >= MIN_RESUME;
          KEY.with(|key| {
            let key = key.borrow();
            store::set_progress(&key, if finished || !started { None } else { Some((time, length)) });
          });
          // The home screen's "İzlemeye Devam Edin" row: the title is listed while it is left in the middle.
          PLAYING.with(|playing| {
            if let Some(title) = playing.borrow().clone() {
              if started && !finished && !LISTED.replace(true) {
                store::set_continuing(title, true);
              } else if finished {
                store::set_continuing(title, false);
              }
            }
          });
        }
      }
      Some("vidrift:ended") => {
        KEY.with(|key| store::set_progress(&key.borrow(), None));
        if let Some(title) = PLAYING.with(|playing| playing.borrow_mut().take()) {
          store::set_continuing(title.clone(), false);
          detail::watched_by_player(title);
        }
      }
      _ => {}
    }
  });
  if let Some(window) = web_sys::window() {
    let _ = window.add_event_listener_with_callback("message", handler.as_ref().unchecked_ref());
    // The window loses focus when a click or the player's own scripts focus the frame: take it back.
    let regain = Closure::<dyn FnMut()>::new(|| {
      if is_open() {
        keep_focus();
      }
    });
    let _ = window.add_event_listener_with_callback("blur", regain.as_ref().unchecked_ref());
    regain.forget();
  }
  handler.forget();
}

/// Sends a command to the player (`vidrift:*` message with extra number fields).
fn send(kind: &str, fields: &[(&str, JsValue)]) {
  let Some(frame) =
    document().and_then(|d| d.query_selector("#player iframe").ok().flatten()).and_then(|f| f.dyn_into::<web_sys::HtmlIFrameElement>().ok())
  else {
    return;
  };
  let Some(window) = frame.content_window() else { return };
  let message = js_sys::Object::new();
  let _ = js_sys::Reflect::set(&message, &"type".into(), &kind.into());
  for (name, value) in fields {
    let _ = js_sys::Reflect::set(&message, &(*name).into(), value);
  }
  let _ = window.post_message(&message, PLAYER_ORIGIN);
}

/// Enter: pause or resume, whichever the player is not doing. The flag is not flipped here: the player reports its
/// real state (`vidrift:paused`, `vidrift:unpaused`), and it is asked again a moment after the command, so a command
/// the player ignored cannot leave the flag wrong and make the next press do the opposite.
pub fn toggle() {
  if PAUSED.get() {
    WANT_PLAY.set(true);
    send("vidrift:play", &[]);
    crate::toast::show("\u{25B6}  Oynatılıyor");
  } else {
    send("vidrift:pause", &[]);
    crate::toast::show("\u{23F8}  Duraklatıldı");
  }
  wasm_bindgen_futures::spawn_local(async {
    crate::html::sleep(300).await;
    request_state();
    // Still paused a moment after `play` (the command was ignored without an error): load it again.
    crate::html::sleep(900).await;
    if is_open() && WANT_PLAY.get() && PAUSED.get() {
      reload();
    }
  });
}

fn remember_time(data: &JsValue) {
  if let Some(time) = js_sys::Reflect::get(data, &"currentTime".into()).ok().and_then(|value| value.as_f64()) {
    LAST_TIME.set(time);
  }
}

/// Loads the embed again and seeks to where it was: a fresh load starts playing by itself.
fn reload() {
  WANT_PLAY.set(false);
  let time = LAST_TIME.get();
  RESUME.set(Some(time).filter(|time| *time > 1.0));
  PAUSED.set(false);
  if let Some(frame) = document().and_then(|d| d.query_selector("#player iframe").ok().flatten()) {
    let _ = frame.set_attribute("src", &URL.with(|url| url.borrow().clone()));
  }
}

/// Left and right: jump back or forward by `direction` times 10 seconds.
pub fn skip(direction: i32) {
  let seconds = SKIP_SECONDS * f64::from(direction);
  send("vidrift:skip", &[("seconds", seconds.into())]);
  crate::toast::show(&if direction > 0 { format!("+{SKIP_SECONDS:.0} sn  \u{23E9}") } else { format!("\u{23EA}  -{SKIP_SECONDS:.0} sn") });
}

/// "1 sa 12 dk" or "12 dk" for a position in seconds.
fn clock(seconds: f64) -> String {
  let minutes = (seconds / 60.0) as u64;
  if minutes >= 60 {
    format!("{} sa {} dk", minutes / 60, minutes % 60)
  } else {
    format!("{minutes} dk")
  }
}
