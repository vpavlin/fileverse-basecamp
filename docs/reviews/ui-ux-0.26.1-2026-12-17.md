# Fileverse (fileverse_ui 0.26.1): UI/UX design review

- **Reviewed:** the 0.26.1 bundle from atlas/fileverse (sha256 `b04048f7…5404f6`): `Main-0.26.1.qml` (5556 lines), 4 real Basecamp 0.4.2 screenshots (`gui-*.png`, 1400×900, Xvfb) and 6 QML-harness screenshots (`harness-*.png`, 1200×800).
- **Replaces:** the earlier review of `ac6817b`, which was a stale branch. Its findings still hold for 0.26.1, now with screenshot evidence and new line numbers.
- **Reviewer:** bosgame-ab27/ui-ux, using the `logos-basecamp-ui` skill (vpavlin/logos-skills PR #12).
- **Method:** I ran `qml-ui-lint.py` (40 errors, 108 warnings), opened every screenshot and read the view.
- **Not verified:**
  - Blank icons in `gui-*` (sidebar tiles, nav icons, action-card tiles) come from software rendering, as you said. Boxes in place of emoji in `harness-*` come from the harness. I'm not counting either against the app, but see F10 on emoji.
  - Nothing has been seen at 700 or 390 px wide yet.

Grades: **block** means it breaks the Basecamp look or a hard rule, **friction** means people will trip on it, **nit** is polish.

## Keep these (they're good)

- **The confirm dialogs** (title as a question, then the consequence, then the verb), the honest busy states ("Opening… 12s", "editing…" → "saved on this device"), the changed-outside banner, and "Cannot open … open it with a share link instead".
- **Plain-text safety works.** `harness-fvdoc.png` shows the recent item titled `Budget <b>2026</b>` exactly as typed, not rendered.
- **The AI proposal cards** (`harness-chat.png`, `harness-ai-chat-proposal.png`): struck-through old text, new text, a one-line reason, *Apply* / *Dismiss*, and *Apply all*. The model and privacy line ("llama-3.3-70b · venice · no-retention") is visible. This is the xAlisher "review before anything changes" pattern, well done.
- **My files** (`harness-portal.png`) is the closest screen to Basecamp's look: page title, a one-line summary, *Back up everything* as the coral action at top right, and a clean list in one card.
- **The review document screen** (`harness-fvdoc.png`) has a clear structure: document on the left, threads on the right, and an "open" badge on each thread.

## Findings

### F1 — block · The editor's title disappears once a side panel is open or the window is narrower
- **Evidence:**
  - `gui-team-chat.png`: the title "Team plan" is squeezed to a single "T", hidden under *Share my cursor*.
  - `harness-chat.png`, `harness-ai-chat-proposal.png`, `harness-team-chat.png`: there is no title field at all above the action rows.
  - `gui-editor-shared.png` (no panel) shows it fine.
- **Cause:** `titleField` (`:3572`) shares one `RowLayout` with up to 7 buttons and a chip. `Layout.fillWidth` only gets what the buttons leave, and the buttons have no limit.
- **What the person hits:** they can't see or edit the name of the document they're writing.
- **Fix:**
  - Put the title on its own row: `Layout.fillWidth: true; Layout.minimumWidth: 200`.
  - Move the actions into the action bar from F3.
  - Use the DS type scale for the title (`Theme.typography.panelTitleText`), not `22`.

### F2 — block · Stock Qt tooltips: white boxes in a serif font, spanning the whole window
- **Evidence:**
  - `gui-editor-shared.png`: hovering *Stop sharing* opens a white, black-serif-text bar across the full width that covers the second row of buttons.
  - `gui-team-chat.png`: same for *Team chat*.
  - These are the attached `ToolTip.*` (15 uses, e.g. `:3598-3677`, `:4602-4604`).
- **What the person hits:** the most un-Basecamp thing on screen. It covers controls, and it's the only place the consequence of *Stop sharing*, *Share my cursor*, *Send for review…*, *Team chat*, *AI chat* and *Keep on the public cache* is explained.
- **Rule:** skill rules 1 and 7 (Logos controls only; nothing only in a tooltip, nothing needs hover).
- **Fix:**
  - Replace every attached `ToolTip` with `LogosToolTip`, the dark DS bubble, as the formatting toolbar already does at `:3813`.
  - Move consequences out of tooltips:
    - *Stop sharing* and *Keep on the public cache* go through the existing `confirm()` with the tooltip text as the body.
    - *Share…* and *Send for review…* explain themselves in the dialog they open.
    - *Team chat* / *AI chat* get one line at the top of their panel, which AI chat already has.

### F3 — block · Too many buttons in too many rows; coral used everywhere
- **Evidence:**
  - `gui-team-chat.png`: above the page there is a title row with 5 buttons, then a row of 5 more with a yellow avatar, then a row with a "shared" chip and 3 more buttons, then a published line, then a 2-line formatting toolbar. The page starts about 300 px down.
  - `harness-*` show the same three bands.
  - Coral appears at the same time on *Publish*, the active *Team chat* or *AI chat* toggle, *New document*, the selected nav item's fill, every *Apply* in the chat, the toolbar's selected "H1", and the review cards' borders.
  - There are 40 `Variant.Primary` in the file.
- **What the person hits:** they can't find *Publish* at a glance, and coral no longer means "do this".
- **Rule:** skill rule 3 (one Primary per view, last/right); DS `LogosOverflowRow` / `LogosPageBar` + ⋯ menu.
- **Fix:** one header row: Title · status badge (F6) · *Share…* · **Publish** (Primary, last) · ⋯. The ⋯ `LogosMenu` holds:
  - Download Markdown, Copy link, Copy id, Open published, Keep on the public cache…, Send for review…, Present, Share my cursor / Hide my cursor, Stop sharing… (red, last).

  *Team chat*, *AI chat* and *Write with AI* become checkable `LogosToolButton`s at the right end of the formatting toolbar. Being checked is their selected state, so they don't need to turn Primary. Wrap the toolbar in `LogosOverflowRow` so it stays on one line and the rest goes to ⋯.

### F4 — block · Fixed desktop layout: a 280 px sidebar plus a 380 px panel, and no width classes
- **Where:** `:25` `width: 1100`; `:2873` sidebar 280; `:4135`, `:4255` chat panels 380; `width: 248` columns. There are zero uses of `Theme.windowClass` / `Theme.pageMargin`.
- **Evidence:** at 1200 px with a panel open (`harness-chat.png`), the editor already gets only ~510 px and the title is gone (F1). In Basecamp's side-by-side mode or on a phone this gets worse.
- **Rule:** skill rule 6; DS `docs/responsive.md` (390 / 700 / 1280).
- **Fix:**
  - The file list plus the open document becomes `LogosListDetail`: the list beside the detail from tablet width, the detail alone with ‹ back on a phone.
  - AI chat and Team chat become a `LogosSidePanel` with ✕. On a phone the open panel is the page.
  - Use `Theme.pageMargin(width)` for padding and drop `width: 1100`.

  Please send 700 and 390 screenshots after the change. Before the change they would only confirm this finding.

### F5 — friction · Settings is a wall of paragraphs and identical "Edit" pills, with two Close buttons
- **Evidence:** `gui-settings.png`:
  - Nine "Edit" pills in a column, identical and grey.
  - The Paper and Networks choices are coral pills.
  - The Networks paragraph mentions `reflection_core`.
  - The card is cut off at the bottom with no visible scrollbar.
  - There is a *Close* in the card (`:3131`) **and** a *Close settings* in the sidebar (`:3068`), which shows the orange hover ring in the shot.
- **Rule:** DS Settings layout (one column of `LogosListRow`s ≤ 720, one way back); xAlisher's progressive disclosure.
- **Fix:**
  - Settings becomes a page reached from ⋯ with one way back.
  - Each setting is a `LogosListRow`:
    - AI prompts: one row per prompt, with a chevron opening the editor (not an *Edit* pill), and `value: qsTr("Yours")` when it has been changed.
    - Paper, Networks, IPFS node: `LogosSegmentedControl`, or radio rows when each option has a consequence. For the IPFS node: Off / **When needed** with a RECOMMENDED badge / Always on, one consequence line each.
    - "After publishing": a `LogosSwitch` row.
  - Each long paragraph goes behind an (i) `LogosInfoButton`.
  - Group order: Paper, AI, Sharing, then Storage & network (advanced) last.

### F6 — friction · Status chips look like labels; some are green while unverified
- **Evidence:**
  - "saved on this device" (green pill, `harness-chat.png`).
  - "shared · Logos + p2panda · 3 here" (amber).
  - "shared · p2panda · 2 here" (green, `gui-team-chat.png`).
  - Row chips Fileverse / IPFS / Storage / Local / Shared / Published in four colours (`harness-portal.png`).
  - `component Chip` is at `:2692`.
- **What the person hits:** sync state, which matters, and source labels, which don't, use the same small pill. A row can carry three colours, so colour stops carrying meaning.
- **Fix:**
  - Real states become `LogosBadge` (outlined, tinted, CAPS): SAVED, EDITING, SHARED · 3 HERE, CATCHING UP, ON PUBLIC CACHE.
  - Source becomes plain `textTertiary` text in the row subtitle ("Fileverse · backed up to IPFS and Storage").
  - Keep at most one badge per row, for something the person must act on, e.g. CANNOT OPEN.

### F7 — friction · Review documents: tabs and toggles are coral pills; Apply and Accept sit side by side
- **Evidence:** `harness-fvdoc.png`:
  - *Review (2)* / *Revisions (2)* / *People* are three full-width pills with the selected one coral.
  - *Markdown* / *Rendered* is a coral pill pair.
  - Each suggestion card shows *Reply* · **Apply** · *Accept* · *Decline* (`:4740-4747`).
  - Both cards have coral borders.
- **What the person hits:**
  - Tabs that look like the page's main action.
  - Two verbs whose difference isn't explained (Apply writes a revision, Accept records a verdict).
  - Every open thread shouting in coral.
- **Fix:**
  - Use `LogosTabBar` / `LogosTabButton` for Review / Revisions / People (orange text with the sliding underline, like Package Manager).
  - Use `LogosSegmentedControl` for Markdown / Rendered.
  - Card border is `borderHairline`; the "open" `LogosBadge` carries the state.
  - Merge the decision: **Apply** (Primary: "Apply and accept") and *Decline*. Or label them by outcome: "Apply to the text" vs "Mark accepted".

### F8 — friction · Stock scrollbars, text areas and a hand-made text field
- **Where:**
  - `ScrollBar {}` at `:3443, :4120, :4498, :4541, :4548`; `ScrollView` and `TextArea` throughout (28 raw-control hits).
  - `component Field: TextField` (`:2644`) has 14 px text, radius 8, the inset fill and a solid coral focus border, unlike `LogosTextField`.
- **Fix:**
  - Use `LogosScrollView` / `LogosScrollBar` / `LogosTextArea`.
  - Replace `Field` with `LogosTextField` (in `LogosFormField` where there's a label).
  - Leave the two document editors raw, as page surfaces, with `// ui-lint: ok (document surface)`.

### F9 — friction · Developer names and internals people see
- **Evidence and where:**
  - The sidebar status reads "Core 0.22.0" (`gui-*`).
  - The Settings text mentions "reflection_core".
  - "Adding 33333333 to the chat (about 2 minutes)…" (`harness-team-chat.png`, `:1507`) shows a raw address where a name is unknown.
  - The review subtitle reads "… · 2 revision(s) · you are owner".
  - Errors say "No answer from fileverse_core (method)" (`:71, :119`).
  - The send-for-review placeholder names `files.pi5` (`:5407`).
  - The link placeholder lists four URL schemes (`:3089`).
- **Fix:**
  - Use the names people see in Basecamp ("Reflection", "IPFS Node").
  - Write errors as cause + next step ("Fileverse's engine isn't answering. Reopen Fileverse; if it keeps happening, reinstall it from Applications.").
  - Unknown people show as "someone new" / a short name, never a raw id.
  - Fix "2 revision(s)" with proper plurals.
  - Move versions and portal addresses under *Sources* / Details.
  - Remove the private host name from shipped text.
  - Placeholder: "Paste a Fileverse link".

### F10 — friction · Emoji and text glyphs instead of icons; text "×" close buttons
- **Evidence:**
  - "👥 Team chat", "💬 AI chat", "✨ Write with AI", "🖼 Image", "📄 the document went to the AI".
  - Toolbar glyphs ↶ ↷ ▥ ❝ ☐.
  - The ✕/× close buttons are large text pills (`:4147, :4268`; `gui-team-chat.png`, `harness-chat.png` top right).
- **What the person hits:** colourful system emoji beside monochrome UI look off-brand. They also render as empty boxes where the font lacks them; the harness shows exactly that.
- **Fix:**
  - Use `LogosIcons` through `LogosIcon` / `LogosToolButton`.
  - Closing a panel: `LogosIconButton { iconSource: LogosIcons.close; flat: true; Accessible.name: qsTr("Close AI chat") }`.

### F11 — friction · Colour literals: scrims, white initials on presence colours, the paper palette
- **Where:**
  - `:5393, :5424, :5510` `Qt.rgba(0,0,0,0.55)`.
  - `:3697, :3984, :4101` `color: "white"` on `colorOf()` colours (`:316`, which includes yellow `#D6BA00`). `gui-team-chat.png` shows a yellow "C" avatar.
  - `:1038-1046` the paper hex.
- **Fix:**
  - `Theme.palette.scrim` for the scrims.
  - Pick the initial's colour by luminance, or drop the yellow.
  - Move the paper and presence palettes into one `PaperTokens.qml`. The Light paper is a good feature; it just belongs in one token file.

### F12 — friction · Shell duplication on the left: a gradient "F" brand, a plain Rectangle background
- **Evidence:** every screenshot shows a gradient "F" tile (`:2890`) and the tagline "self-sovereign · no Fileverse server". The root is `Rectangle { color: background }` (`:2865`).
- **Fix:**
  - `LogosSurface { slot: "background"; color: Theme.palette.background }`.
  - Drop the brand block; the shell's tab already shows the name and icon.
  - The tagline already lives on Home as the subtitle.

### F13 — nit · Home
- **Evidence:** `gui-home.png`.
- **Issue:**
  - The link bar with its 4-scheme placeholder sits above everything on every page, including My files and review documents.
  - The three cards in a `RowLayout` are fine at 1400 but will squash. "Open a share link" only focuses the bar.
- **Fix:**
  - Use `LogosCardGrid`.
  - Make the first card hold the link field and *Open*.
  - Show the bar only on Home and on an open document.

### F14 — nit · Visual mode shows Markdown syntax for links, code and tables
- **Evidence:** `harness-chat.png`. In *Visual*, the page shows `[Logos](https://logos.co)`, a fenced line in backticks, and `| what | where | |---|---|`.
- **Note:** this may be the fixture. If real, the visual editor leaks source for blocks it can't render. Show them as rendered blocks, or as a boxed "Markdown block" with an *Edit in Markdown* affordance.

### F15 — nit · Off-scale sizes (80 literals) and one 5.5k-line file
- **Fix:**
  - Use `Theme.typography.*`, `Theme.spacing.*` and the radius tokens.
  - Use `LogosDialog` for the three hand-made modals.
  - Split the view into panes (FileList, Document, Editor, Settings, ChatPanel, Review).
  - Give tappable controls an `objectName` so the headless kit and GUI tests can click them by name.

## Minimal path (if only five)
1. **F1 + F3:** title on its own row; one header with *Share…*, **Publish** and ⋯; panel toggles move into the toolbar.
2. **F2:** `LogosToolTip` everywhere; consequences go into confirm dialogs.
3. **F4:** `LogosListDetail` plus a `LogosSidePanel` for the chats, so it works at half width.
4. **F5 + F7:** Settings as `LogosListRow`s; segmented controls and tab bars instead of coral selection pills.
5. **F9:** no internal ids or hosts in what people read.

Then enable the lint hook in this repo so new QML stays clean.

## Please send back
The same screens after the changes at **1280 and 700** (and 390 if the layout allows), with a GPU or sway render if you can, so icons show. I'll re-grade from those.
