//! Profile tab: the TMDB account (or a prompt to connect one), tabs that filter the account's lists, and the sign-in flow.
//! Signing in: the TV shows a QR code, the user approves on themoviedb.org on their phone, the TV polls until done.

use crate::{
  api, card, focus, home,
  html::{document, escape, sleep},
  library, nav, store, toast,
};
use noxen_tmdb::{
  account_url, approve_url, delete_session_body, delete_session_url, parse_account, parse_request_token, parse_session_id, revocation_settled,
  session_body, session_url, token_url,
};
use qrcode::{render::svg, QrCode};
use wasm_bindgen::JsCast;

const POLL_MS: i32 = 3000;
const POLLS: u32 = 400;

/// The rows of the profile page (label, list); signed-out users only have the local watched list.
pub fn rows() -> Vec<(String, String)> {
  let all = [
    ("İzleme listem", library::WATCHLIST),
    ("Favorilerim", library::FAVORITES),
    ("Puanladıklarım", library::RATED),
    ("İzlediklerim", library::WATCHED),
  ];
  let signed_in = store::session().is_some();
  all.iter().filter(|(_, spec)| signed_in || *spec == library::WATCHED).map(|(label, spec)| (label.to_string(), spec.to_string())).collect()
}

fn button(name: &str, label: &str) -> String {
  format!("<div class=\"poster action\" data-action=\"{name}\">{label}</div>")
}

fn action(name: &str, label: &str) -> String {
  format!("<section class=\"row-block\"><div class=\"row\">{}</div></section>", button(name, label))
}

/// Titles per line in the list below the tabs.
const PER_LINE: usize = 6;

/// The tabs of the lists (with their counts) and the sign-in or sign-out button after them.
fn tabs(last: &str) -> String {
  let chips: String = rows()
    .iter()
    .map(|(label, spec)| {
      format!("<div class=\"poster action chip\" data-action=\"list:{spec}\">{}<b class=\"n\" id=\"stat-{}\"></b></div>", escape(label), &spec[1..])
    })
    .collect();
  format!("<section class=\"row-block\"><div class=\"row p-tabs\">{chips}{last}</div></section>")
}

/// The card at the top of the page, the tabs and the button.
pub fn top_html() -> String {
  match store::session() {
    Some(session) => {
      let avatar = match session.avatar_url() {
        Some(url) => format!("<img class=\"p-avatar\" src=\"{}\" alt=\"\">", escape(&url)),
        None => format!(
          "<div class=\"p-avatar initial\">{}</div>",
          escape(&session.display_name().chars().next().unwrap_or('N').to_uppercase().to_string())
        ),
      };
      format!(
        "<div class=\"p-card\">{avatar}<div class=\"p-who\"><h1>{}</h1><div class=\"p-user\">@{} \u{00B7} TMDB hesabı bağlı</div></div></div>{}",
        escape(session.display_name()),
        escape(&session.username),
        tabs(&button("logout", "Hesaptan çıkış yap"))
      )
    }
    None => format!(
      "<div class=\"p-card\"><div class=\"p-avatar initial\">?</div><div class=\"p-who\"><h1>Giriş yapılmadı</h1>\
       <div class=\"p-user\">TMDB hesabını bağla: favorilerin, izleme listen ve puanların burada ve her filmin sayfasında olsun. \
       İzlendi işaretleri hesap olmadan da bu TV'de saklanır.</div></div></div>{}",
      tabs(&button("login", "TMDB hesabına bağlan"))
    ),
  }
}

/// Fills the counts of the tabs and shows the first list.
pub fn start(generation: u32) {
  wasm_bindgen_futures::spawn_local(async move {
    for (index, (_, spec)) in rows().iter().enumerate() {
      let result = library::load(spec).await;
      if home::generation() != generation {
        return;
      }
      if let Ok((titles, total)) = &result {
        set_stat(spec, *total);
        if index == 0 {
          show_list(spec, titles);
        }
      }
    }
  });
}

/// Shows a list under the tabs, replacing the one shown before.
fn show_list(spec: &str, titles: &[noxen_tmdb::Title]) {
  let Some(document) = document() else { return };
  let Some(area) = document.get_element_by_id("rows") else { return };
  if let Ok(old) = area.query_selector_all("[data-plist]") {
    for index in 0..old.length() {
      if let Some(element) = old.item(index).and_then(|node| node.dyn_into::<web_sys::Element>().ok()) {
        element.remove();
      }
    }
  }
  if let Ok(chips) = document.query_selector_all(".chip") {
    for index in 0..chips.length() {
      if let Some(chip) = chips.item(index).and_then(|node| node.dyn_into::<web_sys::Element>().ok()) {
        let on = chip.get_attribute("data-action").as_deref() == Some(&format!("list:{spec}"));
        let _ = chip.class_list().toggle_with_force("on", on);
      }
    }
  }
  let cards: Vec<String> = titles.iter().filter_map(|title| card::html(title, spec, card::Style::Tile)).collect();
  let html = if cards.is_empty() {
    "<p class=\"hint\" data-plist>Henüz bir şey yok.</p>".to_string()
  } else {
    cards
      .chunks(PER_LINE)
      .map(|line| format!("<section class=\"row-block\" data-plist><div class=\"row\">{}</div></section>", line.concat()))
      .collect()
  };
  let _ = area.insert_adjacent_html("beforeend", &html);
}

/// Shows how many titles a list has, in the counts at the top.
pub fn set_stat(spec: &str, total: u32) {
  if let Some(stat) = document().and_then(|d| d.get_element_by_id(&format!("stat-{}", spec.trim_start_matches('@')))) {
    stat.set_text_content(Some(&total.to_string()));
  }
}

/// Enter on a button of the profile page.
pub fn run_action(name: &str) {
  if let Some(spec) = name.strip_prefix("list:") {
    let spec = spec.to_string();
    wasm_bindgen_futures::spawn_local(async move {
      if let Ok((titles, _)) = library::load(&spec).await {
        show_list(&spec, &titles);
      }
    });
    return;
  }
  match name {
    "login" => {
      let generation = home::generation();
      wasm_bindgen_futures::spawn_local(login(generation));
    }
    "cancel-login" => home::select(nav::PROFILE_TAB),
    "logout" => {
      store::sign_out();
      home::select(nav::PROFILE_TAB);
      focus::ensure();
      toast::show("Hesaptan çıkış yapıldı");
      wasm_bindgen_futures::spawn_local(revoke_pending());
    }
    _ => {}
  }
}

/// Asks TMDB to end signed-out sessions; what fails is tried again at the next start.
pub async fn revoke_pending() {
  for id in store::pending_revocations() {
    let answer = api::delete(&delete_session_url(), Some(&delete_session_body(&id))).await;
    if revocation_settled(&answer) {
      store::revoked(&id);
    } else {
      toast::show("TMDB oturumu henüz kapatılamadı; uygulama açılınca tekrar denenecek");
    }
  }
}

fn set_status(text: &str) {
  if let Some(status) = document().and_then(|d| d.get_element_by_id("login-status")) {
    status.set_text_content(Some(text));
  }
}

async fn login(generation: u32) {
  let token = match api::get(&token_url()).await.and_then(|body| parse_request_token(&body)) {
    Ok(token) => token,
    Err(error) => return toast::show(&format!("Giriş başlatılamadı: {error}")),
  };
  let url = approve_url(&token);
  let qr = QrCode::new(url.as_bytes())
    .map(|code| code.render::<svg::Color>().min_dimensions(320, 320).dark_color(svg::Color("#000000")).light_color(svg::Color("#ffffff")).build())
    .unwrap_or_default();
  let Some(rows) = document().and_then(|d| d.get_element_by_id("rows")) else { return };
  rows.set_inner_html(&format!(
    "<div class=\"login\"><div class=\"qr\">{qr}</div><div class=\"login-info\"><h1>TMDB hesabını bağla</h1>\
     <p><b>1.</b> Telefonunla QR kodu okut ya da bu adresi aç:</p><p class=\"url\">{}</p>\
     <p><b>2.</b> TMDB'de giriş yap ve <b>Onayla</b>'ya bas.</p><p class=\"status\" id=\"login-status\">Onay bekleniyor\u{2026}</p>{}</div></div>",
    escape(&url),
    action("cancel-login", "Vazgeç")
  ));
  focus::ensure();
  for _ in 0..POLLS {
    sleep(POLL_MS).await;
    if home::generation() != generation {
      return;
    }
    // Until the user approves, TMDB answers an error: just ask again.
    let Ok(session_id) = api::post(&session_url(), &session_body(&token)).await.and_then(|body| parse_session_id(&body)) else { continue };
    match api::get(&account_url(&session_id)).await.and_then(|body| parse_account(&body, &session_id)) {
      Ok(session) => {
        store::save_session(&session);
        toast::show(&format!("Hoş geldin, {}", session.display_name()));
        home::select(nav::PROFILE_TAB);
        focus::ensure();
      }
      Err(error) => set_status(&format!("Hesap okunamadı: {error}")),
    }
    return;
  }
  set_status("Süre doldu. Vazgeç'e basıp tekrar dene.");
}
