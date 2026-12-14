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
| 9 | Cancel transfer | Same connection's active transfer only |

The operation codes are a stable initial vocabulary, not a claim that the
server handlers or payload schemas are complete. Each operation still needs
a strict typed payload/response codec and a server implementation before
applications can connect.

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

The Unix listener, socket-derived peer-credential adapter, response codecs,
streaming handlers and client SDK are not implemented yet. No build or tests
have been run for these latest changes; validation belongs on the Fedora
development machine after pulling the commits.
