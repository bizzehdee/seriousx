//! The address that the client names in its own candidate.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, UdpSocket},
};

/// An address from the range reserved for documentation (RFC 5737). No
/// packet is sent to it: connecting a UDP socket only selects a route.
const ROUTE_PROBE: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 1), 9);

/// The IPv4 address of the interface that carries the default route.
pub(crate) fn default_route_address() -> io::Result<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.connect(ROUTE_PROBE)?;
    Ok(socket.local_addr()?.ip())
}
