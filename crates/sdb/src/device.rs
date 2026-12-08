//! A connected TV: services (shell, capability) and file push over `sync:`.

use crate::wire::{Command, Message};
use anyhow::{bail, Context, Result};
use std::{
  net::{TcpStream, ToSocketAddrs},
  time::Duration,
};

/// The port `sdbd` listens on when Developer Mode is on.
pub const SDB_PORT: u16 = 26101;

const CLIENT_VERSION: u32 = 0x0100_0000;
const FIRST_CHANNEL: u32 = b'a' as u32 + 1;
const SYNC_CHUNK: usize = 64 * 1024;
/// The largest message the TV takes in one write. A QE55S85D (Tizen 9.0) announces 262044 in its handshake but resets the
/// connection on anything above 4096, so that is the cap.
const MAX_WRITE: usize = 4096;
/// Regular file, rw-r--r-- (0o100644).
const FILE_MODE: u32 = 0o100644;
/// Tries at the handshake and the pause between them.
const HANDSHAKE_ATTEMPTS: u32 = 5;
const HANDSHAKE_PAUSE: Duration = Duration::from_secs(3);
const TIMEOUT: Duration = Duration::from_secs(20);

/// The `key:value` lines of the `capability:` service.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capability(pub Vec<(String, String)>);

impl Capability {
  pub fn parse(text: &str) -> Self {
    Self(text.lines().filter_map(|line| line.split_once(':')).map(|(key, value)| (key.trim().to_string(), value.trim().to_string())).collect())
  }

  pub fn get(&self, key: &str) -> Option<&str> {
    self.0.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str())
  }
}

pub struct Device {
  stream: TcpStream,
  max_data: usize,
  pub banner: String,
  next_channel: u32,
}

/// A channel opened with `OPEN`: our id and the TV's id.
struct Channel {
  local: u32,
  remote: u32,
}

impl Device {
  /// Connects to the TV at `host` (an address or name) on the sdb port.
  ///
  /// Right after another sdb session ends, the TV resets new connections for a few seconds; the handshake is tried
  /// again, a few times, before it counts as failed. An unreachable TV fails at once.
  pub fn connect(host: &str) -> Result<Self> {
    let mut attempt = 1;
    loop {
      match Self::connect_to((host, SDB_PORT)) {
        Err(error) if attempt < HANDSHAKE_ATTEMPTS && format!("{error:#}").contains("sdb handshake") => {
          attempt += 1;
          std::thread::sleep(HANDSHAKE_PAUSE);
        }
        result => return result,
      }
    }
  }

  pub fn connect_to(address: impl ToSocketAddrs) -> Result<Self> {
    let target = address.to_socket_addrs()?.next().context("no address to connect to")?;
    let stream = TcpStream::connect_timeout(&target, TIMEOUT)
      .with_context(|| format!("cannot reach {target}: is the TV on, and Developer Mode on with this Mac's IP?"))?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.set_nodelay(true)?;
    let mut device = Self { stream, max_data: 4096, banner: String::new(), next_channel: FIRST_CHANNEL };
    Message::new(Command::Cnxn, CLIENT_VERSION, 4096, b"host::sdb-net-client".to_vec()).write_to(&mut device.stream)?;
    loop {
      let message = Message::read_from(&mut device.stream)
        .context("the TV did not answer the sdb handshake (is Developer Mode on, and does it list this Mac's IP?)")?;
      match message.command {
        Command::Cnxn => {
          device.max_data = (message.arg1 as usize).clamp(256, MAX_WRITE);
          device.banner = String::from_utf8_lossy(&message.data).trim_end_matches('\0').to_string();
          return Ok(device);
        }
        Command::Auth => bail!("the TV asks for sdb authentication, which Noxen does not support yet"),
        _ => {}
      }
    }
  }

  fn open(&mut self, service: &str) -> Result<Channel> {
    let local = self.next_channel;
    self.next_channel += 1;
    Message::new(Command::Open, local, 0, format!("{service}\0").into_bytes()).write_to(&mut self.stream)?;
    loop {
      let message = Message::read_from(&mut self.stream)?;
      match message.command {
        Command::Okay if message.arg1 == local => return Ok(Channel { local, remote: message.arg0 }),
        Command::Clse if message.arg1 == local => bail!("the TV refused the service {service}"),
        _ => {}
      }
    }
  }

  /// Reads everything the service writes until it closes the channel.
  fn read_to_close(&mut self, channel: &Channel) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    loop {
      let message = Message::read_from(&mut self.stream)?;
      match message.command {
        Command::Wrte if message.arg1 == channel.local => {
          output.extend_from_slice(&message.data);
          Message::new(Command::Okay, channel.local, channel.remote, Vec::new()).write_to(&mut self.stream)?;
        }
        Command::Clse if message.arg1 == channel.local => {
          Message::new(Command::Clse, channel.local, channel.remote, Vec::new()).write_to(&mut self.stream)?;
          return Ok(output);
        }
        _ => {}
      }
    }
  }

  /// Writes data to a channel in pieces the TV accepts, waiting for each acknowledgement.
  fn write_all(&mut self, channel: &Channel, data: &[u8], incoming: &mut Vec<u8>) -> Result<()> {
    for piece in data.chunks(self.max_data) {
      Message::new(Command::Wrte, channel.local, channel.remote, piece.to_vec()).write_to(&mut self.stream)?;
      loop {
        let message = Message::read_from(&mut self.stream)?;
        match message.command {
          Command::Okay if message.arg1 == channel.local => break,
          Command::Wrte if message.arg1 == channel.local => {
            incoming.extend_from_slice(&message.data);
            Message::new(Command::Okay, channel.local, channel.remote, Vec::new()).write_to(&mut self.stream)?;
          }
          Command::Clse if message.arg1 == channel.local => bail!("the TV closed the connection while receiving data"),
          _ => {}
        }
      }
    }
    Ok(())
  }

  /// The TV's `capability:` report (platform version, `sdk_toolpath`, ...).
  pub fn capability(&mut self) -> Result<Capability> {
    let channel = self.open("capability:")?;
    let data = self.read_to_close(&channel)?;
    let text = String::from_utf8_lossy(&data).into_owned();
    // The report may start with two bytes that give its length.
    let text = if text.contains(':') && !text.starts_with(|c: char| c.is_ascii_alphabetic()) { text.chars().skip(2).collect() } else { text };
    Ok(Capability::parse(&text))
  }

  /// Runs a shell command and returns its output.
  pub fn shell(&mut self, command: &str) -> Result<String> {
    let channel = self.open(&format!("shell:{command}"))?;
    Ok(String::from_utf8_lossy(&self.read_to_close(&channel)?).replace('\r', ""))
  }

  /// Copies `data` to `remote_path` on the TV with the `sync:` service.
  pub fn push(&mut self, data: &[u8], remote_path: &str) -> Result<()> {
    let channel = self.open("sync:")?;
    let mut stream = Vec::new();
    // As in adb's sync protocol, the SEND request names the path and the file mode: "<path>,<mode>".
    let target = format!("{remote_path},{FILE_MODE}");
    stream.extend_from_slice(b"SEND");
    stream.extend_from_slice(&(target.len() as u32).to_le_bytes());
    stream.extend_from_slice(target.as_bytes());
    for chunk in data.chunks(SYNC_CHUNK) {
      stream.extend_from_slice(b"DATA");
      stream.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
      stream.extend_from_slice(chunk);
    }
    stream.extend_from_slice(b"DONE");
    stream.extend_from_slice(&0u32.to_le_bytes());
    let mut reply = Vec::new();
    self.write_all(&channel, &stream, &mut reply)?;
    while reply.len() < 8 {
      let message = Message::read_from(&mut self.stream)?;
      match message.command {
        Command::Wrte if message.arg1 == channel.local => {
          reply.extend_from_slice(&message.data);
          Message::new(Command::Okay, channel.local, channel.remote, Vec::new()).write_to(&mut self.stream)?;
        }
        Command::Clse if message.arg1 == channel.local => break,
        _ => {}
      }
    }
    Message::new(Command::Clse, channel.local, channel.remote, Vec::new()).write_to(&mut self.stream)?;
    match reply.get(..4) {
      Some(b"OKAY") => Ok(()),
      Some(b"FAIL") => bail!("the TV refused the file: {}", String::from_utf8_lossy(reply.get(8..).unwrap_or_default())),
      _ => bail!("the TV gave no answer to the file transfer"),
    }
  }
}
