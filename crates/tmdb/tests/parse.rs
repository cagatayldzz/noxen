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
