# AureaOS Clipboard IPC protocol

## Purpose

This document records the first version of the local application transport
contract. The existing `ApplicationClipboard` facade remains the only
application-facing authorization boundary; the in-process `ClipboardService`
continues to own offers, streams, cancellation and history.

The wire protocol does not authenticate callers. A trusted server must obtain
PID/UID/GID from the accepted Unix socket with `SO_PEERCRED`, verify the
process instance and active session through `AuthenticatedUnixCallerResolver`,
resolve installed application metadata, and construct one
`AuthorizedApplicationClipboard` for that connection. Identity fields and
capability claims supplied in request payloads are forbidden.

## Framing

- Magic: ASCII `AUCP`.
- Version: one byte, currently `1`.
- Operation: one byte, defined by `ClipboardOperation`.
- Payload length: unsigned 32-bit big-endian.
- Header size: 10 bytes.
- Maximum payload: `MAX_CLIPBOARD_CHUNK_BYTES + 4 KiB`.
- Unknown versions, operations, invalid magic and oversized frames fail closed
  before allocating or reading the payload.

The control budget is 4 KiB. Bulk data must be split into bounded transfer
chunks no larger than `MAX_CLIPBOARD_CHUNK_BYTES`; a single frame is never
used to carry an entire clipboard object. The overall transfer remains subject
to the existing 256 MiB ceiling and 30-second idle timeout.

A `BeginWrite` response contains a server-issued nonzero transfer ID. A
`WriteChunk` payload contains that connection-scoped transfer ID,
a length-prefixed validated MIME type, and one non-empty bounded byte chunk.
The MIME type is repeated on every chunk so one offer can carry independent
representations (for example, `text/plain` and `text/html`) without
conflating their byte streams. A receiver must reject a MIME type that was not
declared by the corresponding begin-write offer.

## Operations

| Code | Operation | Intended capability |
|---:|---|---|
| 1 | Current selection metadata | ClipboardRead |
| 2 | Begin write offer | ClipboardWrite |
| 3 | Write payload chunk | ClipboardWrite, rechecked during streaming |
| 4 | Finish write offer | ClipboardWrite |
| 5 | Read current selection | ClipboardRead, rechecked during streaming |
| 6 | List history metadata | ClipboardHistoryRead |
| 7 | Read history representation | ClipboardHistoryRead, rechecked during streaming |
| 8 | Clear history | ClipboardHistoryClear |
| 9 | Cancel pending write | Same connection's staged write only; an active read is cancelled by closing its socket |

The operation codes are a stable initial vocabulary. Strict typed request
codecs are implemented; the trusted server dispatches decoded requests through
an injected handler that receives only the authenticated
`ApplicationClipboard` facade. The concrete control dispatcher and bounded read-stream response path are
implemented; the application client SDK and end-to-end integration remain
separate work.

## Server requirements

1. Bind only inside a service-owned per-session runtime directory with
   restrictive ownership and permissions; do not unlink arbitrary pre-existing
   paths.
2. Bound accepted connections and active transfers. Use read/write timeouts,
   cancellation on disconnect and deterministic per-connection cleanup.
3. Authenticate from kernel peer credentials. Never accept PID, UID, GID,
   application ID, session ID or grant state from wire data.
4. Resolve process start time and active session; fail closed on PID reuse,
   stale processes, ambiguous package ownership or resolver failure.
5. Create one application facade per authenticated connection and drop it on
   disconnect so the provider revokes its client ID and transfers.
6. Recheck the live Permission Broker grant on every operation and while
   streaming. A successful begin/read request is not a reusable authorization.
7. Keep payload transfer incremental and bounded. Do not serialize large
   payloads into JSON or allocate based on untrusted lengths before validation.
8. Keep history opt-in and preserve the existing Sensitive/Ephemeral exclusion
   rules. The IPC layer must never bypass the Clipboard service to access its
   storage adapter.

## Implementation status

The versioned frame header and operation vocabulary are published in
`Aurea-APIs/aurea-clipboard/src/ipc/protocol.rs`. Header validation tests cover
invalid magic/version/operation, oversized lengths and the 16-bit boundary of
the 32-bit payload length. Strict typed request codecs are published in
`Aurea-APIs/aurea-clipboard/src/ipc/payload.rs`; they validate MIME values,
classification tags, history limits, transfer IDs and bounded chunks, and
reject truncated or trailing bytes.

The Unix listener and connection lifecycle are implemented in
`Aurea-APIs/aurea-clipboard/src/ipc/server.rs`. It binds only in a private
service-owned runtime directory, sets the socket to mode 0600, refuses to
replace an existing path, caps concurrent connections, and applies bounded
I/O and shutdown deadlines. Each accepted connection obtains PID/UID/GID from
kernel `SO_PEERCRED`, brackets procfs identity collection with process
start-time checks, and resolves the verified peer through
`AuthenticatedUnixCallerResolver` before constructing one
`AuthorizedApplicationClipboard`. The facade is dropped on disconnect, which
unregisters the provider client. Every decoded request is passed to an
injected handler with only the authorized facade; invalid headers close the
connection rather than attempting stream resynchronization.

The transport response envelope is one status byte followed by a 32-bit
big-endian payload length and bounded payload bytes. The concrete dispatcher
and streaming response path are described below. A synchronous Unix-socket client SDK now exposes typed selection and history
metadata, staged writes, chunked writes and sink-based streaming reads. Full
Shell / compositor integration and an end-to-end app-to-app test are not
implemented yet.
Validation remains on the Fedora development machine after pulling from
GitHub.


## Concrete control dispatcher status

`SystemClipboardIpcHandler` now implements the control path for current
selection metadata, staged writes, write chunks, write completion, cancellation,
history listing and history clearing. A write is not published to the active
selection until every MIME representation declared by the offer has been
received and `FinishWrite` succeeds. The source then serves the immutable
buffer through the provider's bounded stream interface.

Pending transfer identifiers are paired with a server-issued authenticated
connection identifier. A peer cannot address another connection's staged
write, and disconnect cleanup discards only that peer's pending state. Pending
write staging is capped at four writes per connection, sixteen globally,
32 MiB per connection and 64 MiB globally; each individual completed offer
remains subject to the 256 MiB transfer contract. The connection's existing
socket read timeout bounds abandoned transactions.

The read operations (`ReadCurrent` and `ReadHistory`) now return provider-owned
bounded streams. The server emits one response envelope per data chunk
(status 3), followed by a terminal success envelope (status 4), or a failure
envelope (status 2). The server never aggregates a complete clipboard object
in memory. The application facade rechecks the relevant permission while
relaying each chunk; disconnect drops the read stream and cancels its producer.
The response stream is synchronous per connection, so a client cancels an
in-flight read by closing that connection. A separate out-of-band cancellation
channel is not part of protocol v1.

The dispatcher and its tests have not yet been verified by a successful CI run
or a Fedora build.


## Streaming response envelope

Each response remains a status byte, a 32-bit big-endian payload length and
payload bytes. Status 0 is a single control payload; status 1 is rejected;
status 2 is failed; status 3 carries one non-empty bounded read chunk; status 4
terminates a successful read stream and has an empty payload. The receiver
must not treat status 3 as the end of the read. A failed or disconnected stream
must discard partial data unless the consuming application explicitly
supports partial results.
