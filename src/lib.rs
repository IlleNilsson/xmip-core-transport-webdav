#![forbid(unsafe_code)]

//! Streams that arrive as files in a `WebDAV` collection. One file is one
//! Stream, its URL kept beside it.
//!
//! `WebDAV` is the drop box that sits behind a web server: a collection is a
//! directory, a member is a file, and every operation is an HTTP method —
//! PROPFIND lists, GET reads, PUT writes, DELETE removes, MKCOL creates.
//! A Receive Location lists the collection and takes each member — one it
//! refused it leaves there, and does not take again while it is unchanged; a Send
//! Location PUTs each Message as a member of the collection, named as the
//! file family names a file (`transport::file_name`; ADR-0024, amendment
//! 2026-12-02): the name it was received under, else its `name` pattern or
//! the identifier. Either may instead accept clients directly
//! through [`Session`], one client's worth of server over a [`Store`].
//!
//! **LOCK is the native claim**, ADR-0024. A `WebDAV` server grants one
//! exclusive write lock per resource and refuses the second with 423, so a
//! member locked here is claimed at the endpoint for every node at once;
//! [`WebDavTransport`] implements [`ResourceClaim`] with the lock token as
//! the claim token, and its receive locks each member before it takes it,
//! passing over what another node already holds.
//!
//! HTTP/1.1 with Content-Length, the connection kept between methods,
//! written and read by the estate's one HTTP/1.1 codec (`net::http`) —
//! this crate carried its own until 2026-09-24 — the target read by
//! `net::Endpoint`, and guarded where the scheme says so: TLS is
//! `xmip-core-library-tls`'s, per ADR-0033, reached through the http
//! technology's endpoint.
//!
//! A Send Location names the empty target, its collection; a test or a tool
//! names `webdav://host:port/path/name` or `http://…`, or a name alone
//! inside this transport's collection. The origin URI is the member's URL
//! under this crate's scheme: `webdav://host:port/path/name`.
//!
//! **Built with its `declaration` feature alone** the crate is
//! [`declaration`].

#[cfg(feature = "default")]
pub mod client;
#[cfg(feature = "declaration")]
pub mod declaration;
#[cfg(feature = "default")]
mod locked;
#[cfg(feature = "default")]
mod loopback;
#[cfg(feature = "default")]
pub mod session;
#[cfg(feature = "default")]
pub mod xml;

#[cfg(feature = "default")]
use std::{net::TcpListener, time::Duration};

#[cfg(feature = "default")]
pub use client::Client;
#[cfg(feature = "default")]
use declaration::LOCK_TIMEOUT;
#[cfg(feature = "default")]
use http::endpoint::Connections;
#[cfg(feature = "default")]
use net::{Endpoint, Schemes, Target};
#[cfg(feature = "default")]
pub use session::{Event, Session, Store};
#[cfg(feature = "default")]
use transport::error::Result;
#[cfg(feature = "default")]
use transport::{
    Arrived, Artifact, Claimed, Configured, Directions, Refused, ResourceClaim, Transport,
    file_name::Naming,
};
#[cfg(feature = "default")]
use xcore::settings::{Read, Settings};

#[cfg(feature = "default")]
use crate::locked::Locked;
#[cfg(feature = "default")]
pub use xml::Member;

#[cfg(feature = "default")]
#[derive(Clone)]
pub struct WebDavTransport {
    collection: String,
    /// How a send names the member it puts: its Location's `name` pattern.
    naming: Naming,
    timeout: Option<Duration>,
    /// How long a lock — a receive's claim on a member, or a claim's — is
    /// asked to hold.
    lock_timeout: Duration,
    /// The connections every method goes on, a send's and a receive's
    /// alike: opened once per server and kept.
    connections: Connections,
    /// The members refused and left in the collection, by href, each with
    /// its stamp; shared with the acknowledgements a receive handed out.
    /// The node process's: a node started again takes them once more.
    refused: Refused<String, String>,
}

#[cfg(feature = "default")]
impl WebDavTransport {
    /// Speak to the collection at `collection_url` —
    /// `webdav://host:port/orders` or `http://host:port/orders`.
    #[must_use]
    pub fn new(collection_url: impl Into<String>) -> Self {
        Self {
            collection: collection_url.into(),
            naming: Naming::default(),
            timeout: None,
            lock_timeout: LOCK_TIMEOUT,
            connections: Connections::new(),
            refused: Refused::default(),
        }
    }

    /// Ask every lock taken to hold for `held`.
    #[must_use]
    pub const fn locking_for(mut self, held: Duration) -> Self {
        self.lock_timeout = held;
        self
    }

    /// A client of the collection's server, on the connections kept for it.
    ///
    /// # Errors
    /// Where the collection URL cannot be read.
    pub fn connect(&self) -> Result<Client> {
        let endpoint = Endpoint::parse_under(&self.collection, &SCHEMES)?;
        Ok(Client::over(
            &endpoint,
            self.timeout,
            self.connections.clone(),
        ))
    }

    /// Bind as the far end clients connect to, and report the address.
    /// The collection URL's authority is the bind address here, in the
    /// clear: `webdavs://` is refused as asking for TLS
    /// (`http::server::listen`).
    ///
    /// # Errors
    /// Where the address asks for TLS, is taken, malformed, or not
    /// permitted.
    pub fn bind(&self) -> Result<(TcpListener, String)> {
        http::server::listen(&self.collection, &SCHEMES)
    }

    /// Accept one client on an already-bound listener.
    ///
    /// # Errors
    /// Where the connection could not be accepted.
    pub fn accept_one(&self, listener: &TcpListener) -> Result<Session> {
        Session::accept(listener, self.timeout)
    }

    /// `target` as a full URL: as it is when it carries a scheme, else a
    /// name inside this transport's collection; the empty target, a Send
    /// Location's, the collection itself.
    fn resolve(&self, target: &str) -> String {
        if Target::parse(target).is_ok() {
            target.to_string()
        } else {
            format!(
                "{}/{}",
                self.collection.trim_end_matches('/'),
                target.trim_start_matches('/')
            )
        }
    }

    /// A client of wherever `url` points, on the connections kept for it,
    /// and the path there.
    fn open(&self, url: &str) -> Result<(Client, String)> {
        let endpoint = Endpoint::parse_under(url, &SCHEMES)?;
        let client = Client::over(&endpoint, self.timeout, self.connections.clone());
        Ok((client, endpoint.path().to_string()))
    }
}

#[cfg(feature = "default")]
impl Configured for WebDavTransport {
    const SETTINGS: &'static Settings = declaration::SETTINGS;
    const SCHEMES: &'static [&'static str] = declaration::SCHEMES;

    /// The whole address: its scheme says whether TLS guards the collection.
    fn own_terms(address: &str) -> &str {
        address
    }

    /// The empty target: the collection the address names, each Message a
    /// member of it named as it says (ADR-0024, amendment 2026-12-02).
    fn own_target(_address: &str) -> &str {
        transport::destination::OWN
    }

    fn timeout_kept(&mut self) -> Option<&mut dyn transport::configured::TimeoutKept> {
        Some(&mut self.timeout)
    }

    fn configured(address: &str, settings: &Read) -> Result<Self> {
        Ok(Self {
            naming: Naming::read(settings),
            ..Self::new(address).locking_for(settings.duration("lock_timeout"))
        })
    }

    /// The connections its clients share, an HTTP/2 one's frames in a span
    /// counted on `clock`, its node's (ADR-0068, amendment 2026-11-16).
    fn timed_by(mut self, clock: &std::sync::Arc<dyn xcore::Clock>) -> Self {
        self.connections = self.connections.timed_by(clock);
        self
    }
}

/// The schemes a collection is written in: `webdav://` is `http://` on
/// the wire, and `webdavs://` is `https://`.
#[cfg(feature = "default")]
const SCHEMES: Schemes = Schemes {
    plain: &["http", "webdav"],
    secure: &["https", "webdavs"],
};

#[cfg(feature = "default")]
impl Transport for WebDavTransport {
    fn name(&self) -> &'static str {
        "webdav"
    }

    fn directions(&self) -> Directions {
        Directions::BOTH
    }

    fn arrivals(&self) -> transport::Arrivals {
        transport::Arrivals::Ordered("a receive lists and locks again what is not yet told")
    }

    fn waiting(&self) -> transport::Waiting {
        transport::Waiting::Polled("a receive lists the collection and returns")
    }

    /// Every member of the collection that is a file and not held by
    /// somebody else, locked as it is listed — the lock is the claim —
    /// and read by a GET when the runtime pulls its body; the lock is
    /// asked to hold for `lock_timeout`. Nothing is deleted here: on
    /// [`transport::Verdict::Accepted`] the member is deleted with its lock
    /// token; on [`transport::Verdict::Refused`] it is unlocked and left,
    /// and this Location does not take it again while its `getetag` (or
    /// `getlastmodified` and `getcontentlength`) is unchanged; on
    /// [`transport::Verdict::Failed`] it is unlocked and left for the next
    /// receive (`locked`).
    fn receive_up_to(&self, most: usize) -> Result<Vec<Arrived>> {
        let endpoint = Endpoint::parse_under(&self.collection, &SCHEMES)?;
        let path = endpoint.path().to_string();
        let mut client = Client::over(&endpoint, self.timeout, self.connections.clone());
        let files: Vec<Member> = client
            .list(&path)?
            .into_iter()
            .filter(|member| {
                !member.collection
                    && member.href.trim_end_matches('/') != path.trim_end_matches('/')
            })
            .collect();
        let files = self
            .refused
            .sift(files, |member| &member.href, |member| member.stamp.clone());
        let mut arrived: Vec<Arrived> = Vec::new();
        for member in files {
            if arrived.len() >= most {
                break;
            }
            let token = match client.lock(&member.href, self.lock_timeout) {
                Ok(token) => token,
                // Another node holds it.
                Err(error) if error.retryable => continue,
                Err(error) => {
                    // What was locked already is let go, not left locked.
                    for taken in arrived {
                        let _ = taken.failed();
                    }
                    return Err(error);
                }
            };
            let origin = format!("webdav://{}{}", client.authority(), member.href);
            let locked = Locked {
                endpoint: endpoint.clone(),
                timeout: self.timeout,
                connections: self.connections.clone(),
                href: member.href.clone(),
                token,
            };
            let body = locked.body();
            // A member the server reports no stamp for cannot be told
            // unchanged: refused, it is taken again.
            let told = locked.acknowledgement();
            let told = match member.stamp {
                Some(stamp) => self.refused.remembering(member.href, stamp, told),
                None => told,
            };
            arrived.push(Arrived::new(origin, body, told).detected());
        }
        Ok(arrived)
    }

    fn sending(&self) -> transport::Sending {
        transport::Sending::Streamed(
            "the PUT's body is written as it is read, its Content-Length the Message's",
        )
    }

    /// One member, named as the Message says ([`Naming::placed`]) in the
    /// collection, or in the one a target names; the name a test or a tool
    /// gave, where it sent bytes it holds. The path is read decoded and
    /// written percent-encoded, a segment's every byte outside RFC 3986's
    /// unreserved set escaped (`codec::percent`). The member is written as
    /// the Message is read, never gathered.
    fn send_from(&self, target: &str, outgoing: transport::Outgoing<'_>) -> Result<()> {
        let url = self.resolve(target);
        let named = Target::parse(&url)?;
        let path = codec::percent::decode(named.path());
        let member = self.naming.placed(&outgoing, &path, "", &url)?;
        let url = format!("{}/{}", named.root(), codec::percent::encode(&member, true));
        let (mut client, path) = self.open(&url)?;
        client.put(&path, &outgoing)
    }

    fn claims(&self) -> Option<&dyn ResourceClaim> {
        Some(self)
    }
}

#[cfg(feature = "default")]
impl ResourceClaim for WebDavTransport {
    /// Whether the member is there and nobody reports a lock on it.
    fn is_available(&self, artifact: &Artifact) -> Result<bool> {
        let (mut client, path) = self.open(&self.resolve(artifact.address()))?;
        Ok(client
            .find(&path)?
            .is_some_and(|member| !member.locked && !member.collection))
    }

    /// LOCK it; the lock token is the claim token.
    fn claim(&self, artifact: &Artifact) -> Result<Claimed> {
        let (mut client, path) = self.open(&self.resolve(artifact.address()))?;
        let token = client.lock(&path, self.lock_timeout)?;
        Ok(Claimed::new(artifact.clone(), token))
    }

    /// UNLOCK it with the token the claim carried.
    fn release(&self, claimed: Claimed) -> Result<()> {
        let (mut client, path) = self.open(&self.resolve(claimed.artifact.address()))?;
        client.unlock(&path, &claimed.token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use transport::{Loopback, Taken};
    use xcore::settings::{Applies, Given};

    #[test]
    fn webdav_declares_its_settings_and_reads_through_them() {
        assert_eq!(WebDavTransport::SETTINGS.problems(), Vec::<String>::new());
        let given = [("timeout".to_string(), Given::Text("30s".to_string()))];
        let address = "webdav://dav.example:8080/orders";
        let built =
            <WebDavTransport as Configured>::open(address, Applies::Send, &given).expect("built");
        let collection = Endpoint::parse_under(&built.collection, &SCHEMES).expect("read");
        assert_eq!(
            (collection.secure(), collection.address()),
            (false, "dav.example:8080".into())
        );
        assert_eq!(built.timeout, Some(secs(30)));
        assert_eq!(built.lock_timeout, LOCK_TIMEOUT, "the default");
        let given = [("lock_timeout".to_string(), Given::Text("90s".to_string()))];
        let built = <WebDavTransport as Configured>::open(address, Applies::Receive, &given)
            .expect("built");
        assert_eq!(built.lock_timeout, secs(90));
        let unknown = [("depth".to_string(), Given::Integer(1))];
        let Err(refused) =
            <WebDavTransport as Configured>::open(address, Applies::Receive, &unknown)
        else {
            panic!("depth is not a setting");
        };
        assert!(refused.message.contains("depth"), "{}", refused.message);
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn far_end() -> (WebDavTransport, TcpListener, String) {
        let far_end = WebDavTransport::new("webdav://127.0.0.1:0/orders").timing_out_after(secs(2));
        let (listener, address) = far_end.bind().expect("binding");
        (far_end, listener, address)
    }

    #[test]
    fn a_send_puts_into_a_collection_and_a_receive_takes_it_back_out() {
        let (far_end, listener, address) = far_end();
        let sender = std::thread::spawn(move || {
            let near = WebDavTransport::new(format!("webdav://{address}/orders"))
                .timing_out_after(secs(2));
            near.send("1.edi", b"UNA:+.? '")?;
            near.send(&format!("http://{address}/orders/2.edi"), b"")?;
            assert!(near.send("orders/", b"x").is_err(), "a collection");
            let mut arrived = near.receive()?;
            arrived.sort_by(|a, b| a.origin_uri.cmp(&b.origin_uri));
            let taken = arrived
                .into_iter()
                .map(Arrived::taken)
                .collect::<Result<Vec<_>>>()?;
            Ok::<_, transport::TransportError>((taken, near.connections.opened()))
        });
        // One server, so one connection for both puts and the receive.
        let mut session = far_end.accept_one(&listener).expect("accepting");
        let mut store = Store::default();
        store.files.insert("/orders".to_string(), BTreeMap::new());
        session = session.with_store(store);
        let first = session.next_put().expect("first").expect("one");
        assert_eq!(first.bytes, b"UNA:+.? '");
        assert!(first.origin_uri.ends_with("/orders/1.edi"));
        let second = session.next_put().expect("second").expect("one");
        assert_eq!(second.bytes, [] as [u8; 0]);
        assert_eq!(session.store().files_in("/orders").expect("c").len(), 2);
        let events = session.serve().expect("serving");
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::Locked(..)))
                .count(),
            2
        );
        assert!(
            events
                .iter()
                .any(|e| *e == Event::Deleted("/orders/2.edi".to_string()))
        );
        assert!(
            !events.iter().any(|e| matches!(e, Event::Unlocked(_))),
            "the delete took each lock with it, RFC 4918: {events:?}"
        );
        let (arrived, opened) = sender.join().expect("thread").expect("round trip");
        assert_eq!(opened, 1);
        assert_eq!(arrived.len(), 2);
        assert_eq!(arrived[0].bytes, b"UNA:+.? '");
        assert!(arrived[0].origin_uri.starts_with("webdav://127.0.0.1:"));
        assert!(arrived[0].origin_uri.ends_with("/orders/1.edi"));
        assert!(arrived[1].origin_uri.ends_with("/orders/2.edi"));
        assert!(session.store().files_in("/orders").expect("c").is_empty());
        assert!(session.store().locks.is_empty(), "every lock given back");
    }

    /// Two Messages sent to one Location land as two members of its
    /// collection, each under the name it was received under, percent-encoded
    /// as a URL's segment, and one carrying none under the Location's
    /// pattern, as the file family names a file; held bytes sent to the
    /// Location's own target name nothing, and are refused before a request
    /// is made.
    #[test]
    fn each_message_is_put_under_its_own_name_in_the_collection() {
        use transport::file_name::received_as;
        let (far_end, listener, address) = far_end();
        let given = [(
            "name".to_string(),
            Given::Text("order-{message}.edi".to_string()),
        )];
        let location = format!("webdav://{address}/orders");
        let near = <WebDavTransport as Configured>::open(&location, Applies::Send, &given)
            .expect("built")
            .timing_out_after(secs(2));
        let refused = near
            .send(WebDavTransport::own_target(&location), b"held")
            .expect_err("names nothing");
        assert!(refused.message.contains("names no file"), "{refused}");
        let message = "0199f0a1-7c2e";
        let sender = std::thread::spawn(move || {
            for name in [Some("1.edi"), Some("order 2.edi"), None] {
                let context = received_as(name);
                let body = name.unwrap_or("patterned").as_bytes();
                let outgoing = transport::Outgoing::held(body).carrying(&context);
                let own = WebDavTransport::own_target(&location);
                near.send_from(own, outgoing.of_message(message))?;
            }
            Ok::<_, transport::TransportError>(())
        });
        let mut store = Store::default();
        store.files.insert("/orders".to_string(), BTreeMap::new());
        let mut session = far_end
            .accept_one(&listener)
            .expect("accepting")
            .with_store(store);
        let put: Vec<Taken> = (0..3)
            .map(|_| session.next_put().expect("put").expect("one"))
            .collect();
        sender.join().expect("thread").expect("sent");
        let patterned = format!("order-{message}.edi");
        let expected = [
            ("1.edi", "1.edi"),
            ("order%202.edi", "order 2.edi"),
            (patterned.as_str(), "patterned"),
        ];
        for (taken, (member, bytes)) in put.iter().zip(expected) {
            let written = format!("/orders/{member}");
            assert!(taken.origin_uri.ends_with(&written), "{}", taken.origin_uri);
            assert_eq!(taken.bytes, bytes.as_bytes());
        }
        let members = session.store().files_in("/orders").expect("the collection");
        assert_eq!(members.len(), 3, "none written over another");
    }

    #[test]
    fn a_failed_member_is_unlocked_and_left_and_an_accepted_one_deleted() {
        let (far_end, listener, address) = far_end();
        let receiver = std::thread::spawn(move || {
            let near = WebDavTransport::new(format!("webdav://{address}/orders"))
                .timing_out_after(secs(2));
            let mut arrived = near.receive()?;
            assert_eq!(arrived.len(), 1);
            let first = arrived.remove(0);
            assert!(first.defers());
            first.failed()?;
            let mut again = near.receive()?;
            assert_eq!(again.len(), 1, "left for the next receive");
            let taken = again.remove(0).taken()?;
            assert!(near.receive()?.is_empty(), "deleted");
            Ok::<_, transport::TransportError>(taken)
        });
        let mut store = Store::default();
        store.insert("/orders", "1.edi", b"once");
        let mut session = far_end
            .accept_one(&listener)
            .expect("accepting")
            .with_store(store);
        let events = session.serve().expect("serving");
        let taken = receiver.join().expect("thread").expect("received");
        assert_eq!(taken.bytes, b"once");
        assert!(taken.origin_uri.ends_with("/orders/1.edi"));
        let unlocked = events
            .iter()
            .position(|e| matches!(e, Event::Unlocked(_)))
            .expect("the failure unlocked it");
        let deleted = events
            .iter()
            .position(|e| *e == Event::Deleted("/orders/1.edi".to_string()))
            .expect("the acceptance deleted it");
        assert!(unlocked < deleted, "{events:?}");
        assert!(session.store().files_in("/orders").expect("c").is_empty());
        assert!(session.store().locks.is_empty());
    }

    #[test]
    fn a_refused_member_is_unlocked_and_left_and_not_taken_again_until_written_again() {
        let (far_end, listener, address) = far_end();
        let receiver = std::thread::spawn(move || {
            let near = WebDavTransport::new(format!("webdav://{address}/orders"))
                .timing_out_after(secs(2))
                .locking_for(secs(30));
            let first = near.receive()?.remove(0);
            first.refused(transport::Refusal::Unacceptable)?;
            let unchanged = near.receive()?.len();
            // A node started again remembers nothing: taken once more.
            let restarted = WebDavTransport {
                refused: Refused::default(),
                ..near.clone()
            };
            let mut again = restarted.receive()?;
            assert_eq!(again.len(), 1, "a restarted node takes it once more");
            again.remove(0).refused(transport::Refusal::Unacceptable)?;
            near.send("1.edi", b"written again")?;
            let written = transport::arrived::one_arrival(near.receive()?, "written again")?;
            let written = written.taken()?;
            Ok::<_, transport::TransportError>((unchanged, written))
        });
        let mut store = Store::default();
        store.insert("/orders", "1.edi", b"refused");
        let mut session = far_end
            .accept_one(&listener)
            .expect("accepting")
            .with_store(store);
        let events = session.serve().expect("serving");
        let (unchanged, written) = receiver.join().expect("thread").expect("received");
        assert_eq!(
            unchanged, 0,
            "the refused member is not taken again while unchanged"
        );
        assert_eq!(
            written.bytes, b"written again",
            "another ETag: a new arrival"
        );
        let count = |wanted: fn(&Event) -> bool| events.iter().filter(|e| wanted(e)).count();
        assert_eq!(
            count(|e| matches!(e, Event::Unlocked(_))),
            2,
            "each refusal unlocked it and left it: {events:?}"
        );
        assert_eq!(
            count(|e| matches!(e, Event::Deleted(_))),
            1,
            "only the acceptance deleted it: {events:?}"
        );
        assert!(session.store().files_in("/orders").expect("c").is_empty());
        assert!(session.store().locks.is_empty());
    }

    #[test]
    fn the_lock_is_the_claim_and_a_second_claim_is_refused() {
        let (far_end, listener, address) = far_end();
        let claimant = std::thread::spawn(move || {
            let near = WebDavTransport::new(format!("webdav://{address}/orders"))
                .timing_out_after(secs(2));
            let artifact = Artifact::new(format!("webdav://{address}/orders/1.edi"));
            assert!(near.is_available(&artifact)?);
            let claimed = near.claim(&artifact)?;
            assert!(claimed.token.starts_with("opaquelocktoken:"));
            let second = near.claim(&artifact).expect_err("held");
            assert!(second.retryable, "somebody holds it now and will let go");
            assert!(!near.is_available(&artifact)?);
            let mut client = near.connect()?;
            assert!(client.delete("/orders/1.edi").is_err(), "locked");
            assert!(client.unlock("/orders/1.edi", "wrong").is_err());
            drop(client);
            near.release(claimed)?;
            assert!(near.is_available(&artifact)?);
            assert!(!near.is_available(&Artifact::new("missing.edi"))?);
            // Every method on one connection.
            assert_eq!(near.connections.opened(), 1);
            Ok::<_, transport::TransportError>(())
        });
        let mut store = Store::default();
        store.insert("/orders", "1.edi", b"held");
        let mut session = far_end
            .accept_one(&listener)
            .expect("accepting")
            .with_store(store);
        session.serve().expect("serving");
        let store = session.into_store();
        claimant.join().expect("thread").expect("claiming");
        assert!(store.locks.is_empty());
        assert!(far_end.claims().is_some());
        assert_eq!(far_end.name(), "webdav");
    }

    #[test]
    fn a_thousand_receives_open_one_connection() {
        const RECEIVES: usize = 1000;
        let (far_end, listener, address) = far_end();
        let receiver = std::thread::spawn(move || {
            let near = WebDavTransport::new(format!("webdav://{address}/orders"))
                .timing_out_after(secs(5));
            for _ in 0..RECEIVES {
                assert!(near.receive()?.is_empty());
            }
            Ok::<_, transport::TransportError>(near.connections.opened())
        });
        let mut store = Store::default();
        store.files.insert("/orders".to_string(), BTreeMap::new());
        // One accept serves every listing.
        let mut session = far_end
            .accept_one(&listener)
            .expect("accepting")
            .with_store(store);
        session.serve().expect("serving");
        assert_eq!(receiver.join().expect("thread").expect("listed"), 1);
    }

    #[test]
    fn a_server_that_does_not_speak_http_is_a_permanent_error() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = listener.local_addr().expect("address").to_string();
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().expect("accept");
            let mut reader = std::io::BufReader::new(stream.try_clone().expect("clone"));
            let mut writer = stream;
            net::head::read_head(&mut reader).expect("the request head");
            std::io::Write::write_all(&mut writer, b"220 mail.example ESMTP\r\n\r\n")
                .expect("write");
            // Read to the end rather than closing: a reset can discard bytes
            // the peer has not read yet, and then the failure under test is a
            // dropped connection rather than the answer that is not HTTP.
            let _ = std::io::Read::read_to_end(&mut reader, &mut Vec::new());
        });
        let error = WebDavTransport::new(format!("http://{address}/orders"))
            .timing_out_after(secs(2))
            .receive()
            .expect_err("refused");
        assert!(!error.retryable, "{error}");
        let (far_end, listener, address) = far_end();
        std::thread::spawn(move || {
            let mut session = far_end.accept_one(&listener).expect("accepting");
            let _ = session.serve();
        });
        let near = WebDavTransport::new(format!("webdav://{address}")).timing_out_after(secs(2));
        let mut client = near.connect().expect("connecting");
        client.mkcol("/new").expect("created");
        assert!(client.mkcol("/new").is_err(), "twice");
        assert!(client.get("/new/none").is_err(), "not there");
        assert!(
            client.lock("/new/none", LOCK_TIMEOUT).is_err(),
            "nothing to lock"
        );
        client
            .put("/new/a.txt", &transport::Outgoing::held(b"a"))
            .expect("stored");
        let members = client.list("/new").expect("listed");
        assert_eq!(members.len(), 2);
        assert!(members[0].collection);
        assert_eq!(members[1].href, "/new/a.txt");
    }

    #[test]
    fn the_loopback_puts_one_member_through_its_own_session() {
        let pair = WebDavTransport::loopback();
        let arrived = pair.round(b"a member").expect("round");
        assert_eq!(arrived.bytes, b"a member");
        assert!(arrived.origin_uri.starts_with("webdav://127.0.0.1:"));
        assert!(arrived.origin_uri.ends_with("/probe.bin"));
        assert_eq!(pair.name(), "webdav");
        assert_eq!(pair.ceiling(), None);
    }

    /// The System Tests' edge payloads, written here so the crate does not
    /// depend on them.
    fn edge_payloads() -> Vec<(&'static str, Vec<u8>)> {
        vec![
            ("empty", Vec::new()),
            ("one byte", vec![0x2a]),
            ("every byte", (0..=255).collect()),
            ("nul run", vec![0; 512]),
            ("high bytes", vec![0xff; 512]),
            ("crlf storm", b"\r\n".repeat(400)),
        ]
    }

    #[test]
    fn the_loopback_returns_the_edge_payloads_whole() {
        let pair = WebDavTransport::loopback();
        for (name, payload) in edge_payloads() {
            assert!(pair.refuses(&payload).is_none(), "{name}");
            let arrived = pair.round(&payload).expect(name);
            assert_eq!(arrived.bytes, payload, "{name}");
        }
    }
}
