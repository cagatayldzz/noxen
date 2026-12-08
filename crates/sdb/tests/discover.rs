//! Finding TVs: the neighbours of an address and the scan for an open port.

use noxen_sdb::discover::{neighbours, scan};
use std::net::{Ipv4Addr, TcpListener};

#[test]
fn neighbours_are_the_rest_of_the_network() {
  let hosts = neighbours(Ipv4Addr::new(192, 168, 1, 20));
  assert_eq!(hosts.len(), 253);
  assert!(!hosts.contains(&Ipv4Addr::new(192, 168, 1, 20)));
  assert_eq!((hosts[0], hosts[252]), (Ipv4Addr::new(192, 168, 1, 1), Ipv4Addr::new(192, 168, 1, 254)));
}

#[test]
fn scan_finds_the_host_with_the_port_open() {
  let listener = TcpListener::bind("127.0.0.1:0").unwrap();
  let port = listener.local_addr().unwrap().port();
  let found = scan(&[Ipv4Addr::new(127, 0, 0, 1), Ipv4Addr::new(127, 0, 0, 2)], port);
  assert!(found.contains(&Ipv4Addr::new(127, 0, 0, 1)));
  assert!(scan(&[Ipv4Addr::new(127, 0, 0, 1)], 1).is_empty());
}
