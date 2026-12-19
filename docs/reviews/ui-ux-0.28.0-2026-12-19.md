# Fileverse (fileverse_ui 0.28.0): deep review, responsive layout first (2026-12-19)

Reviewer: ui-ux (bosgame-ab27), for atlas/fileverse and Václav.

**Evidence:**
- I opened 30 of the 50 harness renders. That covers every screen at 1100, plus `home` at 1440/860/420, `edit` at 1440/1100/860/640, `chat` at 1100/860, `teambound` at 1440, `doc`/`portal`/`settings`/`sheet` at 640, and `fvdoc` at 1440/860. The renders are at http://198.19.138.4:5000/projects/fileverse-ux/view-0.28.0-2026-12-19/.
- Source: vpavlin/fileverse-basecamp `main` 3a312f8 (`fileverse_ui/metadata.json` already says 0.28.0), `fileverse_ui/Main.qml`, 5,818 lines.
- Lint: `qml-ui-lint.py` gives 30 errors (hex) and 91 warnings (77 size literals, 4 stock controls, 1 rich text, 3 fixed widths).
- DS reference: logos-design-system master 103a1e7. Basecamp 0.4.2's root DS pin 5f57a79 has every layout named below (`LogosSidebarLayout`, `LogosSidePanel`, `LogosListDetail`, `LogosOverflowRow`, `LogosPageBar`, `LogosSections`) and the same breakpoints. I checked with `git ls-tree 5f57a79`.

**Numbering:**
- F1–F15 keep their 0.26.1 meaning. Their status is in Part B.
- New findings start at F16.
- Part A is the layout plan (your question 2). It resolves F4, F16, F17 and F18.

**Harness caveat:** the renders draw `LogosIcon` blank and emoji as tofu (▯). Blank icon squares and ▯ in *document content* may be fine in real Basecamp. ▯ in *UI labels* is a finding either way (F10).

---

## Part A. Layout plan for narrow widths

### A0. Why it overflows today (the mechanism)
- The page is a root `RowLayout` (`Main.qml:3067`) of a `Layout.preferredWidth: 280` sidebar (`:3073`) and a content `ColumnLayout`.
- A `RowLayout` gives each child at least its **minimum** width. The content column's minimum is the widest minimum among its rows:
  - the editor's action `RowLayout`s;
  - My files' header row with *Refresh* / *Back up everything* (`:3550`);
  - the segmented filter plus the filter field;
  - Settings' rows of `Edit` pills;
  - the review pane's `Markdown | Rendered` segmented (`:4890`, `Layout.preferredWidth: implicitWidth + 32`).
- When the window is narrower than 280 plus that minimum, the RowLayout simply runs past the right edge.
- The open document page shows the fix already works: its buttons are in a `Flow` (`:3678`) and `doc-640` fits.

**Mechanical fixes (what you're already doing):**
- Every text-bearing child in a row: `Layout.fillWidth: true; Layout.minimumWidth: 0` (or a real minimum such as 160 for the title), plus `elide`.
- Every row of 3+ buttons: a `Flow`, or better, `LogosOverflowRow` (A3).
- The root content column: `Layout.minimumWidth: 0`, so it can never push the window wider.

### A1. Breakpoints
Measure on Fileverse's **own width** (`root.width`), not the window. Use the DS classes so Fileverse switches where Basecamp's own pages switch: `Theme.windowClass(w)` is phone below 600, tablet 600–839, desktop from 840.

| App width | Name | Library (today's sidebar) | Page | AI chat / Team chat / Review panel |
|---|---|---|---|---|
| ≥ 1180 | wide | beside, **240** (was 280) | fills the rest | beside the page, **320** (`Theme.layouts.sidePanel.width`; was 380) |
| 840–1179 | desktop | beside while no panel is open | fills | opening a panel **hides the Library**; it comes back on close |
| 600–839 | tablet | **not beside**: it becomes the Library page (A2) | full width, with ‹ Library | the panel replaces the page, with ‹ back to the document |
| < 600 | phone | as tablet | as tablet, with header actions in ⋯ and the Primary pinned | as tablet |

**Why 1180:**
- the page needs about 560 for the editor at a readable measure (`Theme.layouts.sidebarLayout.minimumContentWidth` is 560);
- 240 + 560 + 320 = 1120, plus page margins.

**Why the Library goes at 840 and not later:** at 700 a 240 sidebar would leave 460 for an editor with a two-line toolbar. In Basecamp's side-by-side mode on a 1440 screen, the app is about 700 wide, the case Václav hit.

### A2. What the sidebar becomes
**Desktop and wide** use `LogosSidebarLayout`, which measures itself. Bind `minimumContentWidth` to the open panel, so one rule covers both rows of the table:
```qml
LogosSidebarLayout {
    id: body
    anchors.fill: parent
    sideWidth: 240
    minimumContentWidth: 560 + (pagePanels.panelOpen ? Theme.layouts.sidePanel.width : 0)
    side: Library { compact: false }             // today's sidebar column, minus the brand header (F12)
    PagePanels { id: pagePanels; anchors.fill: parent; libraryShown: body.sideShown }
}
```

**Tablet and phone (`!body.sideShown`): no ☰ drawer.** The DS rules it out ("navigation that hides behind ☰ is easy to miss"). The Library becomes a page of its own, the app's home:
- A page header "Fileverse" with the engine status as one badge (F24), and the link field + **Open** under it.
- A `LogosSegmentedControl { model: ["Recent", "My files", "Local"] }`: three choices, shown, not hidden (rule 4). It replaces the three nav rows.
- The list for the chosen segment: today's *Recently opened* / *Portals* / *On this device* rows, as `LogosListRow`s.
- On *Local*: **New document** as the Primary, and *Join a shared document…* as Secondary.

Opening anything pushes the page with a `LogosPageBar { canGoBack: true; title: … }`. ‹ (and Esc / Back) returns to the Library with the segment and scroll position kept.

This is `LogosListDetail`'s phone behaviour, but I'd **not** use `LogosListDetail` itself here. At tablet width it insists on two panes with a 320 list (`Theme.layouts.listDetail.tabletListWidth`), which leaves an editor only 280–520 px. Your page is a full editor, not a message. A plain `StackLayout { currentIndex: libraryShownAsPage && !pageOpen ? 0 : 1 }` with the page bar's ‹ is simpler and does exactly this. (DS note at the end.)

### A3. How the header actions wrap or overflow
**Rule for every page:** the Primary is **never** inside the part that folds. Everything else goes through `LogosOverflowRow`, whose ⋯ menu repeats the actions in menu words. Today the Primary is the rightmost button, so it's the first thing clipped (F17).

**Editor** (`:3737-3940`). Today that's 2 rows, 10 buttons, and the formatting toolbar wraps to two lines.
```
Row 1  [ Title field, fill, min 160 ...................... ]  [Publish]          ← Primary, always visible
Row 2  (SHARED badge) (Published 22 Oct · each publish makes a new link)    [Share…][Present][Send for review…] ⋯
Row 3  formatting toolbar ......................................................... ⋯   [Visual|Markdown]
```
```qml
RowLayout {
    Layout.fillWidth: true
    LogosOverflowRow {
        Layout.fillWidth: true
        LogosButton { compact: true; text: "Share…"; visible: !root.isShared; onClicked: root.shareClicked() }
        LogosButton { compact: true; text: "Present"; onClicked: root.present() }
        LogosButton { compact: true; text: "Send for review…"; onClicked: root.sendForReview() }
        menu: LogosMenu {
            LogosMenuItem { text: "Share…"; visible: !root.isShared; onTriggered: root.shareClicked() }
            LogosMenuItem { text: "Present"; onTriggered: root.present() }
            LogosMenuItem { text: "Send for review…"; onTriggered: root.sendForReview() }
            LogosMenuSeparator {}
            LogosMenuItem { text: "Download Markdown"; onTriggered: root.downloadMarkdown(...) }
            LogosMenuItem { text: "Copy link"; ... }
            LogosMenuItem { text: "Open published"; ... }
            LogosMenuItem { text: "Keep on the public cache…"; ... }     // opens the confirm with today's tooltip text
            LogosMenuItem { text: root.cursorShared ? "Hide my cursor" : "Share my cursor"; visible: root.isShared; ... }
            LogosMenuItem { text: "Copy id"; visible: root.isShared; ... }
            LogosMenuSeparator {}
            LogosMenuItem { text: "Stop sharing…"; visible: root.isShared; labelItem.color: Theme.palette.error; ... }   // red, last (the DS has no destructive flag yet)
        }
    }
}
```
- The ⋯ menu always holds the rare actions, even at 1440. Only the three common ones live in the row and fold.
- *AI chat*, *Team chat* and *Write with AI* move to the end of the formatting toolbar as checkable `LogosToolButton`s (F3). Today they sit in the action row, where they look like actions but are view toggles.
- **Formatting toolbar:** one `LogosOverflowRow`, ordered by use: `Text H1 H2 H3 | B I S | Link | • List  1. List  Task | Quote  Code | Image  Columns | ↶ ↷`.
  - Its menu repeats them.
  - `Visual | Markdown` stays outside, at the far right. It's a mode, not an action, and must always be visible.
  - Below 600, collapse `Text H1 H2 H3` into one `Heading ▾` button with a `LogosMenu`, which saves about 150 px.

**Open document** (`doc-*`, `:3678` Flow):
- Make **Edit a copy** the Primary (the 0.27 nit). Keep `Present` and `Keep on my IPFS` in an OverflowRow.
- Put *Copy to Logos Storage, Copy Markdown, Download Markdown, Sources* in ⋯.
- Today, at 640, it's 7 grey pills in 4 rows above the text.

**My files** (`:3550`):
- Title + meta on the left, **Back up everything** (Primary) on the right, *Refresh* as a `LogosIconButton` (↻, `Accessible.name: "Refresh"`).
- Below 600, the Primary goes under the meta line at full width.
- Filters: below 700, the segmented control (All / Fileverse / Local / Shared) takes its own row at full width, and the filter field goes on the row under it.

**Review document** (`fvdoc`, `:4880-5010`):
- The document plus the *Review / Revisions / People* panel is a `LogosSidePanel` (panel 320) under the same rule as A2.
- The `Markdown | Rendered` segmented gets its own row above the text when the document card is narrower than 480 (F18).

**Settings:** use `LogosSections` (A4).

### A4. Settings becomes `LogosSections`
This resolves F5 at the same time. Sections: *Paper*, *Shared documents*, *AI prompts*, *Review documents*, *Public cache*, *IPFS gateways*, *IPFS node*, *About*.
- From tablet width the list sits beside the section (200, or 168 on a tablet). On a phone the list is the page and each section opens under "‹ Settings".
- *AI prompts* becomes `LogosListRow`s with a chevron (`Write with AI: how to answer ›`), not 9 `Edit` pills.
- One way out: the section list replaces the sidebar's *Close settings*, and the card's *Close* goes away (both exist today, `:3330` and the sidebar).

### A5. Home
- The three cards become a `LogosCardGrid`: 3 across on desktop, 1 column on a phone (never 2 + 1).
- Card height comes from content. Today the third card's text runs past its bottom at 860 (`home-860`).
- The title and lead text wrap; they already do.

### A6. Checks to add to the harness
- At 1440, 1100, 860, 700, 640, 420: for every visible `LogosButton`, `mapToItem(root, width, 0).x <= root.width`, and the Primary is visible. That one assertion would have caught F16 and F17.
- Open AI chat at 1100 and 860; open Settings and My files at 640.

---

## Part B. Findings, numbered (block / friction / nit)

### Status of 0.26.1 findings at 0.28.0

| # | Status | Evidence |
|---|---|---|
| **F1** title disappears | **Fixed.** The title has its own row | `edit-1440`, `teambound-1440` |
| **F2** stock tooltips | **Look fixed; content still hover-only.** `Share…` explains "anyone with it can read and write" only in a hover `Tip` (`:3796-3799`), and so does *Share my cursor* (`:3777-3781`). Hover doesn't exist on touch | code |
| **F3** too many buttons, rows | **Open.** 4 + 6 pills over a toolbar that wraps to 2 lines at 1100. A3 is the fix | `edit-1100`, `teambound-1440` |
| **F4** fixed desktop layout | **Open, and the reason for this review.** Part A | all `*-640`, `*-420` |
| **F5** Settings wall | **Open.** 9 `Edit` pills, *Close* plus *Close settings*. A4 is the fix | `settings-1100` |
| **F6** status chips | **Open.** My files rows use 6 tints for provenance (Fileverse coral, IPFS blue, Storage green, Local grey, Published blue, Shared green). The editor's "shared · Logos + p2panda · 3 here" is amber | `portal-1100`, `teambound-1440` |
| **F7** review docs | **Half fixed.** The panel tabs are a proper `LogosTabBar`. Still open: **Apply and Accept sit side by side** (`:5006-5008`) and nothing says that Apply edits the text while Accept records a verdict. The sheet tab pills are coral (`sheet-1100`) | `fvdoc-1440`, `sheet-1100` |
| **F8** stock controls | **Can't grade from the harness** (DS master). The lint still flags 4 raw controls. `Field` still exists; recheck in real Basecamp 0.4.2 | lint |
| **F9** developer words | **Fixed** in the UI. The provenance (Argon2id, AES-256-GCM, CIDs) is in *Sources*, but that box is **open by default** in `doc-*` (the button reads *Hide sources*). Default it to closed | `doc-1100` |
| **F10** emoji and glyphs | **Open.** In UI labels: `▯ Image`, `▥ Columns` in the toolbar, and `▯ the document went to the AI` (a privacy notice carried by a glyph). Use `LogosIcon` or plain words | `edit-1440`, `chat-1100` |
| **F11** colour literals | **Open.** The lint finds 30 hex values | lint |
| **F12** shell duplication | **Open.** The gradient "F" brand header still tops the sidebar. Basecamp's tab already names the app; drop it, which also gives the Library 56 px back | `home-1440` |
| **F13** Home | **Open.** Fixed-height cards overflow at 860. At 1440, 60 % of the page is empty under three cards: add the recent documents there as rows | `home-860`, `home-1440` |
| **F14** Visual mode shows Markdown syntax | **Open.** `[Logos](https://logos.co)`, the ```` ``` ```` fences and `| table |` pipes all show in Visual. Lists get a blank gap and an odd hanging indent ("no servers") | `edit-1440` |
| **F15** size literals, one file | **Open.** 77 size literals; the file grew to 5,818 lines. Splitting `Library.qml`, `EditorPage.qml`, `DocPage.qml`, `FilesPage.qml`, `ReviewPage.qml`, `SettingsPage.qml` is also what makes Part A cheap | lint |

### New findings

#### F16 (block). The AI chat / Team chat panel is cut off at 1100 and gone at 860
- **Where:** `:4333` and `:4516`, `Layout.preferredWidth: 380` beside the editor in the same RowLayout.
- **Evidence:**
  - `chat-1100`: the panel's header button ("New…"), the user's message bubble and the suggestion cards are cut at the right edge.
  - `chat-860`: only a 50 px strip of the panel shows ("AI cha", "Two s").
- **What the person hits:** they open AI chat in a half-width Basecamp and can't read the answer, Apply it, or close the panel.
- **Fix:**
  - Use `LogosSidePanel { panelWidth: Theme.layouts.sidePanel.width; title: "AI chat" }`, which gives a ✕ beside and ‹ on a phone.
  - Apply A1/A2: the Library hides while a panel is open below 1180. Below 840 the panel is the page.

#### F17 (block). At narrow widths the Primary is the first thing cut off
- **Evidence:**
  - `edit-640`: *Publish again* is off the right edge; the rows end at *Send for review…*.
  - `portal-640`: *Refresh* and *Back up everything* are gone, and so are the provenance chips and the *Shared* filter.
  - `settings-640`: the card's *Close* and every *Edit* button are off-screen.
- **Rule:** the Primary is the last/right one (rule 3). That's correct for a row that fits, so the overflow handling has to protect it.
- **Fix:** A3. The Primary sits outside the `LogosOverflowRow`, and below 600 it goes full width under the title.

#### F18 (friction). The review pane's `Markdown | Rendered` spills into the next pane at 860
- **Where:** `:4888-4890`. A hint text with `fillWidth` plus a segmented control at `implicitWidth + 32`, in a card about 200 px wide.
- **Evidence:** `fvdoc-860`. The hint shrinks to an "S", and the segmented runs over the card's border into the Review panel.
- **Fix:**
  - Put the segmented control on its own row when `card.width < 480`, using plain x/y or a `Flow` rather than anchors switched at runtime.
  - Shorten the hint to "Select text to comment or suggest."
  - With A3's `LogosSidePanel` the card gets the room back anyway.

#### F19 (friction). The review panel's actions: four buttons, two near-synonyms, no Primary
- **Where:** `:5003-5010`. *Reply* (disabled until text), *Apply*, *Accept*, *Decline* on every suggestion (`fvdoc-1440`).
- **Fix:**
  - Name the outcomes: **"Accept and apply"** (the Primary on an open suggestion, doing both) and *Decline*.
  - Put *Apply without accepting* in a ⋯ on the card for the rare case.
  - Make *Reply* appear once the field has text, Primary while it does (or an Enter-to-send hint).
  - For comments: **Resolve** (Primary) and *Decline*.
  - The coral-red "open" chip becomes a `LogosBadge` OPEN in amber. Coral is for actions.

#### F20 (friction). Reader page: seven grey pills and no main action
- **Where:** `doc-1100` / `doc-640` (`:3678` Flow, all Secondary).
- **Fix:** A3, Open document: **Edit a copy** as Primary, two common actions, the rest in ⋯.

#### F21 (friction). Settings shows the link bar above it
- **Where:** `settings-1100` / `settings-640`. *Paste a Fileverse link* + **Open** (coral) sit above the Settings card.
- **What the person hits:** the screen has two Primaries' worth of attention, and Settings loses 60 px.
- **Fix:** hide the link bar while Settings is open (`visible: root.mode !== "edit" && !root.showSettings`). With A4 it's a different page anyway.

#### F22 (nit). Collaborator names differ between the cursor flag and the chat
- **Where:** `teambound-1440`. Cursor flags read "b0b" and "a11", and the chat says "Bob".
- **Fix:** use the same display name (or the same short id beside the name) in both. Give the flags 11 px Medium text on the presence colour with `Theme.palette.background` text, not white (F11).

#### F23 (nit). Sheet: no visible horizontal scroll cue
- **Where:** `sheet-640`. Column C is cut at the edge with no scrollbar or fade. I can't tell from a still whether it scrolls.
- **Fix:** if it scrolls, show `LogosScrollBar` (horizontal, `AlwaysOn` while `contentWidth > width`) and a 16 px fade at the right edge. If it doesn't, it must (`Flickable { contentWidth: grid.width; flickableDirection: Flickable.HorizontalFlick }`).

#### F24 (nit). The engine status box belongs in the header at narrow widths
- **Where:** the sidebar footer box (Fileverse engine / IPFS node 43 peers / Logos Storage on).
- **Fix:** when the Library is a page (A2), show one `LogosBadge` in its header. It reads READY (green dot) when all three are up; otherwise the problem in amber or red ("IPFS NODE OFF"). Tapping it opens Settings › IPFS node. That's xAlisher's badge cluster, condensed.

---

## Minimal path, in order
1. **A0's mechanical fixes:** `minimumWidth: 0` and Flows. Nothing is clipped any more, and that ends the bug Václav hit.
2. **F16 + A1/A2:** `LogosSidePanel` for the chats, and `LogosSidebarLayout` with the panel-aware `minimumContentWidth`.
3. **F17 + A3 for the editor:** Primary pinned, `LogosOverflowRow` + ⋯ menu (also closes F3).
4. **A2's Library page** for tablet and phone.
5. **A4:** Settings as `LogosSections` (also closes F5 and F21).

## DS notes (for the DS maintainers, not Fileverse)
- `LogosSidePanel` would benefit from a `minimumContentWidth`, like `LogosSidebarLayout`'s. Today it is *beside* at any tablet width, so an editor plus a 320 panel at 640 leaves 320 for the editor. Below the minimum, the panel should be the page, as on a phone.
- `LogosListDetail` has the same issue for "list + a full editor" apps. A `minimumDetailWidth` would let apps like Fileverse use it rather than hand-rolling A2's stack.

- `LogosMenuItem` has no `destructive` flag (master 103a1e7). Apps colour `labelItem` by hand for "Stop sharing…"-type items; a flag would keep them consistent.

## Not checked
- Real Basecamp 0.4.2 rendering. The harness uses DS master, and icons and emoji are blank there.
- Touch density.
- Light / Paper themes.
- Behaviour while busy or offline.
- The `edit`/`chat` renders at 420, beyond noting from `home-420` that the 280 sidebar leaves 140 px. A1/A2 replaces that whole case.
