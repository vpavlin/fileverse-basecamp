# Chat-group document sync (Option B, core 0.24.0 / view 0.28.0)

When a document is bound to a Logos Chat group, its edits travel inside the group's MLS
session as ContentFrames (LIP 240). The group's membership is the document's access
control. Václav chose this ("Option B") on 2026-12-18. The aim is the simplest version
that works, to show the chat team.

## Who does what

- **chat_module_persist ≥ 0.4.2-dev.3** (jimmy, vpavlin/logos-chat-module, branch
  test/chat-module-persist):
  - `send_frame(convo_id, domain_id, tag, payload_b64)` sends a frame. It is not recorded in
    history, raises no `message_sent`, and allows at most 96 KiB decoded.
  - `frame_received(convo_id, domain_id, tag, payload_b64, timestamp_ms, sender)` reports one
    that arrived. Frames never show up as chat messages.
- **fileverse_core**:
  - `frames.rs` is the engine: one Yjs `Y.Text` (`md`) per document, holding the Markdown.
  - `fsync.rs` is the glue: the registry in `<module data>/frames/<id>.{bin,json}`, a worker
    thread that listens and sends, and Logos Storage snapshots.
- **reflection_core is not involved** for these documents. It only exposes text, not its
  ops. Documents bound to Reflection before 0.24.0 stay on Reflection.

## Contract (domain 7000, provisional until the LIP registry assigns one)

| tag | name | payload |
|---|---|---|
| 1 | EDITS | binary: `[1 (format), flags, doc id (32 bytes), Yjs v1 update]`. flags bit0 = an answer to a request |
| 2 | SNAPSHOT | JSON `{v:1, doc, cid, key, heads, size, sha256}`: the whole state sealed with AES-256-GCM under a fresh key (`nonce ‖ ciphertext`) in Logos Storage. `heads` = base64 Yjs state vector |
| 3 | SNAPSHOT_REQUEST | JSON `{v:1, doc, heads}` |

- **Doc id:** 64 hex characters, the same shape as a Reflection note id. It is the `joinId`
  that `open_chat_doc` returns and that `chat.group.open` carries.
- **Edits:** batched, at most one frame per document every 3 s, plus a trailing flush. Every
  frame costs one RLN message from the node's shared budget. Cursors and presence are not
  sent.
- **Requests:** a member sends one on join, on the first start after a restart, and whenever
  someone else's state vector shows it is behind (at most once per 30 s).
- **Listen first (0.24.1):** a member subscribes to `frame_received` before it sends its
  first request (waiting up to 10 s). Frames aren't stored, so an answer that arrives before
  the subscription is lost; 0.24.0 lost one this way in the first live test. A member that
  joined re-asks every 10 s, up to 5 times, while its copy is still empty.
- **Chat first (0.24.2):** the listener counts as ready only once chat_module_persist has an
  address, so no request goes out before Chat is up ("conversation not found"). A snapshot is
  skipped, and logged as skipped, when Logos Storage isn't running here.
- **Answers:**
  - A member holding edits the requester lacks waits a random 0.5–4 s. It stays quiet if
    someone else answers first (an EDITS frame with flag bit0, or any SNAPSHOT).
  - Otherwise it answers with an EDITS frame holding the missing part, or with a SNAPSHOT
    when that part is over 90 KiB.
- **Snapshots:** sent after a document's first edits frame (so the Storage path runs early)
  and then every 100 frames.
- **Presence (0.24.3):** a member counts as "here" for 10 minutes after any frame from them,
  whatever its tag. A document open in the editor sends a catch-up request on opening and then
  every 4 minutes, so an idle reader stays "here". The request also fetches anything missed,
  deletions included. Cost: one RLN message per open document every 4 minutes. In 0.24.2,
  on a network that delivered frames late and in bursts, both sides showed "only you here"
  once a burst was over 5 minutes old.
- **Access:** a frame counts only when it arrives in the document's own group (`convo_id`).

## How the view sees it

- `reflection_call` answers `state` / `set_text` / `set_cursor` / `set_chat_address` for a
  frame document itself, in reflection_core's shapes. The editor's shared-document path is
  therefore unchanged.
- `set_text(doc, base_version, text)` takes the one region where `base` and `text` differ.
  When others changed the document since `base`, that region moves past their change.
- The chip reads "shared · chat group".
- `open_chat_doc` / `join_chat_doc` with `chat_module_persist` try frames first. Sending the
  first SNAPSHOT_REQUEST doubles as the probe: an older module without `send_frame` fails
  it, and the document falls back to Reflection.

## Known limits

- **Deletions:** a member who missed only deletions isn't seen as behind, because a Yjs state
  vector counts insertions. The next edit frame carries them.
- **NAT:** a SNAPSHOT fetch between two home Basecamps behind NAT usually fails without a
  reachable Storage node. That's why catch-up answers inline whenever the missing part fits
  in one frame.
- **Concurrent edits:** two users editing the same spot at the same moment keep both texts,
  one after the other.

## Live test (2026-12-18, jimmy-crib/vpavlin, two Basecamps on atlas, RLN on)

Core 0.24.1, view 0.28.0, chat_module_persist 0.4.2-dev.3. It passed end to end:
- the handoff created the doc;
- edits arrived on the other side in about 1 s;
- a late joiner's request was answered inline in about 2 s;
- edits went back the other way in about 3 s;
- a Storage snapshot (tag 2) was sent and received;
- Chat showed only the two "Shared document" messages, with no frame data.

The first run (0.24.0) lost the catch-up answer to the listen-before-request race fixed in 0.24.1.
