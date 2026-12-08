//! Finding the TV on the network: this Mac's address, and which neighbours listen on the sdb port
//! (a TV with Developer Mode on does).

use std::net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::time::Duration;

const PROBE_TIMEOUT: Duration = Duration::from_millis(600);

/// This Mac's address on the local network (the one a TV can reach), if it is online.
/// Nothing is sent: connecting a UDP socket only makes the system choose the route.
pub fn local_ip() -> Option<Ipv4Addr> {
  let socket = UdpSocket::bind(("0.0.0.0", 0)).ok()?;
  socket.connect(("10.255.255.255", 9)).ok()?;
  match socket.local_addr().ok()? {
    SocketAddr::V4(address) if !address.ip().is_loopback() && !address.ip().is_unspecified() => Some(*address.ip()),
    _ => None,
  }
}

/// The other addresses of `local`'s /24 network (x.y.z.1 to x.y.z.254).
pub fn neighbours(local: Ipv4Addr) -> Vec<Ipv4Addr> {
  let [a, b, c, own] = local.octets();
  (1..=254).filter(|host| *host != own).map(|host| Ipv4Addr::new(a, b, c, host)).collect()
}

/// The hosts that accept a connection on `port`, in address order. All are tried at the same time.
pub fn scan(hosts: &[Ipv4Addr], port: u16) -> Vec<Ipv4Addr> {
  let mut open: Vec<Ipv4Addr> = std::thread::scope(|scope| {
    let probes: Vec<_> = hosts
      .iter()
      .map(|host| scope.spawn(move || TcpStream::connect_timeout(&SocketAddr::from((*host, port)), PROBE_TIMEOUT).is_ok().then_some(*host)))
      .collect();
    probes.into_iter().filter_map(|probe| probe.join().ok().flatten()).collect()
  });
  open.sort();
  open
}

/// The TVs with Developer Mode on in this Mac's network (sdb port 26101 open).
pub fn find_tvs() -> Vec<Ipv4Addr> {
  local_ip().map(|local| scan(&neighbours(local), crate::SDB_PORT)).unwrap_or_default()
}
