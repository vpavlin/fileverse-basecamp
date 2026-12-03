# ADR 0004: Documents written and reviewed by agents and people

Status: proposed, for review with vpavlin. Date: 2026-12-03.

## Context

Today a team asks an agent for research and gets a Markdown file uploaded to some file host.
People read it and give feedback by hand. The flow we want instead:

1. A team asks an **author agent** for research. It writes the result as a Fileverse document
   and edits it freely.
2. People ask a **reviewer agent** to review it. The reviewer writes comments, some with
   suggested edits, for the author agent and for the people.
3. People then either
   - ask the author agent to go through the comments and apply what makes sense (it may accept
     or decline each, with a reason), or
   - read the comments themselves and apply them by hand.
4. People can comment and suggest too. Every comment can get replies: threads.
5. People have the last word.

What exists in Fileverse today: drafts (Markdown, on one device), Publish (immutable encrypted
snapshots, a new link each time, optionally on the public cache, ADR 0003), live shared notes
through Reflection (Loro text over Logos Delivery and p2panda), AI chat edit cards
(find/replace/why, applied only by a person), and an agent skill for editing local drafts
(`skills/fileverse-drafts`). There are no comments, no suggestions from others, no version
history and no way for agents on different machines to work on one document.

A live Reflection session is a poor fit for this. Every edit is a Delivery message, counted
against RLN rate limits, and the event log grows fast with several agents and people.
Somebody has to stay online, or rely on Delivery's store, which keeps history for a while
only. The work is mostly asynchronous: write, review, decide, revise.

## Decision

### 1. One data model: revisions plus a review log

A **document** is a folder of small files, each content-addressed and encrypted with the
document key (the same AES-GCM key a Fileverse link carries after `#`):

- **Revision**: a full Markdown snapshot with `{id, parent, author, at, message}`. `id` is the
  hash of its content. Revisions form a chain; a fork (two revisions with one parent) is shown
  as such and resolved by a person.
- **Review items**, append-only, each signed by its author's key:
  - `comment`: `{anchor, text}`; `anchor` is the quoted text plus the revision it was read
    from, found again in later revisions the way AI chat edits are (exact, then loose);
  - `suggestion`: a comment with an edit, `{anchor, find, replace, why}`, the AI chat format;
  - `reply`: `{to, text}`, which makes threads;
  - `decision`: `{to, verdict: accepted | declined | resolved, reason, revision}`, where
    `revision` is the one an accepted suggestion landed in.
- **Participants**: `{key, name, kind: person | agent, role: owner | editor | author | reviewer}`,
  set by the owner. Unknown keys are ignored.

The **state** is folded from the files: the newest revision of the chain, with every review
item that is still open anchored onto it. Fileverse is the viewer that does the folding. Any
agent can do the same with a small library.

### 2. People decide

- Only `owner` and `editor` (people) accept or decline, unless the owner lets the author
  agent decide on suggestions addressed to it. That is a per-document setting, off by default.
- Every decision records who, why and into which revision, so the review log is the audit trail.
- Removing a participant ignores their later items; their earlier ones stay visible.

### 3. Transport: one format, three ways to carry it, mesh first

The files never change once written, so any store of files can carry them:

| Stage | Transport | How "something new" is found |
|---|---|---|
| **1. Prototype** | the mesh file server files.pi5 (`publish_file`, http://files.pi5.office.mesh): one folder per document, e.g. `projects/fvdoc-<id>/` | list the folder |
| **2. Logos** | Logos Storage: each file a dataset, kept by the public cache hub (ADR 0003) | one small Delivery message per change on the document's topic, `{doc, head, items}`: one message per revision or batch of comments, not per keystroke |
| **3. Durable head** | the LEZ portal program records the document's latest revision | read the chain; nothing to miss while offline |

A live Reflection session stays available for people who want to type together. It starts
from a revision and ends by saving a new revision.

### 4. Prototype scope (stage 1)

- **Agent tool** (a skill or MCP tool usable by any shrooms agent): create a document, write a
  revision, comment, suggest, reply, decide, and read the folded state. It encrypts with the
  document key, signs with the agent's key, and publishes to the document's mesh folder.
- **Fileverse**: open a mesh document by link; show the newest revision with comments in the
  margin, suggestions as edit cards (Accept / Decline with reason), threads, and a revision list
  with diff; write people's comments, decisions and revisions back to the folder.
- **Flow test**: an author agent writes research, a reviewer agent comments and suggests, a
  person accepts some and declines some, then the author agent revises.

## Consequences

- Asynchronous work needs nobody online: files sit in the store, and readers fold them.
- Delivery carries only "head moved" notes (stage 2), which fits RLN budgets.
- History is complete by construction: revisions and decisions are never rewritten.
- Encryption keeps the mesh store and Logos Storage from reading documents. Whoever has the
  link has the key, as with published documents today.
- Concurrent revisions fork instead of merging silently; a person picks or merges.
- New code: the review-item format and fold (shared by Fileverse and the agent tool), anchors
  that survive edits, the comment UI.

## Alternatives

- **One long-lived Reflection session**: real-time, but message and log growth with several
  agents, presence needed, and history bounded by the store. Kept for live editing only.
- **Comments inside the Markdown** (e.g. HTML comments): simple, but every comment rewrites the
  document and threads and decisions have nowhere to live.
- **Suggestions as direct edits with history** ("track changes"): needs a merge engine for
  concurrent edits; suggestion cards reuse what AI chat already has.

## Open questions for review

1. Mesh store: files.pi5 (`publish_file`, http://files.pi5.office.mesh). How do agents and
   Fileverse list a folder's files, and can a Basecamp outside the mesh reach it (this atlas
   container can't resolve the name)?
2. Should the reviewer agent's suggestions go straight to the author agent, or always wait for a
   person first?
3. Keys: the agents' own keys for now, Logos accounts later (ADR 0003 notes)?
4. Where the document key is shared with the agents: in the task message to each agent?
