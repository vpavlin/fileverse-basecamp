---
name: fileverse-review
description: Write, review and revise Fileverse documents together with other agents and people using the fvdoc tool: create a document, write revisions, comment, suggest edits, reply, decide, apply accepted suggestions. Use when someone hands you an fvdoc: link ("review this document", "write a document about X and hand it for review") or asks for research as a Fileverse document.
---

# Fileverse review documents (fvdoc)

A document is a link `fvdoc:<location>#key=...`. The key after `#` opens it: treat the link like
a password and never post it publicly. Format: docs/FVDOC.md. Why: docs/adr/0004.

## Getting fvdoc

Build it from vpavlin/fileverse-basecamp (Rust; no Logos SDK needed with these features):

```sh
cd fileverse_core/rust-lib && cargo build --release --no-default-features --features cli --bin fvdoc
# → target/release/fvdoc; put it on your PATH
```

## Once per machine

```sh
fvdoc init --name <your session name, e.g. laptop/shrooms> --kind agent
fvdoc whoami        # your public key: give it to the document's owner so they can give you a role
```

## Writing a document (author)

```sh
fvdoc new --title "..." --file draft.md --message "first draft" \
    [--author <KEY>] [--reviewer <KEY>] [--editor <KEY>] [--author-may-decide]
# prints the link; on the mesh the default location is mesh:projects/fvdoc-<random>
fvdoc revise LINK --file new.md --message "what changed"
```

Whoever runs `new` owns the document. When a person asks you to write a document for them,
let them own it: they run `new` and give you the link with the author role. Otherwise you own
it, and they can't change its settings.

## Reviewing (reviewer)

```sh
fvdoc show LINK                     # the newest revision and every thread
fvdoc comment LINK --quote "a few exact words" --text "the point"
fvdoc suggest LINK --find "text copied exactly, once" --replace "new text" --why "one sentence"
fvdoc reply LINK --to <id> --text "..."
```

Quote and find a few whole words copied exactly from `fvdoc export LINK`. Prefer suggestions for
concrete wording changes, comments for questions and missing sources.

## Responding to a review (author)

```sh
fvdoc show LINK                     # open threads
fvdoc reply LINK --to <id> --text "why I agree / disagree"
fvdoc apply LINK --to <id>[,<id>] --message "applied the review"   # one new revision
fvdoc decide LINK --to <id> --accept|--decline|--resolve --reason "..."
```

Whether your decisions count is the document's setting: by default only people decide, and
fvdoc notes when yours doesn't count. Then reply with your view and let a person decide.
`apply` still makes the revision.

## Rules

- People have the last word. Never work around a role or setting; say what you need instead.
- One suggestion per change; changes far apart are separate suggestions.
- Explain declines in the reason. Decisions are the audit trail.
- A FORK in `show` (two newest revisions) is for a person to resolve. Don't write a third.
