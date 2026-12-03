# xmip-core-transport-webdav

WebDAV transport: a collection over HTTP — PROPFIND lists, GET and DELETE take, PUT delivers, and LOCK is the native claim, so two nodes never take one file twice. A technology of [xmip-core-transport](https://github.com/IlleNilsson/xmip-core-transport).

Every method — a send's PUT, a receive's PROPFIND, LOCK, GET and DELETE, a claim's LOCK and UNLOCK — goes on the http technology's kept connections (`endpoint::Connections`): opened once per server and reused by every method after, replaced where the server closed one. Until 2026-09-28 every send, receive and claim connected anew.

The collection is kept as written and read by `net::Endpoint` in [xmip-core-library-net](https://github.com/IlleNilsson/xmip-core-library-net) under the schemes this technology declares — `webdav://` is `http://`, `webdavs://` is `https://`. Until 2026-09-28 an `as_http` function rewrote the URL before it was read.

## Acknowledged after the receive cycle

A receive lists the collection and LOCKs each member it hands up — the lock is the claim, so no other node takes it while its cycle runs — and deletes nothing. The member is read by a GET when the runtime first pulls its body, one member at a time. On `Accepted` it is deleted with its lock token, which takes the lock with it (RFC 4918 section 9.6). On `Refused` it is unlocked and left in the collection: a refusal is not a consumption, and a Stream refused at a transport gate was never written to the Ledger, so the member is the only copy. The Location remembers it by its href with its stamp — the `getetag` PROPFIND reports, or else its `getlastmodified` with its `getcontentlength` (`transport::Refused`) — and does not lock or take it again while it lies there unchanged; written again, it is a new arrival. A server that reports none of the three gives no stamp, and there a refused member is taken, and refused, again on every receive — never lost. The memory is the node process's, so a node started again takes it once more. On `Failed` it is unlocked and left in the collection for the next receive. A member whose verdict never comes stays locked until the lock lapses and is then taken again.

The lock — a receive's, and a claim's — is asked to hold for `lock_timeout` (a duration, 600 seconds when left out), written as the LOCK's `Timeout: Second-<n>` header (RFC 4918 section 10.7; the server may grant less). It must outlast the longest receive cycle: a lock that lapses mid-cycle lets another node take the member too. The requests are the ones a receive always made — LOCK, GET, DELETE — only later; a failure or a refusal adds one UNLOCK.

## What a send writes

A Send Location's address is its collection, and every send names the empty target (`Configured::own_target`, `transport::destination::OWN`), the collection itself. Each Message is PUT there as one member, named as the file family names a file, written once in the transport capability (`transport::file_name::Naming::placed`; ADR-0024, amendment 2026-12-02): the name the Message was received under, `file.name` in its context; where it carries none, the Send Location's `name` pattern, `{message}` in it the Message's identifier; or the identifier alone. A name naming a path rather than a member (`..`, `sub/order.edi`) is refused in words, permanently, and nothing is put. The member's path is written percent-encoded, every byte outside RFC 3986's unreserved set of a segment escaped (`codec::percent`), so `order 7.edi` is the member `order%207.edi`. A member already of the name is written over: two Messages received under one name leave the last one's member. A test or a tool that sends bytes it holds names the member itself, a name inside the collection or `webdav://host:port/path/name`. Until 2026-12-02 a Send Location's address named one member, and every Message was PUT over the one before (open problem 172).

The `PUT` writes the Message as it is read from Xmip Storage (`Transport::sending` says `Streamed`): its head framed by the Message's length, known before its first byte, its body written a piece at a time on the http technology's kept connection (`endpoint::Connections::exchange_from`, `Client::put`), never gathered, so the runtime's byte budget for sends charges it six chunks, not the Message (open problem 38; ADR-0018, amendment 2026-12-02). `tests/bounded.rs` puts 16 MiB to a far end that digests it as it comes, the process holding under a mebibyte meanwhile. Until 2026-12-02 the HTTP client wrote a request whole, and a send gathered its Message.

```toml
[[applications.send_ports]]
name = "Billing"
address = "webdav://files.example:8080/billing"   # /billing/order-1001.edi, for order-1001.edi dropped in
[applications.send_ports.settings]
name = "order-{message}.edi"     # /billing/order-<identifier>.edi, for one received otherwise
```

## The declaration

What a Location of this technology is configured with is two `const`s in its `declaration` module, `src/declaration.rs`, beside the code, which `Configured` reads (ADR-0064, amendment 2026-11-26): `declaration::SETTINGS`, `timeout`, `lock_timeout` and the capability's `name` (`transport::file_name::PATTERN`), and `SCHEMES`, `webdav` and `webdavs`; `lock_timeout`'s default, `declaration::LOCK_TIMEOUT`, is declared there too, and a transport locks for it from there. Built with its `declaration` feature alone (`--no-default-features --features declaration`), the crate is those and nothing more: its code and every crate the code is built on — the http technology, and with it TLS — are behind the default feature, and `tls`, which is code, turns the default on with it. So the library the surfaces load carries it without the code, through the gathering crate xmip-core-declaration (open problem 48), and the language server and the desktop suggest and check a WebDAV Location's settings though no node in their process loaded the technology. `test/Declaration.Test.ps1` in the estate holds that the declaration builds nothing the transport capability does not.

## Verification

The included workflow is manual-only and calls the versioned shared workflow at
`IlleNilsson/.github@v1`.
