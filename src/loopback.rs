//! `WebDAV` at both ends on this machine (ADR-0051): a client putting one
//! member into a session's root collection, and the session handing the
//! put up whole.

use std::net::TcpListener;

use transport::error::{Result, protocol_error};
use transport::loopback::{FarEnd, LOOPBACK_TIMEOUT, Loopback};
use transport::{ArrivalIdentity, Configured, Transport, listening::Listening};

use crate::WebDavTransport;

/// The one member the loopback pair puts into the root collection.
const LOOPBACK_MEMBER: &str = "probe.bin";

impl WebDavTransport {
    /// Both ends on this machine: an ephemeral local port serving the root
    /// collection, the loopback timeout.
    #[must_use]
    pub fn loopback() -> Self {
        Self::new("webdav://127.0.0.1:0").timing_out_after(LOOPBACK_TIMEOUT)
    }
}

impl Loopback for WebDavTransport {
    fn arrival_identity(&self) -> ArrivalIdentity {
        ArrivalIdentity::Unnamed(
            "a file names no sender: the share it was taken from is in its origin",
        )
    }

    /// A bound listener waiting for its one client. `WebDAV` keeps its
    /// connection, so the session reads it until the PUT.
    fn far_end(&self) -> Result<Box<dyn FarEnd>> {
        let transport = self.clone();
        Ok(Box::new(Listening::new(
            move |listener: &TcpListener| {
                transport
                    .accept_one(listener)?
                    .next_put()?
                    .ok_or_else(|| protocol_error("the client closed without storing"))
            },
            self.bind()?,
        )))
    }

    /// PUT the payload as one member of the root collection, from a fresh
    /// near end on one connection to `address`.
    fn send_to(&self, address: &str, payload: &[u8]) -> Result<()> {
        let near = Self {
            collection: format!("http://{address}"),
            ..self.clone()
        };
        near.send(LOOPBACK_MEMBER, payload)
    }
}
