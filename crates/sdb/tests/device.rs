//! The client against a small fake `sdbd` that speaks the same wire format.

use noxen_sdb::{install_failed, install_failure_reason, Command, Device, Message};
use std::{
  net::{TcpListener, TcpStream},
  sync::{Arc, Mutex},
  thread,
};

type Pushed = Arc<Mutex<Vec<u8>>>;

/// Serves one connection: CNXN, then answers OPEN for capability, shell and sync.
fn serve(listener: TcpListener, pushed: Pushed) {
  thread::spawn(move || {
    let (mut stream, _) = listener.accept().unwrap();
    let hello = Message::read_from(&mut stream).unwrap();
    assert_eq!(hello.command, Command::Cnxn);
    assert_eq!(hello.data, b"host::sdb-net-client");
    Message::new(Command::Cnxn, 0x0100_0000, 4096, b"device::fake-tv".to_vec()).write_to(&mut stream).unwrap();
    while let Ok(message) = Message::read_from(&mut stream) {
      if message.command != Command::Open {
        continue;
      }
      let local = 77;
      let service = String::from_utf8_lossy(&message.data).trim_end_matches('\0').to_string();
      Message::new(Command::Okay, local, message.arg0, Vec::new()).write_to(&mut stream).unwrap();
      if service == "capability:" {
        reply(&mut stream, local, message.arg0, b"platform_version:8.0\nsdk_toolpath:/opt/usr/apps/tmp\n");
      } else if let Some(command) = service.strip_prefix("shell:") {
        reply(&mut stream, local, message.arg0, format!("ran {command}\r\n").as_bytes());
      } else if service == "sync:" {
        receive_push(&mut stream, local, message.arg0, &pushed);
      }
    }
  });
}

fn reply(stream: &mut TcpStream, local: u32, remote: u32, data: &[u8]) {
  Message::new(Command::Wrte, local, remote, data.to_vec()).write_to(stream).unwrap();
  assert_eq!(Message::read_from(stream).unwrap().command, Command::Okay);
  Message::new(Command::Clse, local, remote, Vec::new()).write_to(stream).unwrap();
  assert_eq!(Message::read_from(stream).unwrap().command, Command::Clse);
}

fn receive_push(stream: &mut TcpStream, local: u32, remote: u32, pushed: &Pushed) {
  let mut buffer = Vec::new();
  loop {
    let message = Message::read_from(stream).unwrap();
    if message.command == Command::Wrte {
      buffer.extend_from_slice(&message.data);
      Message::new(Command::Okay, local, remote, Vec::new()).write_to(stream).unwrap();
      if buffer.ends_with(b"DONE\0\0\0\0") {
        break;
      }
    }
  }
  *pushed.lock().unwrap() = buffer;
  Message::new(Command::Wrte, local, remote, b"OKAY\0\0\0\0".to_vec()).write_to(stream).unwrap();
  assert_eq!(Message::read_from(stream).unwrap().command, Command::Okay);
}

fn start() -> (Device, Pushed) {
  let listener = TcpListener::bind("127.0.0.1:0").unwrap();
  let port = listener.local_addr().unwrap().port();
  let pushed = Pushed::default();
  serve(listener, pushed.clone());
  (Device::connect_to(("127.0.0.1", port)).unwrap(), pushed)
}

#[test]
fn handshake_reads_the_banner() {
  let (device, _) = start();
  assert_eq!(device.banner, "device::fake-tv");
}

#[test]
fn capability_is_parsed() {
  let (mut device, _) = start();
  let capability = device.capability().unwrap();
  assert_eq!(capability.get("platform_version"), Some("8.0"));
  assert_eq!(capability.get("sdk_toolpath"), Some("/opt/usr/apps/tmp"));
}

#[test]
fn shell_returns_output() {
  let (mut device, _) = start();
  assert_eq!(device.shell("0 getduid").unwrap(), "ran 0 getduid\n");
}

#[test]
fn push_sends_the_path_the_data_and_done_in_chunks() {
  let (mut device, pushed) = start();
  let data: Vec<u8> = (0..150_000u32).map(|n| (n % 251) as u8).collect();
  device.push(&data, "/opt/usr/apps/tmp/install-package.wgt").unwrap();
  let stream = pushed.lock().unwrap().clone();
  assert_eq!(&stream[..4], b"SEND");
  let path_length = u32::from_le_bytes(stream[4..8].try_into().unwrap()) as usize;
  assert_eq!(&stream[8..8 + path_length], b"/opt/usr/apps/tmp/install-package.wgt,33188");
  let mut rest = &stream[8 + path_length..];
  let mut received = Vec::new();
  while rest.starts_with(b"DATA") {
    let length = u32::from_le_bytes(rest[4..8].try_into().unwrap()) as usize;
    received.extend_from_slice(&rest[8..8 + length]);
    rest = &rest[8 + length..];
  }
  assert_eq!(received, data);
  assert_eq!(rest, b"DONE\0\0\0\0");
}

#[test]
fn a_device_that_is_not_sdb_is_an_error() {
  let listener = TcpListener::bind("127.0.0.1:0").unwrap();
  let port = listener.local_addr().unwrap().port();
  thread::spawn(move || {
    use std::io::Write;
    let (mut stream, _) = listener.accept().unwrap();
    stream.write_all(&[0u8; 24]).unwrap();
  });
  assert!(Device::connect_to(("127.0.0.1", port)).is_err());
}

#[test]
fn install_output_is_classified() {
  assert!(!install_failed("installing[10]\ninstalling[100]\n"));
  assert!(install_failed("install failed[118, -12], reason: Certificate in signature is expired"));
  assert!(install_failure_reason("install failed[118, -4]").contains("DUID"));
  assert!(install_failure_reason("install failed[118, -12]").contains("certificate"));
}
