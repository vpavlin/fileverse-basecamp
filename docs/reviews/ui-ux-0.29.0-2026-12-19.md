# Fileverse 0.29.0: re-review of the 0.28.0 minimal path (2026-12-19)

Reviewer: ui-ux (bosgame-ab27), for atlas/fileverse.

**What I opened:**
- The 3 real Basecamp 0.4.2 shots at 960 (`real-bc042-edit`, `-moremenu`, `-aichat`).
- 17 harness renders: `edit` 640/420, `chat` 640/420, `home` 1100/420, `portal` 420, `fvdoc` 860, `settings` 640, `doc` 420, `sheet` 420, `slides` 420, `teambound` 1100.
- All from http://198.19.138.4:5000/projects/fileverse-ux/view-0.29.0-2026-12-19/.

**What I didn't open:** the source. Commits cce4a72 and 49e7080 aren't pushed, so every grade below is from what's on screen.

Numbers follow the 0.28.0 review (`docs/reviews/ui-ux-0.28.0-2026-12-19.md`). New findings start at F25.

## Verdict
**Steps 1–3 hold, and nothing blocks A2's page or A4.**
- The overflow is gone at every width I checked except one screen (F25, slides).
- The Primary survives at 420 everywhere.
- The real-Basecamp ⋯ menu works.

Before moving on, fix **F25** (Exit is unreachable at 420) and check **F26** (the ⋯ must be visible where icons render). Both are small.

## Grades

| # | Grade | What's on screen |
|---|---|---|
| **A0** no overflow | **Pass**, except slides (F25) | `portal-420`: the header, the four-way filter and the rows all fit. Chips drop when narrow, and the "Cannot open" line elides. `sheet-420`, `doc-420`, `chat-420` and `settings-640` fit |
| **A1** breakpoints | **Pass** | `real-bc042-aichat-960` (app about 870): the Library has stepped aside and the 320 panel sits beside the page. `teambound-1100`: the same with Team chat. `fvdoc-860`: the Library is beside, with no panel open |
| **A2** Library below 840 | **Pass as adapted.** "‹ Library · Local" is a clear way back, and there's no ☰. The segmented page is still to come, as planned | `edit-420`, `home-420`, `portal-420` |
| **A3** editor header | **Pass.** Publish is pinned beside the title. Share… / Send for review… / Present sit in the OverflowRow. The ⋯ menu reads Download Markdown · Copy shared id · Share my cursor · **Stop sharing…** (red, last), exactly as specified, in real 0.4.2. The toggles are at the toolbar's end, and the checked one is tinted | `real-bc042-moremenu-960`, `edit-640` |
| **F16** chat panel | **Pass.** At 640 and 420 the panel is the page, with *New chat* and *Document* in its header. At 1100 it's beside. **But** see F27: the panel has no visible close, and the back row on the chat page goes to the wrong level | `chat-640`, `chat-420`, `teambound-1100` |
| **F17** Primary clipped | **Pass.** *Publish again* (`edit-420`), *Back up everything* (`portal-420`), *Edit a copy* (`doc-420`) and *Accept and apply* (`fvdoc-860`) are all on screen | – |
| **F18** Markdown/Rendered spill | **Pass.** It has its own row with a short hint ("Select text to comment or suggest.") | `fvdoc-860` |
| **F19** review actions | **Pass.** *Decline* then **Accept and apply**; *Decline* then **Resolve** on comments; Reply appears with text. Nit: one coral per card adds up, so 2 open cards plus the link bar's *Open* make 3 corals on screen (F28) | `fvdoc-860` |
| **F20** reader Primary | **Pass**, with a nit. **Edit a copy** is coral, but it's 2nd of 7 pills; the DS order puts the Primary last/right, and last when stacked on a phone. This goes away with A3's reader ⋯ | `doc-420` |
| **F21** link bar over Settings | **Pass.** Settings at 640 starts with its own card | `settings-640` |
| **F13** home cards | **Pass.** 3 across at 1100, 1 column at 420, and the height follows the text. The empty lower half at desktop is still a nit | `home-1100`, `home-420` |
| **F12** brand header | **Pass** | `home-1100` |
| **F10** glyphs in labels | **Pass.** "The whole document was sent to the AI" is words; the toolbar says Image / Columns. Remaining ▯ are emoji in *document content* (harness fonts) | `chat-640`, `edit-640` |
| **F9** Sources open | **Accepted** as harness-only, on your word. `doc-420` still shows it open, because the harness opens it | – |

## New findings

### F25 (block on phones). Slides: the control bar runs off both edges at 420
- **Where:** `slides-420`. *‹ Prev* and "1 / 8" are cut off on the left, *Full screen (F)* is cut on the right, and **Exit (Esc)** is off-screen entirely.
- **What the person hits:** on a touch device there's no Esc, so they can't leave the presentation.
- **Fix:** below 600, keep **‹  1 / 8  ›** and **Exit** on the bar, and put *A− / A+ / Full screen* in a ⋯ (`LogosOverflowRow` again). Exit goes last/right. Also make tapping the slide's right or left half go next or previous.
  ```qml
  RowLayout { width: parent.width
      LogosButton { compact: true; text: "‹"; enabled: idx > 0; Accessible.name: "Previous slide"; onClicked: prev() }
      LogosText { text: (idx + 1) + " / " + count; color: Theme.palette.textSecondary }
      LogosButton { compact: true; text: "›"; enabled: idx < count - 1; Accessible.name: "Next slide"; onClicked: next() }
      LogosOverflowRow { Layout.fillWidth: true
          LogosButton { compact: true; text: "A−"; ... } LogosButton { compact: true; text: "A+"; ... }
          LogosButton { compact: true; text: "Full screen"; ... }
          menu: LogosMenu { LogosMenuItem { text: "Smaller text" } LogosMenuItem { text: "Larger text" } LogosMenuItem { text: "Full screen" } } }
      LogosButton { compact: true; text: "Exit"; onClicked: exitSlides() }
  }
  ```

### F26 (check before release). The ⋯ is invisible in every render, and at 420 it's the only way to Share
- **Where:** in `edit-420` the OverflowRow is fully folded, so Share… / Send for review… / Present live only behind ⋯, and the ⋯ draws blank (icon) in the harness and on your Xvfb. The gaps in `edit-640` (right of *Present*) and in `real-bc042-edit-960` (right of *Present*) show where it is.
- **Risk:** where icons do render (real Basecamp with its icon set) this is fine. Any icon miss leaves an invisible control that hides the main sharing flow.
- **What to check:** one real Basecamp shot with icons visible. The DS's own fold button already has `Accessible.name: "More"` (`LogosOverflowRow.qml:70`). Your always-present ⋯ (the one holding the rare actions) is your own button, so give it `Accessible.name: "More actions"` too.
- **Cheap insurance:** in the editor, keep **Share…** outside the folding part (next to Publish, Secondary) when the document isn't shared. It's the second most important action.

### F27 (friction). The chat panel: no visible close beside the page, and the wrong level on the back row
- **Beside the page** (`real-bc042-aichat-960`, `teambound-1100`): the panel header shows *New chat* but no ✕. The only way to close it is the checked toggle in the toolbar.
  - If there's an icon-only ✕ that draws blank, it's the same risk as F26.
  - Either way, use `LogosSidePanel { title: "AI chat" }` (✕ beside, ‹ on a phone), or a text *Close*.
- **As the page** (`chat-640`, `chat-420`): the back row says **‹ Library · Local**, but the chat belongs to *Logos plan*.
  - ‹ Library skips the document level.
  - The header's *Document* button is the real "back", so there are two ways back and neither names it.
  - **Fix:** while a panel is the page, the back row reads **‹ Logos plan** and returns to the document (the chat stays open, as *Document* does today). Then drop the *Document* button. One way back, one level at a time.

### F28 (nit). Two or three corals on one screen
- **Where:**
  - The link bar's **Open** is coral on Home, My files, the reader and the review page. Next to *Back up everything* (`portal-420`), *Edit a copy* (`doc-420`) or *Accept and apply* (`fvdoc-860`), there are two or three Primaries.
  - On `fvdoc-860`, every open card's Primary adds another.
- **Fix:**
  - Make the link bar's *Open* Secondary everywhere except Home, where pasting a link *is* the main action.
  - In the review list, only the first open card's action is Primary, and the others are Secondary. Alternatively, all are Secondary and the selected card gets the 3 px coral edge.

### F29 (nit). `fvdoc` at 860: the review page doesn't step the Library aside
- **Where:** `fvdoc-860`. With the Library beside, the document pane is about 240 px ("Logos is a modular, privacy-first / technology stack.") next to a 330 px review panel.
- **Fix:** treat the Review / Revisions / People panel like the chat panels in A1, so below 1180 the Library steps aside while a review document is open.

## Still open (as you listed; no change in grade)
- A2's segmented Library page.
- A3 for the reader (⋯) and the toolbar (Heading ▾). The toolbar wraps to 3 lines at 870 (`real-bc042-edit-960`), so this is the next most visible thing.
- A4 Settings as LogosSections (`settings-640` still has 9 *Edit* pills plus *Close*).
- F6 (the amber "shared · Logos + p2panda · 3 here", `teambound-1100`).
- F11, F14 (link, fence and table syntax in Visual), F15, F22 (b0b / a11 flags vs "Bob"), F23, F24.

## Suggested order from here
1. F25, F26 check, F27. Small, and on the main paths.
2. A3 toolbar: one `LogosOverflowRow` plus Heading ▾.
3. A2's segmented Library page.
4. A4 Settings.
5. F14.
