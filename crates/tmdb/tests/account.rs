use noxen_tmdb::*;

fn session() -> Session {
  Session { session_id: "s e".into(), account_id: 42, name: String::new(), username: "ada".into(), avatar_path: None }
}

fn title(id: u64, kind: &str) -> Title {
  parse_titles(&format!(r#"{{"results":[{{"id":{id},"title":"T","media_type":"{kind}"}}]}}"#)).unwrap().remove(0)
}

#[test]
fn sign_in_urls_and_answers() {
  assert_eq!(approve_url("abc"), "https://www.themoviedb.org/authenticate/abc");
  assert_eq!(parse_request_token(r#"{"success":true,"request_token":"tok"}"#).unwrap(), "tok");
  assert_eq!(parse_session_id(r#"{"success":true,"session_id":"sid"}"#).unwrap(), "sid");
  assert!(parse_session_id(r#"{"success":false,"status_code":17}"#).is_err());
  assert_eq!(session_body("t"), r#"{"request_token":"t"}"#);
}

#[test]
fn account_is_parsed_with_and_without_avatar() {
  let body = r#"{"id":7,"name":"Ada L","username":"ada","avatar":{"tmdb":{"avatar_path":"/a.jpg"},"gravatar":{"hash":"x"}}}"#;
  let account = parse_account(body, "sid").unwrap();
  assert_eq!((account.account_id, account.display_name()), (7, "Ada L"));
  assert!(account.avatar_url().unwrap().ends_with("/w185/a.jpg"));
  let plain = parse_account(r#"{"id":1,"name":"","username":"bob","avatar":{"tmdb":{"avatar_path":null}}}"#, "s").unwrap();
  assert_eq!((plain.display_name(), plain.avatar_url()), ("bob", None));
}

#[test]
fn library_and_action_urls_carry_the_session() {
  let url = library_url(Library::Watchlist, Kind::Tv, &session(), "tr-TR");
  assert!(url.contains("/account/42/watchlist/tv?session_id=s%20e&language=tr-TR"));
  assert!(library_url(Library::Rated, Kind::Movie, &session(), "tr-TR").contains("/rated/movies?"));
  assert!(mark_url(Library::Favorites, &session()).ends_with("/account/42/favorite?session_id=s%20e"));
  assert!(rating_url(Kind::Movie, 5, &session()).contains("/movie/5/rating?session_id="));
}

#[test]
fn action_bodies() {
  // Compared as JSON values: the order of the keys is not part of the contract.
  let json = |text: String| serde_json::from_str::<serde_json::Value>(&text).unwrap();
  assert_eq!(json(mark_body(Library::Favorites, Kind::Movie, 9, true)), serde_json::json!({"favorite": true, "media_id": 9, "media_type": "movie"}));
  assert_eq!(json(mark_body(Library::Watchlist, Kind::Tv, 9, false)), serde_json::json!({"watchlist": false, "media_id": 9, "media_type": "tv"}));
  assert_eq!(json(rating_body(15)), serde_json::json!({"value": 10}));
  assert_eq!(json(rating_body(0)), serde_json::json!({"value": 1}));
}

#[test]
fn states_handle_rated_false_and_a_value() {
  assert_eq!(
    parse_states(r#"{"favorite":true,"rated":false,"watchlist":false}"#).unwrap(),
    States { favorite: true, watchlist: false, rating: None }
  );
  let rated = parse_states(r#"{"favorite":false,"rated":{"value":7.5},"watchlist":true}"#).unwrap();
  assert_eq!((rated.watchlist, rated.rating), (true, Some(8)));
}

#[test]
fn list_pages_keep_the_total_and_tag_the_kind() {
  let page = parse_list_page(r#"{"results":[{"id":1,"title":"A"},{"id":2,"name":"B","media_type":"movie"}],"total_results":57}"#, Kind::Tv).unwrap();
  assert_eq!(page.total, 57);
  assert_eq!(page.titles[0].kind("").as_str(), "tv");
  assert_eq!(page.titles[1].kind("").as_str(), "movie");
}

#[test]
fn watched_list_adds_newest_first_and_removes() {
  let mut list = Vec::new();
  set_mark(&mut list, title(1, "movie"), true);
  set_mark(&mut list, title(1, "tv"), true);
  set_mark(&mut list, title(1, "movie"), true);
  assert_eq!(list.len(), 2);
  assert_eq!(list[0].kind("").as_str(), "movie");
  assert!(contains_mark(&list, Kind::Tv, 1));
  set_mark(&mut list, title(1, "tv"), false);
  assert!(!contains_mark(&list, Kind::Tv, 1) && contains_mark(&list, Kind::Movie, 1));
  let again = parse_marks(&marks_json(&list));
  assert_eq!(again, list);
  assert!(parse_marks("not json").is_empty());
}
