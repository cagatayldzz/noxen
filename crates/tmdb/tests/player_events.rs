use noxen_tmdb::{parse_player_event, revocation_settled, EpisodeNumber, PlayerEvent};

#[test]
fn valid_messages_are_typed() {
  assert_eq!(parse_player_event(r#"{"type":"vidrift:exit"}"#), Some(PlayerEvent::Exit));
  assert_eq!(
    parse_player_event(r#"{"type":"vidrift:progress","currentTime":12.5,"duration":100}"#),
    Some(PlayerEvent::Progress { time: 12.5, duration: 100.0 })
  );
  assert_eq!(
    parse_player_event(r#"{"type":"vidrift:episode","season":2,"episode":3}"#),
    Some(PlayerEvent::Episode(EpisodeNumber { season: 2, episode: 3 }))
  );
  let state = r#"{"type":"vidrift:state","paused":true,"server":"a","servers":[{"value":"a","label":"A"},{"value":2,"state":"failed"}]}"#;
  let Some(PlayerEvent::State(state)) = parse_player_event(state) else { panic!("not a state") };
  let choices = state.server.choices.unwrap();
  assert_eq!((state.paused, state.server.current.as_deref(), choices.len()), (Some(true), Some("a"), 2));
  assert_eq!((choices[1].value.as_str(), choices[1].label.as_str(), choices[1].failed), ("2", "2", true));
  assert_eq!(state.audio.choices, None);
}

#[test]
fn unknown_types_and_bad_numbers_give_nothing() {
  // `JSON.stringify` writes NaN and Infinity as null.
  for message in [
    r#"{"type":"vidrift:unknown"}"#,
    r#"{"type":1}"#,
    r#""vidrift:exit""#,
    "not json",
    r#"{"type":"vidrift:progress","currentTime":null,"duration":100}"#,
    r#"{"type":"vidrift:progress","currentTime":1,"duration":0}"#,
    r#"{"type":"vidrift:progress","currentTime":-1,"duration":100}"#,
    r#"{"type":"vidrift:progress","currentTime":200,"duration":100}"#,
    r#"{"type":"vidrift:progress","currentTime":1,"duration":1e9}"#,
    r#"{"type":"vidrift:progress","currentTime":"1","duration":100}"#,
    r#"{"type":"vidrift:episode","season":1.5,"episode":1}"#,
    r#"{"type":"vidrift:episode","season":1,"episode":-1}"#,
    r#"{"type":"vidrift:episode","season":1,"episode":1000000}"#,
  ] {
    assert_eq!(parse_player_event(message), None, "{message}");
  }
  assert_eq!(parse_player_event(r#"{"type":"vidrift:paused","currentTime":-5}"#), Some(PlayerEvent::Paused { time: None }));
  let long = format!(r#"{{"type":"vidrift:exit","pad":"{}"}}"#, "x".repeat(300_000));
  assert_eq!(parse_player_event(&long), None);
}

#[test]
fn a_revocation_is_settled_when_tmdb_no_longer_has_the_session() {
  assert!(revocation_settled(&Ok("{}".into())));
  assert!(revocation_settled(&Err("TMDB answered 404".into())));
  assert!(!revocation_settled(&Err("TMDB answered 500".into())));
  assert!(!revocation_settled(&Err("request failed".into())));
}
