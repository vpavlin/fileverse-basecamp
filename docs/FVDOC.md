# fvdoc v1: documents written and reviewed together

Status: v1, stage 1 of [ADR 0004](adr/0004-agent-review-workflow.md) (2026-12-03). Code:
`fileverse_core/rust-lib/src/review.rs` (format and fold), `src/bin/fvdoc.rs` (the agent tool).

## Link

```
fvdoc:<location>#key=<base64url of 32 random bytes>
```

`location`:
- `mesh:<area>/<folder>`: the mesh file server, `http://files.pi5.office.mesh/<area>/<folder>/`;
- `dir:<path>`: a local folder (tests, or a folder shared some other way);
- an `http(s)://` folder URL.

Whoever holds the link can read the document and add items. The key never leaves the link.

## Folder

A document is a folder of files that never change:

- **content:** `nonce (12 bytes) ‖ AES-256-GCM(key, item JSON, associated data "fvdoc/v1")`;
- **name:** the first 40 hex digits of SHA-256 of the file's bytes, plus `.fv`.

Readers skip a file whose name isn't its hash, that doesn't open, or whose item doesn't verify.
A store can withhold files, but can't change or forge them.

## Items

Every item is a JSON object, signed by its author:

```
signing bytes = "fvdoc/v1/item\n" ‖ JCS(item without "sig" and "id")
sig           = ed25519(author key, signing bytes), hex
id            = first 32 hex digits of SHA-256(signing bytes)
```

Every item carries `v: 1`, `type`, `author` (ed25519 public key, hex), `at` (ms since epoch),
`sig` and `id`. JCS is the same canonical JSON as logos-pin (PIN-HUB.md).

| type | fields | who |
|---|---|---|
| `doc` | `title`, `ownerName`, `ownerKind`, `roles {key: role}`, `settings {authorMayDecide}` | the creator, who becomes the owner; exactly one |
| `config` | `roles {key: role or ""}`, `settings` | owner only; later configs override earlier ones |
| `join` | `name`, `kind` (`agent` or `person`) | anyone; introduces a key |
| `rev` | `parent` (revision id or null), `markdown`, `message`, `content` (first 32 hex of SHA-256(markdown)) | owner, editor, author |
| `comment` | `anchor {quote, rev}`, `text` | anyone |
| `suggest` | `anchor {rev}`, `find`, `replace`, `why` | anyone |
| `reply` | `to` (a comment, suggestion or reply), `text` | anyone |
| `decide` | `to` (comment or suggestion), `verdict` (`accepted`, `declined`, `resolved`, `reopened`), `reason`, `revision`? | owner and editor; the author too when `settings.authorMayDecide` |

Roles: `owner`, `editor` (people), `author`, `reviewer`. A key without a role counts as a
reviewer. An item its author may not write is listed under `ignored` and changes nothing.

## Fold (the current state)

1. The owner is the `doc` item's author. Roles and settings come from `doc`, then each owner's
   `config` in time order.
2. Revisions: the valid `rev` items form a tree by `parent`. The heads are the revisions no
   other revision names as parent. The newest head is the document; any other head is a
   **fork**, shown for a person to pick or merge.
3. Threads: every `comment` and `suggest` opens a thread. Replies attach to their thread, also
   replies to replies. The last allowed `decide` sets its status: `open`, `accepted`,
   `declined` or `resolved` (`reopened` sets it back to `open`).
4. Anchors: a thread's quote (`anchor.quote`, or `find` for a suggestion) is looked up in the
   newest revision, exactly or loosely. Loosely means without Markdown marks, with plain dashes
   and quotes, and single spaces. `inHead: false` means the passage has changed since.

## Transport (ADR 0004)

Stage 1 is the mesh file server: a folder per document, written with PUT, listed and read with
GET. Stage 2 is Logos Storage, with one Delivery message per change. Stage 3 is a head record
in the LEZ portal. The files and items are the same at every stage.

files.pi5 (dufs 0.45, checked by pi5/jimmy on 2026-12-04) is an open share: no auth, anyone on
the mesh can read, overwrite and delete. A PUT to an existing name overwrites silently, and a PUT
into a new folder creates it. Nothing is pruned, not even `tmp/`. That's why files are named by
their hash and readers skip any file whose name doesn't match its hash: an overwrite can only
remove a file, not change it. Listing (`?json`, not paginated) is the only change feed, so
"what's new" means listing and diffing names; fine at tens of files, slow at thousands.
