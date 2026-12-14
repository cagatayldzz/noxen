use noxen_cert::signin::{parse_callback, wait_for_callback, Auth};
use std::{
  io::{Read, Write},
  net::{SocketAddr, TcpListener, TcpStream},
  thread,
  time::Duration,
};

const CODE: &str = "%7B%22access_token%22%3A%22dummy%22%2C%22userId%22%3A%22uid%22%7D";

fn send(address: SocketAddr, request: &[u8]) -> String {
  let mut stream = TcpStream::connect(address).unwrap();
  let _ = stream.write_all(request);
  let _ = stream.shutdown(std::net::Shutdown::Write);
  let mut answer = String::new();
  let _ = stream.read_to_string(&mut answer);
  answer
}

fn post(path: &str, headers: &str, body: &str) -> Vec<u8> {
  format!("POST {path} HTTP/1.1\r\nHost: localhost\r\n{headers}\r\n{body}").into_bytes()
}

fn listen() -> (SocketAddr, thread::JoinHandle<anyhow::Result<Auth>>) {
  let listener = TcpListener::bind("127.0.0.1:0").unwrap();
  let address = listener.local_addr().unwrap();
  (address, thread::spawn(move || wait_for_callback(&listener, "s1", Duration::from_secs(20))))
}

#[test]
fn bad_requests_are_refused_and_the_listener_still_takes_the_real_one() {
  let (address, waiting) = listen();
  let body = format!("state=s1&code={CODE}");
  let length = format!("Content-Length: {}\r\n", body.len());
  let callback = "/signin/callback";
  let refused: [Vec<u8>; 8] = [
    b"\xff\xfe\r\n\r\n".to_vec(),
    post(callback, "Content-Length: 999999999\r\n", "state=s1"),
    post(callback, "Content-Length: 500\r\n", "cut short"),
    post(callback, &format!("{length}{length}"), &body),
    post(callback, "Transfer-Encoding: chunked\r\n", &body),
    post(callback, &format!("X-Long: {}\r\n", "a".repeat(20_000)), ""),
    post(callback, "Content-Length: 10\r\n", "state=%E2%"),
    post(callback, &length, &body.replace("s1", "s2")),
  ];
  for request in refused {
    let answer = send(address, &request);
    assert!(!answer.contains("200 OK"), "{}", String::from_utf8_lossy(&request));
  }
  assert!(send(address, &post("/signin/callbackx", &length, &body)).contains("404"));
  assert!(send(address, format!("GET {callback} HTTP/1.1\r\n\r\n").as_bytes()).contains("400"));
  assert!(send(address, &post(callback, &length, &body)).contains("200 OK"));
  assert_eq!(waiting.join().unwrap().unwrap().user_id, "uid");
}

#[test]
fn malformed_bodies_are_errors_not_panics() {
  for body in ["", "state=s1", "state=s1&code=%", "state=s1&code=%a€", "state=s1&code=%+1", "state=s1&code=%FF%FE", "state=s1&state=s1&code=x"] {
    assert!(parse_callback(body, "s1").is_err(), "{body}");
  }
  let error = parse_callback("state=s1&code=%7B%22access_token%22%3A123456789%7D", "s1").unwrap_err();
  assert!(!format!("{error:#}").contains("123456789"));
  assert!(parse_callback(&format!("state=s1&code={}", "a".repeat(40_000)), "s1").is_err());
}
