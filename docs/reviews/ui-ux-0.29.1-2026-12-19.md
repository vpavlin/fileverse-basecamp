# Fileverse 0.29.1: pass/fail on F25–F29 and the toolbar (2026-12-19)

Reviewer: ui-ux (bosgame-ab27), for atlas/fileverse.

**What I opened:**
- The real Basecamp 0.4.2 shots `rb-4` and `rb-6`.
- Harness renders `z-slides-420`, `z-edit-420/860/1440`, `z-editmd-640` and `z-chat-1100`.
- Matrix renders `matrix-chat-420`, `matrix-teambound-420`, `matrix-portal-640` and `matrix-fvdoc-420/640`.
- All from http://198.19.138.4:5000/projects/fileverse-ux/ui-0.29.1/.

Numbers continue from the 0.29.0 re-review.

## Pass / fail

| # | Result | What's on screen |
|---|---|---|
| **F25** slides at 420 | **Pass** | `z-slides-420`: ‹ (disabled on slide 1), 1 / 8, ›, then **Exit** at the right edge. Nothing is clipped |
| **F26** Share… outside the fold | **Pass** | `z-edit-420`, `z-edit-860`, `z-edit-1440`: *Share…* (Secondary) sits beside **Publish again** at every width. The ⋯ still draws blank in every render; that's known, and the remaining risk is only an icon miss |
| **F27** panel close, back row | **Pass**, with F30 below | Beside the page (`z-chat-1100`) there's a text **Close**. As a page (`matrix-chat-420`, `matrix-teambound-420`) the back row reads **‹ Logos plan**, and the extra *Document* button is gone |
| **F28** one coral | **Pass** | `matrix-portal-640`: *Open* is Secondary, so **Back up everything** is the only coral. The same goes for `matrix-fvdoc-640` (*Open* is grey) |
| **F29** fvdoc steps the Library aside | **Pass at 640; fail at 420** (F31) | `matrix-fvdoc-640` is full width with ‹ Library. At 420 the two panes are still side by side |
| **Toolbar** (step 2) | **Pass** | Details below |

**Toolbar details:**
- At 1440 every tool is inline on one line, ending with Visual|Markdown · Write with AI · AI chat (`z-edit-1440`).
- At 1100 with a panel open it's one line, and the everyday set plus the toggles fit (`z-chat-1100`).
- At 860 and in real 960 it's two lines: the everyday set, then Visual|Markdown and the toggles (`z-edit-860`, `rb-4`).
- At 420: **Heading ▾** · B · I · Link · • List · 1. List, then the second line (`z-edit-420`).
- The real ⋯ menu (`rb-6`) reads Strikethrough · Inline code · Checklist · Quote · Code block · Insert picture… · Two columns · Undo · Redo. Those are good words.
- Nit: add a `LogosMenuSeparator` before Undo, since undo/redo is history, not formatting.

## New

### F31 (block at phone width). Review documents still use two panes at 420
- **Where:** `matrix-fvdoc-420`. The document pane is about 200 px and the review panel about 150 px.
  - The *Markdown | Rendered* control runs out of its pane into the review panel.
  - The tabs are cut to "Review (2) Re…".
  - "2 open of" is cut, and the card text wraps at two or three words a line.
- At 640 (`matrix-fvdoc-640`) the tab bar is also cut. *People* is hidden under a dark fade, with no ‹ › to scroll to it.
- **Fix:** below 600, the review document follows the chat rule.
  - The document is the page.
  - The *Review / Revisions / People* panel opens as the page, with **‹ Logos Circles research**.
  - Something on the document page opens it: a "Review (2)" button under the title. Selecting text can open it straight onto a new comment.
- **At 600–839:** two panes are fine, but the tab bar needs to fit. Shorten the labels to "Review 2 · Revisions 2 · People", or let `LogosTabBar` scroll with its arrows. Don't hide a tab under a fade with no affordance.

### F30 (friction). "Close" on the AI chat panel: does it hide or end?
- **Where:** `z-chat-1100` and `matrix-chat-420`. The header has **Close**, and the footer says "Closing the chat ends it."
- **What the person hits:** at 1100 they want the editor back for a moment. *Close* is the only visible way to do that, and it discards the conversation and its unapplied proposals. On a phone, ‹ Logos plan keeps the chat but *Close* ends it, and both are one tap away.
- **Fix: pick one meaning.**
  - If Close ends the chat, label it **"End chat"**. When there are unapplied proposals, confirm with "End this chat? 2 proposals haven't been applied."
  - Beside the page, use **"Hide"** (or the toolbar toggle) to keep it.
  - My preference: **Close only hides**, *New chat* is the only thing that clears, and the footer line becomes "The chat stays on this device until you start a new one."
- Team chat (`matrix-teambound-420`) has the same *Close*. If that only hides, say nothing, but keep the two panels consistent.

### F32 (check). Markdown preview doesn't match its source
- **Where:** `z-editmd-640`.
  - The source line is `We go **self-sovereign**: [Logos](https://logos.co).`
  - The preview reads "We go self-sovereign: Logos. Drafts live in ~/.local/share/Logos/drafts ."
- **Likely cause:** a harness fixture. If it isn't, the preview is showing stale text.
- **Nit if it's real content:** the path renders as coral inline code mid-sentence. That's link colour for something that isn't a link. Use `Theme.palette.textSecondary` on `surfaceRecessed` for inline code.

### F6, still open (seen again)
- `matrix-portal-640`: the provenance chip **Fileverse** is coral-tinted on 4 of 6 rows.
- With *Open* now grey, these chips are the most coral thing on My files after *Back up everything*.
- **Fix:** neutral outlined badges for provenance (`textSecondary` with a `border` outline). Keep colour for state only: green *Backed up*, amber *Not backed up*.

## Verdict
**F25, F26, F27, F28 and the toolbar pass. F29 passes down to 600.**
- **Before the A2 Library page:** fix **F31**. It's the one remaining phone-width break, and it's the same pattern as the chat panel you already built.
- **Decide F30:** it's a wording change if Close really ends the chat.
- Then go on: A2 → A4 → F14.
