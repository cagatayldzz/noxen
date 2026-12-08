//! Profile tab: the TMDB account (or a prompt to connect one), counts, the account's lists, and the sign-in flow.
//! Signing in: the TV shows a QR code, the user approves on themoviedb.org on their phone, the TV polls until done.

use crate::{
  api, focus, home,
  html::{document, escape, sleep},
  library, nav, store, toast,
};
use noxen_tmdb::{
  account_url, approve_url, delete_session_body, delete_session_url, parse_account, parse_request_token, parse_session_id, session_body, session_url,
  token_url,
};
use qrcode::{render::svg, QrCode};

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

fn action(name: &str, label: &str) -> String {
  format!("<section class=\"row-block\"><div class=\"row\"><div class=\"poster action\" data-action=\"{name}\">{label}</div></div></section>")
}

/// The card at the top of the page and its button.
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
      let stats: String = rows()
        .iter()
        .map(|(label, spec)| format!("<div class=\"p-stat\"><b id=\"stat-{}\">\u{2013}</b><span>{}</span></div>", &spec[1..], escape(label)))
        .collect();
      format!(
        "<div class=\"p-card\">{avatar}<div class=\"p-who\"><h1>{}</h1><div class=\"p-user\">@{} \u{00B7} TMDB hesabı bağlı</div><div class=\"p-stats\">{stats}</div></div></div>{}",
        escape(session.display_name()),
        escape(&session.username),
        action("logout", "Çıkış yap")
      )
    }
    None => format!(
      "<div class=\"p-card\"><div class=\"p-avatar initial\">?</div><div class=\"p-who\"><h1>Giriş yapılmadı</h1>\
       <div class=\"p-user\">TMDB hesabını bağla: favorilerin, izleme listen ve puanların burada ve her filmin sayfasında olsun. \
       İzlendi işaretleri hesap olmadan da bu TV'de saklanır.</div></div></div>{}",
      action("login", "TMDB hesabına bağlan")
    ),
  }
}

/// Shows how many titles a list has, in the counts at the top.
pub fn set_stat(spec: &str, total: u32) {
  if let Some(stat) = document().and_then(|d| d.get_element_by_id(&format!("stat-{}", spec.trim_start_matches('@')))) {
    stat.set_text_content(Some(&total.to_string()));
  }
}

/// Enter on a button of the profile page.
pub fn run_action(name: &str) {
  match name {
    "login" => {
      let generation = home::generation();
      wasm_bindgen_futures::spawn_local(login(generation));
    }
    "cancel-login" => home::select(nav::PROFILE_TAB),
    "logout" => wasm_bindgen_futures::spawn_local(logout()),
    _ => {}
  }
}

async fn logout() {
  if let Some(session) = store::session() {
    // Best effort: the session is dropped on this TV either way.
    let _ = api::delete(&delete_session_url(), Some(&delete_session_body(&session.session_id))).await;
  }
  store::clear_session();
  toast::show("Hesaptan çıkıldı");
  home::select(nav::PROFILE_TAB);
  focus::ensure();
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
