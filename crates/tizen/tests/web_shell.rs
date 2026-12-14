//! The TV shell allows only the origins the app needs.

const INDEX: &str = include_str!("../../../web/index.html");
const CONFIG: &str = include_str!("../../../web/config.xml");

fn directive(name: &str) -> Vec<&'static str> {
  let start = INDEX.find("http-equiv=\"Content-Security-Policy\"").expect("no policy");
  let policy = INDEX[start..].split("content=\"").nth(1).unwrap().split('"').next().unwrap();
  let mut parts = policy
    .split(';')
    .map(str::split_whitespace)
    .find_map(|mut words| (words.next() == Some(name)).then_some(words))
    .unwrap_or_else(|| panic!("no {name}"));
  std::iter::from_fn(move || parts.next()).collect()
}

#[test]
fn the_policy_blocks_everything_the_app_does_not_use() {
  assert_eq!(directive("default-src"), ["'none'"]);
  assert_eq!(directive("script-src"), ["'self'", "file:", "'wasm-unsafe-eval'"]);
  assert_eq!(directive("frame-src"), [noxen_tmdb::PLAYER_ORIGIN]);
  assert_eq!(directive("connect-src"), ["'self'", "file:", "https://api.themoviedb.org"]);
  assert_eq!(directive("img-src"), ["'self'", "file:", "https://image.tmdb.org"]);
  // An inline script would be blocked, and the app would never start.
  assert_eq!(INDEX.matches("<script").count(), INDEX.matches("<script type=\"module\" src=").count());
}

#[test]
fn the_widget_reaches_only_its_own_services() {
  let origins: Vec<&str> = CONFIG.split("<access origin=\"").skip(1).filter_map(|rest| rest.split('"').next()).collect();
  assert_eq!(origins, ["https://api.themoviedb.org", "https://image.tmdb.org", "https://vidrift.net"]);
}
