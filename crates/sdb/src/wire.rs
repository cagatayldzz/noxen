//! The sdb message header and its byte layout.

use anyhow::{bail, Result};
use std::io::{Read, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
  Cnxn,
  Auth,
  Open,
  Okay,
  Wrte,
  Clse,
}

impl Command {
  pub fn value(self) -> u32 {
    match self {
      Command::Cnxn => 0x4E58_4E43,
      Command::Auth => 0x4854_5541,
      Command::Open => 0x4E45_504F,
      Command::Okay => 0x5941_4B4F,
      Command::Wrte => 0x4554_5257,
      Command::Clse => 0x4553_4C43,
    }
  }

  fn from_value(value: u32) -> Option<Self> {
    [Command::Cnxn, Command::Auth, Command::Open, Command::Okay, Command::Wrte, Command::Clse].into_iter().find(|c| c.value() == value)
  }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
  pub command: Command,
  pub arg0: u32,
  pub arg1: u32,
  pub data: Vec<u8>,
}

/// The checksum of the payload: the plain sum of its bytes.
fn checksum(data: &[u8]) -> u32 {
  data.iter().fold(0u32, |sum, byte| sum.wrapping_add(*byte as u32))
}

impl Message {
  pub fn new(command: Command, arg0: u32, arg1: u32, data: impl Into<Vec<u8>>) -> Self {
    Self { command, arg0, arg1, data: data.into() }
  }

  /// The header and payload as sent on the wire.
  pub fn encode(&self) -> Vec<u8> {
    let command = self.command.value();
    let mut out = Vec::with_capacity(24 + self.data.len());
    for word in [command, self.arg0, self.arg1, self.data.len() as u32, checksum(&self.data), command ^ 0xFFFF_FFFF] {
      out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&self.data);
    out
  }

  pub fn write_to(&self, stream: &mut impl Write) -> Result<()> {
    stream.write_all(&self.encode())?;
    stream.flush()?;
    Ok(())
  }

  pub fn read_from(stream: &mut impl Read) -> Result<Self> {
    let mut header = [0u8; 24];
    stream.read_exact(&mut header)?;
    let word = |index: usize| u32::from_le_bytes(header[index * 4..index * 4 + 4].try_into().expect("four bytes"));
    let (command, arg0, arg1, length, _checksum, magic) = (word(0), word(1), word(2), word(3), word(4), word(5));
    if magic != command ^ 0xFFFF_FFFF {
      bail!("the device sent something that is not sdb (bad magic)");
    }
    let Some(command) = Command::from_value(command) else { bail!("unknown sdb command {command:#010x}") };
    if length > 1 << 20 {
      bail!("sdb message of {length} bytes is too large");
    }
    let mut data = vec![0u8; length as usize];
    stream.read_exact(&mut data)?;
    Ok(Self { command, arg0, arg1, data })
  }
}
