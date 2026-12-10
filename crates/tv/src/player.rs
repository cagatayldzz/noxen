//! Full-screen player: the vidrift.net embed in an iframe over everything else.

use crate::{
  detail,
  html::{document, escape},
  store,
};
use noxen_tmdb::{episode_player_url, player_url, EpisodeNumber, Kind, Title, PLAYER_ORIGIN};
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

struct Playback {
  kind: Kind,
  id: u64,
  title: String,
  episode: Option<EpisodeNumber>,
}

impl Playback {
  fn key(&self) -> String {
    format!("{}:{}", self.kind.as_str(), self.id)
  }

  fn url(&self) -> String {
    match self.episode {
      Some(episode) => episode_player_url(self.id, &self.title, episode),
      None => player_url(self.kind, self.id, &self.title),
    }
  }
}

thread_local! {
  /// The title being played, for the continue-watching row and automatic movie completion.
  static PLAYING: RefCell<Option<Title>> = const { RefCell::new(None) };
  static PAUSED: Cell<bool> = const { Cell::new(false) };
  static PLAYBACK: RefCell<Option<Playback>> = const { RefCell::new(None) };
  /// True once the subtitle size was sent for this playback.
  static STYLED: Cell<bool> = const { Cell::new(false) };
  /// True once the title was put in the "continue watching" list during this playback.
  static LISTED: Cell<bool> = const { Cell::new(false) };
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
pub fn open(kind: Kind, id: u64, title: &str, snapshot: Option<Title>, selected: Option<EpisodeNumber>) {
  let Some(document) = document() else { return };
  let Some(root) = document.get_element_by_id("app") else { return };
  let Ok(layer) = document.create_element("div") else { return };
  close();
  crate::player_menu::reset();
  let mut playback = Playback { kind, id, title: title.to_owned(), episode: None };
  let saved = store::progress(&playback.key());
  if kind == Kind::Tv {
    playback.episode = selected.or_else(|| saved.and_then(|(episode, _)| episode)).or(Some(EpisodeNumber::FIRST));
  }
  let resume_at = saved.filter(|(episode, seconds)| *episode == playback.episode && *seconds >= MIN_RESUME).map(|(_, seconds)| seconds);
  let url = playback.url();
  PLAYBACK.with(|current| *current.borrow_mut() = Some(playback));
  PLAYING.with(|playing| *playing.borrow_mut() = snapshot);
  STYLED.set(false);
  LISTED.set(false);
  layer.set_id(PLAYER);
  // No `sandbox`: the player does not work inside one. `autoplay` and `fullscreen` are required by its docs.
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
    let Some(window) = frame_window() else { return };
    let source = js_sys::Reflect::get(event.as_ref(), &"source".into()).ok();
    if event.origin() != PLAYER_ORIGIN || source.as_ref() != Some(window.as_ref()) {
      return;
    }
    let kind = js_sys::Reflect::get(&event.data(), &"type".into()).ok().and_then(|value| value.as_string());
    match kind.as_deref() {
      Some("vidrift:episode") => change_episode(&event.data()),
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
        } else if js_sys::Reflect::get(&event.data(), &"field".into()).ok().and_then(|value| value.as_string()).as_deref() == Some("server") {
          crate::toast::show("Could not switch servers");
          request_state();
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
          if finished && save_progress(None) {
            update_continuing(false);
          } else if started && !finished {
            save_progress(Some((time, length)));
            if !LISTED.replace(true) {
              update_continuing(true);
            }
          }
        }
      }
      Some("vidrift:ended") => {
        if save_progress(None) {
          update_continuing(false);
        }
        if let Some(title) = PLAYING.with(|playing| playing.borrow().clone()).filter(|title| title.kind("") == Kind::Movie) {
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

fn save_progress(position: Option<(f64, f64)>) -> bool {
  PLAYBACK.with(|current| current.borrow().as_ref().is_some_and(|playback| store::set_progress(&playback.key(), playback.episode, position)))
}

fn update_continuing(on: bool) {
  if let Some(title) = PLAYING.with(|playing| playing.borrow().clone()) {
    store::set_continuing(title, on);
  }
}

fn change_episode(data: &JsValue) {
  let value = |name: &str| {
    let number = js_sys::Reflect::get(data, &name.into()).ok()?.as_f64()?;
    (number >= 0.0 && number <= f64::from(u32::MAX) && number.fract() == 0.0).then_some(number as u32)
  };
  let (Some(season), Some(episode)) = (value("season"), value("episode")) else { return };
  PLAYBACK.with(|current| {
    let mut current = current.borrow_mut();
    let Some(playback) = current.as_mut().filter(|playback| playback.kind == Kind::Tv) else { return };
    playback.episode = Some(EpisodeNumber { season, episode });
    RESUME.set(store::progress(&playback.key()).filter(|(saved, time)| *saved == playback.episode && *time >= MIN_RESUME).map(|(_, time)| time));
    LAST_TIME.set(0.0);
    WANT_PLAY.set(false);
    LISTED.set(false);
  });
}

fn frame_window() -> Option<web_sys::Window> {
  let frame = document()?.query_selector("#player iframe").ok().flatten()?.dyn_into::<web_sys::HtmlIFrameElement>().ok()?;
  frame.content_window()
}

/// Sends a command to the player (`vidrift:*` message with extra number fields).
fn send(kind: &str, fields: &[(&str, JsValue)]) {
  let Some(window) = frame_window() else { return };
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
    if let Some(url) = PLAYBACK.with(|current| current.borrow().as_ref().map(Playback::url)) {
      let _ = frame.set_attribute("src", &url);
    }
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
