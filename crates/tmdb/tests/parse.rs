use noxen_tmdb::{endpoint_url, image_url, parse_titles};

#[test]
fn parses_movies_and_shows_with_either_title_field() {
  let body = r#"{"results":[
    {"id":1,"title":"A Movie","poster_path":"/a.jpg","backdrop_path":null,"overview":"x","vote_average":7.5,"media_type":"movie"},
    {"id":2,"name":"A Show","poster_path":null,"backdrop_path":"/b.jpg"}
  ]}"#;
  let titles = parse_titles(body).unwrap();
  assert_eq!(titles.len(), 2);
  assert_eq!(titles[0].title, "A Movie");
  assert_eq!(titles[1].title, "A Show");
  assert_eq!(titles[1].overview, "");
}

#[test]
fn rejects_an_error_body() {
  assert!(parse_titles(r#"{"status_code":7}"#).is_err());
}

#[test]
fn builds_urls() {
  assert_eq!(endpoint_url("/movie/popular", "tr-TR"), "https://api.themoviedb.org/3/movie/popular?language=tr-TR");
  assert_eq!(image_url("/a.jpg", "w342"), "https://image.tmdb.org/t/p/w342/a.jpg");
}

#[test]
fn builds_the_meta_line() {
  let body = r#"{"results":[
    {"id":1,"title":"A","release_date":"2024-05-01","vote_average":7.46,"media_type":"movie"},
    {"id":2,"name":"B","first_air_date":"2019-01-01","vote_average":0.0},
    {"id":3,"title":"C","release_date":""}
  ]}"#;
  let titles = parse_titles(body).unwrap();
  assert_eq!(titles[0].meta("/trending/all/week"), "2024 · ★ 7.5 · Film");
  assert_eq!(titles[1].meta("/tv/popular"), "2019 · Dizi");
  assert_eq!(titles[2].meta("/movie/popular"), "Film");
}

#[test]
fn parses_details_with_cast_and_runtime() {
  let body = r#"{"title":"A","tagline":"t","overview":"o","vote_average":8.12,"release_date":"2024-05-01","runtime":135,
    "genres":[{"id":1,"name":"Bilim Kurgu"},{"id":2,"name":"Macera"}],
    "credits":{"cast":[{"name":"X"},{"name":"Y"},{"name":"Z"}]},
    "recommendations":{"results":[{"id":9,"title":"R","poster_path":"/r.jpg"}]}}"#;
  let details = noxen_tmdb::parse_details(body).unwrap();
  assert_eq!(details.meta(), "2024 · ★ 8.1 · 2 sa 15 dk");
  assert_eq!(details.genres(), ["Bilim Kurgu", "Macera"]);
  assert_eq!(details.cast(2), ["X", "Y"]);
  assert_eq!(details.recommendations()[0].id, 9);
}

#[test]
fn parses_show_details_without_credits() {
  let body = r#"{"name":"S","first_air_date":"2019-01-01","number_of_seasons":3,"episode_run_time":[45]}"#;
  let details = noxen_tmdb::parse_details(body).unwrap();
  assert_eq!(details.title, "S");
  assert_eq!(details.meta(), "2019 · 3 sezon · 45 dk");
  assert!(details.cast(5).is_empty());
}

#[test]
fn details_url_asks_for_credits() {
  let url = noxen_tmdb::details_url(noxen_tmdb::Kind::Tv, 7, "tr-TR");
  assert!(url.ends_with("/tv/7?language=tr-TR&append_to_response=credits,recommendations"));
}

#[test]
fn player_urls_follow_the_vidrift_docs() {
  use noxen_tmdb::{player_url, Kind};
  let movie = player_url(Kind::Movie, 438631, "Dune: Bölüm Bir");
  assert!(movie.starts_with("https://embed.vidrift.net/embed/movie/438631?title=Dune%3A%20B%C3%B6l%C3%BCm%20Bir&"));
  assert!(movie.contains("exit=1"));
  assert!(player_url(Kind::Tv, 1399, "GoT").starts_with("https://embed.vidrift.net/embed/tv/1399/1/1?"));
}

#[test]
fn sections_and_search_urls() {
  use noxen_tmdb::{search_url, SECTIONS};
  assert_eq!(SECTIONS.iter().map(|s| s.label).collect::<Vec<_>>(), ["Anasayfa", "Filmler", "Diziler", "Animeler"]);
  assert_eq!(endpoint_url("/discover/tv?with_genres=16", "tr-TR"), "https://api.themoviedb.org/3/discover/tv?with_genres=16&language=tr-TR");
  assert_eq!(search_url("şifre ve", "tr-TR"), "https://api.themoviedb.org/3/search/multi?query=%C5%9Fifre%20ve&language=tr-TR&include_adult=false");
  let titles = parse_titles(r#"{"results":[{"id":1,"name":"P","media_type":"person"},{"id":2,"title":"M","media_type":"movie"}]}"#).unwrap();
  assert_eq!(titles.iter().filter(|t| t.is_playable()).count(), 1);
  assert_eq!(titles[0].kind("/discover/tv?x").as_str(), "tv");
}

#[test]
fn tv_seasons_load_and_play_by_their_tmdb_numbers() {
  use noxen_tmdb::{episode_player_url, parse_details, parse_episodes, season_url, EpisodeNumber};

  let details = parse_details(r#"{"name":"A Show","seasons":[{"season_number":0},{"season_number":3}]}"#).unwrap();
  assert_eq!(details.seasons.iter().map(|season| season.season_number).collect::<Vec<_>>(), [0, 3]);
  assert_eq!(season_url(1399, 3, "tr-TR"), "https://api.themoviedb.org/3/tv/1399/season/3?language=tr-TR");

  let episodes = parse_episodes(r#"{"episodes":[{"episode_number":5,"name":"Midseason","still_path":null,"runtime":null}]}"#).unwrap();
  assert_eq!(episodes[0].name, "Midseason");
  let selected = EpisodeNumber { season: 3, episode: episodes[0].episode_number };
  assert!(episode_player_url(1399, "A Show", selected).starts_with("https://embed.vidrift.net/embed/tv/1399/3/5?title=A%20Show&"));
  assert!(parse_episodes(r#"{"episodes":[]}"#).unwrap().is_empty());
  assert!(parse_episodes(r#"{"status_message":"Not found"}"#).is_err());
}
