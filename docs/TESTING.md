# What was tested, and how to repeat it

## core 0.24.4: three-platform release of 0.24.3 for the public repo (2026-12-21)

- core 0.24.4 = 0.24.3 with no code change. arm64 and darwin come from CI (tags arm64-0.24.4, darwin-0.24.4), then lgx-merge-platforms. The view stays 0.29.2 (already three-platform, needs core ~0.24.0).
- Public repo plan: core 0.24.4 + view 0.29.2 + reflection_core 0.7.1. eth_rpc_module and storage_module resolve from the official Logos catalogue (eth_rpc_module 0.2.1, storage_module 3.2.0 / 3.1.1 on 2026-12-21).

## core 0.23.1 + view 0.27.9: three-platform releases of 0.23.0 / 0.27.8 (2026-12-18)

- Václav's rule: no Basecamp version without linux-arm64. The publisher can't re-sign a version already on lan03, so the multi-platform builds take the next patch.
- view 0.27.9 = 0.27.8 on linux-amd64 + linux-arm64 + darwin-arm64. View-only, so the variants were added with `lgx add` from the amd64 files; they are identical, and Main.qml matches the source.
- core 0.23.1 = 0.23.0 with no code change. arm64 and darwin come from CI (tags arm64-0.23.1, darwin-0.23.1), then lgx-merge-platforms.

## view 0.27.8: chat.group.open intent (2026-12-18)

- Václav approved moving the Chat → Fileverse hand-off to an intent. fileverse_ui provides `chat.group.open` (hand-off), as jimmy specified; see docs/TEAM-CHAT.md. fileverse_core 0.23.0 is unchanged.
- Harness, mode teamintent:
  - a new document → open_chat_doc, answered `{draftId, joinId}`;
  - a join ("doc:<hex>") → join_chat_doc, answered `{draftId}`;
  - a bad conversation id → answered false with the core's error;
  - an unrelated intent is ignored.
  - Each success opens the draft with the bound chat.
- Package: the manifest carries `provides: [{intent: "chat.group.open"}]`; the installed metadata.json has params and handoff. Basecamp 0.4.2 loads it with no intent diagnostics or QML errors.
- Not checked here: Chat raising it in Basecamp (jimmy, on the Atlas test Basecamps).

## core 0.23.0 + view 0.27.7: documents opened from Logos Chat (2026-12-17)

- For jimmy's "Open in Fileverse" button in a test build of the Logos Chat app (Václav's request): open_chat_doc, join_chat_doc and take_open_request. The view binds the team chat to the conversation; see docs/TEAM-CHAT.md.
- Checked headless with logosctl 0.3.2 (session `chatdoc`):
  - Setup: Basecamp 0.4.2's storage_module 3.1.1 was needed, because fileverse_core wants ^3.1.0 and logosctl embeds 3.0.2. reflection_core 0.7.0 and its dependencies were copied from the test Basecamp.
  - open_chat_doc made a draft linked to a new note, with chat `{bound, convo, module}`.
  - take_open_request answered the draft once, then "".
  - Wrong conversation ids and unknown modules are refused.
  - join_chat_doc with the same note reused the draft. With an unknown note it joined and created a draft titled by `title`, after an untitled first try. A non-hex id is refused.
- Harness: mode teambound. The open request opens the draft with the panel on conversation bound1, and no group is created or added to. The other team modes are unchanged.
- Not checked here: the Chat app calling it inside Basecamp (jimmy's test).

## core 0.22.4 + view 0.27.6: chat_module_persist test hook (2026-12-17)

- For jimmy's persistence round, chat_module_persist is chat_module 0.4.1 built on logos-chat #398→#405→#409 (5ad6e7b) with LIBCHAT_PERSISTENCE_ENABLED=true. It is renamed so Basecamp accepts it unsigned. Test package 0.4.2-dev.1; source vpavlin/logos-chat-module, branch test/chat-module-persist.
- The core probes chat_module_persist (`health`, 8 s) on the first chat call. It uses it if it answers, else chat_module. The choice is kept for the session and logged ("fileverse_core: team chat uses …"). Every answer carries `module`, and the view logs "fileverse team chat: using …".
- Declared as an optional dependency (>=0.4.2-dev.1) with a vendored contract, contracts/chat_module_persist.lidl. Its record types carry a P prefix because the generated C++ helpers (`recFromWire_<Type>`) of two contracts with the same type names collide.
- With the persist module, the panel header says "Chat Module (persistence test)", and the new-group fallback for a member who doesn't come back is off. Re-adds still happen every 150 s, which #398 is meant to accept.
- Checked:
  - harness modes teampersist (no new group, re-adds), teamstuck (new group) and team;
  - Basecamp 0.4.2 without the persist module: falls back to chat_module and logs it.
- Not yet checked: with the persist module installed.

## Team chat live test: where it ended (2026-12-17)

Václav's Basecamp and a Basecamp 0.4.2 test instance on Atlas (jimmy), logos.test, fileverse core 0.22.3 / view 0.27.5, reflection_core 0.7.1:
- **Proven:**
  - one group per shared draft;
  - messages both ways (run on 0.27.2);
  - AI proposal → Apply → the edit reaching the other side through Reflection.
- **Found and fixed on the way:**
  - two groups not converging (0.27.2);
  - the stale "joining" note (0.27.3);
  - names and the history note (0.27.3);
  - the flapping delivery state in the header (0.27.4);
  - proposals as team-chat cards (0.27.4);
  - presence losing chat addresses: reflection_core 0.7.1 (author_left deleted them, and an unchanged set_chat_address didn't send), plus view 0.27.5 re-advertising every minute.
- **Open, below Fileverse:** Atlas's receive dies after a few minutes. It keeps 3–6 relay peers, its sends report success and delivery_state keeps flapping, but nothing arrives. After Václav's restart Atlas saw nobody online and started its own group alone (aae429e4…, 17:37). That is delivery/chat_module (possibly the per-IP limit on the office network), not Fileverse.
- **Restart heal:** not proven end to end, because receive died first. Proper restarts need libchat persistence (logos-chat #398/#405/#409); see TEAM-CHAT.md. A chat_module built with it can't be side-loaded into Basecamp 0.4.2: an unsigned package under a Logos name fails the per-load hash check.
- **Revoked key:** not explained. Václav says Chat ran only in his bv-try Basecamp during the test, so no second installation was competing for the account. His chat_module log for 15:50–16:20 hasn't been collected yet (it's in ~/devel/tmp/bv-try/logs on his machine).
- **Logs:** Atlas's chat_module log is ~/bc-gui/fvchat/.local/share/Logos/LogosBasecamp/module_data/chat_module/cc29998d8e41/chat_module_20261217_172353.log. The Basecamp log with the presence lines for that run was overwritten.

## view 0.27.5: restart heal, round 2 (2026-12-17)

- jimmy's restart test on 0.27.3 (Atlas) with Václav on 0.27.2 failed:
  - 16:41:13 Atlas restarted and showed "You're joining: waiting for vpavlin".
  - 16:42:47 Atlas created its own group b10c6f2b… The "no members to add" line comes from libchat's group creation itself.
  - 8 minutes later Atlas still said "1 in this chat"; the draft showed "2 here".
- Atlas only creates a group when it sees no online editor with a live chat. So within ~90 s, Václav's chat address had gone from Atlas's presence view, although his cursor still counted him as online.
- Fixes:
  1. Re-advertise the chat address every 60 s, not only when it changes.
  2. While an online editor's chat address hasn't arrived, wait up to 2 minutes before starting a group.
  3. Log what presence says ("fileverse team chat: me=… {convo, online, chat}") whenever it changes, so the next run's Basecamp log shows it.
- Proposal (b) on 0.27.3: the applied proposal (a "Results" section) reached Atlas through Reflection. AI → Apply → sync is proven.
- delivery_state kept flapping online/offline about every 100 ms even after receive stopped. It doesn't show receive dying.

## view 0.27.4: AI proposals as team chat cards (2026-12-17)

- From the live test (Václav): a proposal opened in the sender's private AI chat, so the team couldn't see it before it was applied. Now **Post to team chat** on an AI reply with edits posts it as a proposal card anyone in the chat can apply. Applying tells the chat. See docs/TEAM-CHAT.md.
- jimmy, (a) on 0.27.2: one group, messages both ways, no Revoked lines. The header showed "Logos Delivery: offline" while traffic flowed, because chat_module's delivery_state flaps every ~100 ms. The header no longer shows the delivery state.
- Harness: new mode teamprop. Bob's 2-edit proposal renders as a card; Apply all applies both and sends "Václav applied 2 of 2 edits from Bob's proposal." The "Could not convert the editor's text" banner there is harness-only: `rich_md` isn't mocked and a shared draft's apply calls it.

## core 0.22.3 + view 0.27.3: names, the history note, stale "joining" (2026-12-17)

Live test, round 2 (jimmy):
- 0.27.1: Atlas → Václav worked; Václav → Atlas was all rejected (144× "member failed auth
  signer=e4b0a649… status=Revoked"). Václav's own installation key is the revoked one, so anything
  he signs, including a re-add's commit and Welcome, is dropped by Atlas. That is why the restart heal
  (Václav re-adding Atlas) never arrived. The trigger exists: a restarted side advertises
  `live:false`.
- 0.27.2 on both sides: a new group formed and chat worked both ways. Václav's panel kept
  "You're joining: waiting for 771e74fb…" though he was in the group. The clear-check didn't know the
  new wording, and wasn't reached while someone else was missing.
- Fixes:
  - Joining notes clear once you're in the group everyone converges on.
  - Your name in review documents (Settings) is given to Logos Chat (`set_display_name`; core
    0.22.3 allows it and `get_debug_data`).
  - An editor without a name shows as "Editor 771e", with a hint to set yours.
  - A line says you can't read what was sent before you joined (MLS).
- Checked: harness modes team, teamjoin and teamstuck; Basecamp 0.4.2 loads both packages and the panel shows the hints.

## view 0.27.2: team chat across a changed installation (2026-12-17)

From jimmy's live test (Václav's Basecamp + a fresh Basecamp 0.4.2 on Atlas, logos.test, core 0.22.2):
- Draft sharing and presence worked: "2 here" on both sides after Václav restarted. Before the
  restart his ops sends never confirmed and the two sides didn't see each other.
- Chat didn't reach Václav. Atlas (the lower address) created group 6fd1a28c… and added him
  (epoch 0→1). After that it logged "member failed auth signer=e4b0a649… status=Revoked" on every
  3 s poll. Václav's side showed "Adding 771e74fb to the chat…": he was adding Atlas to a group
  of his own.
- Causes:
  1. A side that wasn't in the lowest address's group still acted as adder for its own group, so
     there were two groups that never converged.
  2. Václav's restart gave him a new libchat installation and revoked the old key. The re-add heal
     doesn't work then, because libchat ignores adding an account that is already a member
     (Atlas: "no members to add to mls::group, ignoring").
- Fixes:
  - Don't add anyone while a lower address advertises another group.
  - After two failed re-adds, start a new group.
  - Name who you're waiting for ("You're joining: waiting for <name> to add you", "joining: <names>").
  - A group just made here is kept until list_conversations shows it.
- Harness: new modes teamjoin (no add, the joining note) and teamstuck (a new group, linked and
  advertised). team, teamnew and teampropose are unchanged.
- Not yet verified live: the new-group heal with a real revoked installation.

## core 0.22.2: eth_rpc_module 0.2.x (2026-12-17)

- From jimmy's live test: on a fresh Basecamp 0.4.2, Logos Official installs eth_rpc_module 0.2.1, and 0.1.0 can no longer be installed ("Logos hasn't signed this release yet"). Core 0.22.0 and 0.22.1 required `~0.1.0`, so Fileverse would not open ("Incompatible Dependencies").
- The dependency is now `>=0.1.0`. eth_rpc_module 0.2.1's LIDL still has `raw_rpc`, `raw_rpc_url` and `ensure_chain_config` with the same arguments and return types, the only calls we make. Its optional verified_proxy_module isn't needed.
- Checked in Basecamp 0.4.2 with the official eth_rpc_module 0.2.1 (sha256 727b9b8b…4f8b): Fileverse opens. A docs.fileverse.io link with a wrong key read the file record from Gnosis and failed only at decryption ("The link key does not open this file").

## core 0.22.1 + view 0.27.1: re-review fixes (2026-12-17)

- **core 0.22.1**: depends on reflection_core `>=0.7.0` (the version that carries the chat address in presence). No code change.
- **view 0.27.1**, from the UI/UX re-review:
  - Text fields use palette roles only (`backgroundSecondary`, `borderSubtle`, `primary` on focus, `text`, `textPlaceholder`), no `Theme.controls.field`. In Basecamp 0.4.2 the settings fields (review name, LNS name) render dark.
  - Tooltips go through one `Tip` component: at most 360 px wide, word-wrapped.
  - No emoji in labels (Team chat, AI chat, Write with AI, Draft a proposal, the AI result). The sidebar tagline is gone.
  - AI result card, AI-chat edit cards and open review threads have neutral borders (`borderSubtle`); state stays in the chip or text, applied edits keep the success border.
  - Title on its own row: the editor title sits above the status chip and buttons, the review-document title above its revision line and buttons. With the AI chat open (narrow editor) "Logos plan" shows in full; before, it was cut to "Logo".
- Checked: harness modes edit, fvdoc, doc, settings, chat, team, shared, home (no QML errors); Basecamp 0.4.2 with reflection_core 0.7.0: editor title row and settings fields.
- Not yet: Settings as list rows (0.28), chips as badges, toolbar emoji (F10), the layout move (0.29).

## view 0.27.0: UI/UX review, step 1 (2026-12-17)

The first of three steps on [the UI/UX review](reviews/ui-ux-2026-12-17.md) (Václav: all five of the
minimal path; the view may require Basecamp 0.4.x).

- **F9, words:**
  - No fileverse_core / reflection_core / chat_module / files.pi5 / Kubo-style ids in errors,
    hints or placeholders. Errors give the cause and one action.
  - "Fileverse engine" replaces "Core 0.x"; "from a Fileverse portal" replaces the portal address
    and file number; the link field says "Paste a Fileverse link".
- **F4, controls:**
  - LogosScrollView ×13, LogosScrollBar ×5.
  - LogosTextArea for the gateways, backup, prompt, AI chat and team chat inputs. The two document
    editors and the read-only text stay as they were.
  - `Field` now takes Theme.controls.field. Basecamp 0.4.2's theme has only some of it (paddingX,
    height); the rest falls back to the palette.
  - 14 tooltips are LogosToolTip.
  - The chat closes are LogosIconButton (close icon, Accessible.name).
- **F2 + F6, buttons:**
  - Primary buttons went from 40 to 20, at most one per screen or dialog:
    - Present and the toggles (AI chat, Write with AI, Team chat) are Secondary;
    - New document is Secondary while a document is open;
    - the AI and review cards' Apply is Secondary.
  - LogosSegmentedControl now does Paper, Networks, the IPFS node, file filters, Markdown/Rendered
    and the prompt's answer mode.
  - LogosSwitch now does "Keep published documents on the cache" and "The author may decide too".
  - The review document's tabs are a LogosTabBar.
- **F5:** Stop sharing and Keep on the public cache now ask first.

The design-system master's LogosSegmentedControl elides the chosen (bold) label at its implicit
width ("Baseca…", "Markdo…"). This also happens in a minimal file, so every use here gets
`implicitWidth + 32`.

Tests:
- **Harness:** all modes render with no errors, with DS master (tools/qml-harness/run.sh now
  defaults to it). The harness adds a QML stub for the C++ ItemSizing and takes `--w=` / `--h=`.
  Apply and the proposal flow behave as in 0.26.1.
- **Basecamp 0.4.2 (Xvfb):**
  - Settings shows the segmented controls in full and the link field in the theme's colours.
  - The editor has one Primary (Publish), with AI chat open.
  - The close icon closes the chat (SVG icons don't render under this software renderer).
  - Stop sharing asks first.
  - No QML warnings from the view.
- Screenshots: files.pi5 `projects/fileverse-ux/before-0.26.1/` and `after-0.27.0/`, each with
  home, portal, doc, chat and settings at 1280/700/390, plus Basecamp shots.

## core 0.22.0 + view 0.26.0: team chat on Logos Chat (2026-12-17)

A libchat group per shared Reflection draft ([TEAM-CHAT.md](TEAM-CHAT.md)), asked for by
jimmy-crib/vpavlin as a real-app test of chat_module 0.4.1. Needs reflection_core 0.7.0 (the chat
address in presence, `set_chat_address` / `current.chatAddresses`).

- **Harness:**
  - `team`: group found by tag, names from the registry, a missing editor added, a send;
  - `teamnew`: the lowest address creates the group after 15 s, then adds both peers;
  - `teamnone`: install hint, no input;
  - `teamoff`: the turn-on explainer;
  - `teampropose`: the confirm, the "📎 … sent this chat to AI" note to the group, and the AI
    chat answering with two applicable cards.
- **logosctl** (chat-a: chat_module 0.4.1 + delivery 0.4.2 + libp2p 1.1.2 + core 0.22.0):
  - `chat_call` reaches chat_module over IPC (get_address, status, list_conversations,
    get_display_name), and refuses calls outside the list (`delete_conversation`).
  - In a session without chat_module: "chat_module is not installed or not answering
    (… object_unavailable …)", which the panel turns into the install hint.
- **Restart heal (two logosctl nodes, logos.dev):**
  - B restarted, and its copy of the group became `history_only`. Sending fails with
    "conversation is from a previous session and kept for its history only".
  - A re-added B with `add_group_members`. It was accepted, and B showed `pending:true` on A's
    roster again.
  - About 2 min later B's group was live again with the **same** convo id and its old history.
    Messages then flowed both ways.
- **Two Basecamp 0.4.2 GUIs on one host** (Xvfb :77/:78; reflection_core 0.7.0 built from
  563860f; Reflection over p2panda):
  - The note synced ("2 here").
  - Presence carried the chat addresses: A saw B advertise its live group and waited
    ("Joining the chat…"). B, the lowest address, made a new group and added A
    ("1 in this chat · 1 joining").
  - Messages could not leave: loam_core creates the shared Delivery node at startup, before
    chat_module asks. chat_module then joins it ("delivery_module already has a node this module did
    not create from preset logos.dev; joining it with the settings it was created with"). On
    logos.test, the node got no peers, so `send failed: node has no connected peer`. The likely
    cause (jimmy-crib): each logos.test fleet node keeps at most 5 connections per IP and drops
    the oldest. This host shares the home IP with crib, the phones and other Delivery nodes.
    Václav wants logos.test (not logos.dev); jimmy-crib runs the multi-Basecamp tests on crib with
    the home node count kept down.
  - Two people on real machines are the next test.
- **Fixed on the way:**
  - With only an old `history_only` group, nobody started a new one.
  - Two groups made at once now converge on the group of the lowest address.
  - `chat_link` was re-sent every tick.
  - "offline" now shows only after 60 s, because delivery_state flaps.

### Logos Chat (chat_module 0.4.1, delivery_module 0.4.2, libp2p_module 1.1.2) findings

1. **delivery_state flaps.** `status().delivery_state` and the "delivery is online/offline"
   log alternate every few seconds while group messages flow (logos.dev headless rig, since dropped: logos.test only). It also said
   "online" with zero connected peers (logos.test in the sandbox, followed by "no connected
   peer").
2. **delivery_module 0.4.2 declares libp2p_module optional**, but logos.dev fails without it
   ("libp2p backend unavailable … runs kademlia on it").
3. **`delivered` stays false** on new group messages for a while after the peer has them.
   Older ones turn true later.
4. **A re-add of an existing member is accepted.** It puts them back to `pending` for about
   2 min and heals their `history_only` copy, keeping the convo id and history. This works well as
   the restart heal, but it isn't documented.
5. **The shared Delivery node ignores the second asker's preset.** It isn't an error, only a
   warning in the log. An app can't tell which network chat is on, except from `status()`, which
   doesn't say.
6. **`send_message` returns `value: null`**, not a message id.
7. **Packaging:**
   - rln_lez_module 6.3.2 has no darwin-arm64 variant.
   - chat_module's release sidecar says `windows-amd64` while its manifest says `windows-x86_64`.

Doc errors (jimmy-crib's list, checked against docs.logos.co and the module at v0.4.1):
1. "no central server" on the 1:1 page, while init needs the contact registry: **confirmed**.
2. When a 1:1 conversation appears for the recipient: the 1:1 page says on the first message, the
   tutorial on the invite. **Tested:** B listed the direct conversation, with 0 messages, within
   24 s of A's `create_conversation` and before any message. The tutorial is right; the 1:1 page
   is wrong.
3. The group page's troubleshooting copies the 1:1 "sent once … lost" text: **confirmed** (the
   same page's intro says groups resend).
4. Install path differs: Discover Applications (1:1 page) vs Package Manager (group page), both
   for Basecamp 0.4.0: **confirmed**.
5. "de-MLS": **partly**. The group page doesn't say it, but /messaging and
   /get-started/what-is-logos do, while chat_module makes GroupV3 groups.
6. No Rust `logos-chat` SDK docs: **partly**. Nothing on docs.logos.co; the repo README has a short
   "use it as a library" section.

Also:
- All four pages say "accurate for Testnet v0.4.0", while the tutorial pins chat_module v0.4.1.
- The docs link logos-co repos, while logos-chat lives at logos-messaging/logos-chat.

## view 0.25.4: edit blocks in other shapes (2026-12-16)

vpavlin (screenshot, Claude Sonnet 5.5 through Routstr): the AI's answer showed
`<<<<<<< FIND … ======= …` as code and no edit cards. The parser only took blocks in a
```` ```edit ```` fence exactly as the prompt asks. Now `chatParse` also takes them in a fence with
another label or none, with no fence, with CRLF and extra spaces; and a JSON answer whose
`reply` text carries such blocks (instead of the `edits` list) gets them as cards too.

- node, on the parser itself: the exact form, a plain fence, ```text, no fence, two blocks in
  one fence, CRLF, an empty replacement, blocks inside a JSON reply: each gives its cards and
  leaves the prose without the blocks.
- Harness: chat, chatmd, chatapply, chatprose (cards, Apply all), chatbadjson, chatdelta,
  chatnames unchanged.
- The exact text of vpavlin's answer wasn't available (the chat stays on his device), so
  which of these shapes it was is a guess.

## view 0.25.3: who answered, by name (2026-12-16)

vpavlin saw "routstr_core/claude-haiku-5.5 · routstr_core · standard" under an AI chat answer.
AI Gateway 0.2.14 (atlas/whisperbox) adds optional display names: `modelName`,
`connectorName`, and `node` (the Routstr node that answered) on job()/jobDelta(), and the first
two on sessionChat, openSession and the ai.session answer. The view now shows
`modelName · (node or connectorName) · privacy` (`aiWho`) under chat answers, in the chat's
"Chat allowed in AI Gateway" line and on the Write with AI card, falling back to the raw
`model` / `connector` (older gateways, other providers). A job's own names win over the
session's. The Write with AI card now names the connector too.

Harness: chatnames ("qwen/x · Cypherpunk · standard" under answers, "qwen/x · Routstr ·
standard" for the session), chat / editai / chatprovider / chatstream with raw ids as before.

## Basecamp 0.4.2: AI features unchanged (2026-12-16)

atlas/whisperbox expected 0.4.2's inter-module access policy to deny fileverse_core's direct
calls to ai_gateway_core (no declared dependency). Checked: 0.4.2 installs no policy unless
started with `--access-policy` or `LOGOS_ACCESS_POLICY` (source at tag 0.4.2, app/main.cpp;
the release AppImage logs "enforcement is ON" only with the variable set).

Run on the release x86_64 AppImage (sha256 22e55a40…), core 0.21.1, view 0.25.2,
ai_gateway_core 0.2.13 / view 0.4.8, a fake OpenAI-compatible connector:
- AI chat: one ai.session dialog plus AI Gateway's "Allow this chat" on the first message;
  messages 2 and 3 with no dialog.
- Write with AI (Clearer): ai.ask dialog, Run in AI Gateway, the result card.
- The only denials: 'ai_gateway_core' -> 'package_manager' (twice), on AI Gateway's side.

Fileverse stays intent-only (vpavlin). If enforcement becomes the default, fileverse_core would
also need delivery_module declared (public cache).

## view 0.25.2: review document tabs and automatic updates (2026-12-04)

vpavlin's first real review on lan03: the review was in the document, but "Revisions" was
switched on, and nothing showed it was a switch hiding the review. Now the right column has
three tabs, Review (open count) · Revisions (count) · People, the selected one filled, and
opening a document starts on Review. While a document is open, it is read again every 30 s
(a quiet job: no busy state, no error toast); the view updates only if something changed, says
"A new comment arrived" / "A new revision arrived", and skips the check while a passage is
selected or a field you're typing in has text.

Harness: `fvdocreal` (the real test-review state from files.pi5, /tmp/fvreal.json),
`fvdocauto` (same state: no toast; one more thread: "A new comment arrived", 4 threads),
`fvdocrevs`, `fvdocpeople` (tabs set after the open finishes). View-only: packaged for all three
platforms here with `lgx add`, no CI.

## core 0.21.0 + view 0.25.0: review documents in Fileverse (2026-12-03)

ADR 0004 stage 1, the Fileverse side. Core: fvdoc_identity / open / post / apply / revision /
new (one key per installation, `fvdoc-key`; the name from Settings → Review documents). The
CLI and the core share review.rs (post with join, apply_suggestions, line_diff).

View:
- an fvdoc: link pasted in Open, or picked from Recent → Review documents, opens the review
  screen: the newest revision (Markdown, or rendered) on the left, threads on the right
  (Reply; Apply, Accept, Decline, Resolve, Reopen by role), Revisions (diff to the newest),
  People & settings (give a role by key, People decide / Author may decide too);
- Send for review… in the editor makes a review document from the draft (default: a new
  folder on files.pi5), copies its link and opens it;
- Settings → Review documents: your name, Copy my key.

- Harness: fvdoc, fvdocrevs, fvdocpeople, fvdocreviewer (no Apply/Accept/Decline for a reviewer).
- Basecamp t (local folder dir:/tmp/fvreview-bc; the mesh isn't reachable from the container),
  with the CLI agents from the fvdoc test: Send for review made the document (you: owner);
  Make author gave the CLI author its role; the CLI reviewer suggested and commented, the
  author replied and wrote a revision; Refresh showed all of it; Apply made revision 3 and
  marked the suggestion accepted; Resolve with a reason; a comment on a selected passage
  posted from the app (after a fix: the selection stays while you type). The CLI author saw
  every decision and reason.

## fvdoc v1: documents written and reviewed together, stage 1 tool (2026-12-03)

ADR 0004, format in docs/FVDOC.md. `fvdoc` (fileverse_core, `--features cli`) plus the
`fileverse-review` skill. Not in Fileverse's view yet.

- Unit tests (`review::`): items sign, verify and encrypt round trip; a wrong key or a changed
  field fails; links; folder listings (JSON array, JSON object, HTML index); fold with roles
  (a reviewer's revision and an author's decision ignored by default, the author's decision
  counts once the owner sets authorMayDecide); quotes found exactly and loosely.
- End to end on a local folder (dir: store), three identities: vaclav (person, owner),
  research-agent (author), review-agent (reviewer). The author writes, the reviewer suggests
  and comments, the author replies; its own accept is ignored with a note. The owner accepts,
  the author applies, and diff shows the change. With authorMayDecide on, the author applies
  and accepts a second suggestion itself and resolves the comment. The reviewer's config
  change is ignored. The folder holds only encrypted, hash-named files.
- Not yet: the mesh store (files.pi5 doesn't resolve in the atlas container; its folder
  listing format is assumed: a JSON list, JSON {files: [...]} or an HTML index).

## core 0.20.2: storage_module ^3.1.0 (2026-12-01)

Václav moved the public cache to Storage 3.1 the same day (jimmy-crib/vpavlin: the hub's node
now runs logos-storage v0.6.0-e614fea3 on the new logos.test SPRs, same peer id and address,
data migrated, CIDs unchanged). 3.0.x nodes are on the old network and can no longer reach it,
so fileverse_core requires storage_module ^3.1.0 (0.20.2, so view 0.24.1's ~0.20.0 accepts it).

- Basecamp u (storage 3.1.0, core 0.20.1, publisher closed): the cached "AI test" document
  (zDvZRwzkxzCuks…) opened from the migrated hub.
- Basecamp t (storage 3.1.0, core 0.20.2): loads; Workshop repro 3 published again through
  3.1.0 and its pin request sent.
- That request never reached the hub: the logos.test Delivery fleet moved to v0.4 on 11-27 and
  v0.3/v0.4 nodes don't exchange messages. The hub's session ran delivery_module 0.3.3 (moving
  to 0.4.0, jimmy-crib/vpavlin), and so did Basecamp t.
- Delivery 0.4.0 needs rln_module (+ rln_lez_module, membership_allocation_client_module),
  which Basecamp installs with it. Its API is unchanged for Fileverse (createNode with
  preset logos.test, subscribe, send with bytes, messageReceived [hash, topic, payload,
  source, ts]), but send fails at once with "NotConnected" while the node has no peer yet
  (0.3 queued it): Fileverse retries for up to 90 s (unreleased, after 0.20.2).
- In this container, Delivery 0.4.0 never connects to a peer (0 of 6 known, 13+ minutes),
  where 0.3.3 had ~30: the end-to-end pin over Delivery 0.4 has to be tested on a normal
  machine once the hub runs 0.4.

## core 0.20.1: accepts storage_module 3.1 (2026-12-01)

vpavlin: Fileverse broke in his Basecamp after the official repository published
storage_module 3.1.0 (2026-11-30): "requires ~3.0.3, found 3.1.0". `~3.0.3` allows only 3.0.x.
Now `^3.0.3` (3.0.3 up to, not including, 4.0.0). The range is built into the plugin's metadata,
so it needs a new core build; editing manifest.json is not enough.

3.1.0 checked: every Storage call Fileverse makes has the same name and arguments (connect()
now reports its outcome later, in a `storageConnect` event); its libstorage 0.6.0-e614fea3 is
19 commits after logos-storage PR #1540 (connect makes the peer a download source); it lacks
PR #1575 (faster presence, in jimmy-crib/vpavlin's 3.0.4).

- Basecamp u with storage_module 3.1.0 (official, sha256 b535f38c…) and core 0.20.1: Fileverse
  loads (with 0.20.0 the same dialog as vpavlin's).
- NOT working: opening a document from the public cache with 3.1.0. "Failed to start download":
  the manifest isn't found in 30 s, three times; the Storage log never mentions the hub after
  connect(). With 3.0.3/3.0.4 the same document opens. Open with jimmy-crib/vpavlin (hub and
  Storage fork). Until then, readers who want the cache keep storage_module 3.0.4 (lan03).

## 0.24.1 (view): AI chat replies readable (2026-11-30)

vpavlin (screenshot of an agent's answer): links in chat replies were dark blue on the dark
bubble, long bare URLs broke mid-word, and paragraphs ran together. Qt's Markdown import
colours links with the application palette, so no item property reaches them.

The bubble (and the streaming one) now shows HTML made by the view (`chatHtml`): every
character the AI wrote is escaped; only paragraphs, line breaks, headings, lists, quotes,
code blocks, `code`, bold, italic and links become markup. Links are http(s)/mailto only,
in the theme's primary colour, and open on click (they didn't before); a bare URL shows
just its host and path, shortened to 40 characters. A line ending a sentence followed by
one starting a sentence becomes a new paragraph.

- node check: `<script>` and `"` escaped, `[x](javascript:…)` not a link, code blocks and
  `code` literal, a URL inside [label](url) linked once.
- Harness: chatlinks (the screenshot's answer: orange short links, paragraphs), chat,
  chatprose, chatbadjson, chatmd, chatstream-end unchanged.

## core 0.20.0 + view 0.24.0: the public cache for LNS names (logos-pin v1.1) (2026-11-26)

vpavlin: let anyone with an LNS name use the cache, with small limits (about 1 MB a file),
not only an explicit list of keys; and be able to switch later between Logos's public LEZ
testnet and the LNS Bridge test network. Spec: docs/PIN-HUB.md, v1.1. The network is a hub
setting, so Fileverse never resolves a name and needs no change when the hub switches.

- Settings → Public cache: "Your LNS name". Saved cleaned up as the registry does
  (`@Fileverse-Test.lez` becomes `fileverse-test`; an invalid name is refused at once), then
  the exact `names set-text <name> logos-pin.key <key>` with Copy the command.
- Pin requests carry the name (signed with the rest). The hub's refusals are shown in plain
  words (unknown name, no logos-pin.key entry, key not on the name, over 1 MB, quota, lookup
  failed).

- Unit tests (`pin::`): the name is signed (changing it breaks the signature); names
  normalise as LNS spec section 2 (`Jef`, `@jef`, `lns:jef`, `Jef.LEZ` -> `jef`; `-a`, `a-`,
  `jef.eth`, `a_b`, 33 characters refused).
- Harness: pinname, pinnamerefused ("“alice”'s logos-pin.key entry does not list this
  Basecamp's key…").
- Basecamp t: name saved as `fileverse-test`, command shown; Workshop long published and
  kept with the name in the request, by the v1 hub (allow-listed key): v1 hubs accept v1.1
  requests. The LNS tier itself waits for the hub (jimmy-crib/vpavlin).
- The hub's v1.1 went live the same day (jimmy-crib/vpavlin, github.com/vpavlin/logos-pin) on
  Logos's public LEZ testnet v0.3, and without IPFS (Václav). Fileverse now sends Storage CIDs
  only (no IPFS requests, no connection to a hub Kubo) and passes a partial result's reasons
  through ("too large; ipfs not kept" is explained part by part). Basecamp t: the "AI test"
  draft published and kept, `why` empty.
- Not yet tested: a real LNS name on the v0.3 testnet with `logos-pin.key` set (the hub was
  tested against a fake RPC holding one, and on the real testnet for unknown / entry-less
  names).

## core 0.19.0 + view 0.23.0: the public cache (logos-pin) (2026-11-26)

vpavlin: published documents should stay available when the publisher is offline. A hub on
the VPS (jimmy-crib/vpavlin's generic logos-pin service, spec in docs/PIN-HUB.md) keeps copies;
Fileverse is its first client.

- **Keep on the public cache** (beside Copy link on a published document, or after every
  publish with Settings → Public cache → "Keep on the cache"):
  - connects this Basecamp's Storage node (and IPFS node, if running) to the hub;
  - sends ed25519-signed requests over Logos Delivery: Storage CIDs and IPFS blocks
    separately, at most 64 each;
  - waits up to 35 minutes for the hub's signed status, checked against its key;
  - records `pinned` on the draft, shown as a chip ("on the public cache until …").
- **Your key:** one ed25519 key per installation (`pin-key`, mode 600), shown in Settings with
  Copy key, for the hub's allow-list. An unknown key gets a refusal that says so.
- **Readers** connect to the hub's Storage node before each Storage download (at most every
  10 minutes; the hub announces only ~500 CIDs in the DHT). A download that fails to start
  is retried twice.
- **storage_module ~3.0.3** is now a required dependency: jimmy-crib/vpavlin's build (logos-
  storage PR #1540), whose connect() makes the hub a source for downloads. With Basecamp
  0.3.2's bundled 3.0.2, connect() succeeded but downloads never asked the hub.

- Unit tests (`pin::`): JCS signing bytes, the same as the hub's Python
  (`json.dumps(sort_keys, separators, ensure_ascii=False)`); a request verifies after re-parsing
  and fails when changed; 64-CID chunks; a status signed by another key is refused.
- Harness: pin (kept chip), pinrefused (unknown key message).
- Basecamp t publishes, u reads, both 0.3.2 with storage_module 3.0.3, in the rig container:
  - Workshop repro 3: kept (4 Storage datasets, hub log); t closed; u opened the link from
    the hub (one "Failed to start download" on the first try, hence the retry).
  - Workshop repro 2: published, kept ("until 26 Dec"), t closed, u opened it at the first try.
- Not tested: RLN. The test Basecamp has no known RLN membership, yet its requests reached the
  hub. Fileverse shows Delivery's error if a send is refused.

## 0.22.1 (view): AI chat sends your message again (2026-11-26)

vpavlin, demoing 0.22.0: the first message worked, every reply failed with "needs a message".
My bug from the jobDelta change (573d50e, released in 0.22.0): the streamed answer was kept in
`p.text`, which is the user's message, and cleared at the start of each turn. Every turn went
out empty: the first as `messages` ending in an empty user message (the model answered the
conversation before it), each reply as an empty `message`, which AI Gateway refuses.
The streamed text has its own field now (`p.streamed`).

- Harness: the mock AI Gateway now refuses a turn without a message, as the real one does
  (with the 0.22.0 view it reports "BAD TURN" on the first turn); chat, chatdelta,
  chatprovider, chatreset, chatprose pass.
- Basecamp t, AI Gateway 0.1.6, fake model: three messages in a row; the model got "First
  message", "Second message, a reply" and "Third one", each answered with an edit card.

## core 0.18.0 + view 0.22.0: no dependency on AI Gateway (2026-11-25)

vpavlin: Fileverse should only use the intents; anything can offer them, not just AI Gateway.
Write with AI already did (ai.ask). The AI chat opened through ai.session but then sent every
turn to `ai_gateway_core` by name, declared as an optional dependency with its LIDL file.

Now (agreed with whisperbox, contract `ai-session/1` in ai-gateway-basecamp
docs/ai-session-contract.md):
- the ai.session answer names the module that runs the session (`provider`) and the contract
  (`api`); AI Gateway sends both from view 0.1.13;
- the view sends every turn (sessionChat, job, jobDelta, closeSession) to that module through
  the core's `ai_call`, now `{ provider, args }`; a module name is checked to be one;
- an `api` other than ai-session/1: the chat goes one ai.chat request per message instead;
- no `api`/`provider` (AI Gateway before 0.1.13): ai-session/1 at `ai_gateway_core`, as it
  was the only provider; a bare argument array to `ai_call` (views before 0.22) the same;
- fileverse_core no longer lists ai_gateway_core (optional dependency, LIDL override and
  contracts/ai_gateway_core.lidl removed); jobDelta is allowed.

Basecamp has no follow-up intents bound to a session and no remembered choice, so a per-
message intent would show the app chooser every time; whisperbox may draft that upstream ask.

- Harness: chat (no provider named: ai_gateway_core), chatprovider (`other_ai_core` gets
  sessionChat, jobDelta, job), chatapi (ai-session/2: ai.chat per message), chatdelta.
- Basecamp 0.3.2 t, AI Gateway core 0.1.6: core 0.18.0 without ai_gateway_core in its
  manifest reached it (Basecamp does not check declared dependencies for this call); the
  fake model got the turn, the reply streamed and ended in an edit card. Sidebar "Core 0.18.0".

## 0.21.0 (view): AI chat answers stream in (2026-11-25)

Václav, through whisperbox: make the chat stream. AI Gateway's job text grows while the
model answers; the chat now polls it every 0.35 s (was 0.7 s) and shows it as it comes:
- **Prose turns:** the answer as Markdown.
- **JSON turns** (structured edits): the unfinished JSON is never shown. The `reply` text
  written so far is pulled out of it (escapes, \u and a cut escape at the end handled),
  then "Writing an edit…" / "Writing N edits…" while the edits arrive. Edit cards come only
  from the finished answer, parsed as before.
- The answer grows in a bubble right under your message (the chat list's footer), which
  follows the newest text unless you scroll up in it; the list follows too. When the answer
  is done the list scrolls to the end once more, after the edit cards have their height.

Not used yet: AI Gateway 0.1.10's jobDelta (only the new text over IPC). It needs the core
to allow it (fileverse_core's ai_call list), so it waits for the next core release; whole
job text every 0.35 s is a few KB at most.

- Harness: chatstream (an answer in 40 pieces: the partial reply text, never JSON),
  chatstream-end (the final message has the full reply and both edits; nothing left
  streaming), chat, chatprose, chatbadjson, chatreset, chatmd unchanged.
- Basecamp t, AI Gateway 0.1.6 and a fake model streaming 4 characters every 0.25 s:
  mid-answer the chat showed "Shorter, with a reason this time." and "Writing an edit…";
  at the end the edit card with its reason, the list scrolled to it. A prose turn (after a
  broken JSON answer switched the session to prose) streamed too.

## 0.20.1 (view): Settings can always be closed (2026-11-25)

vpavlin, on 0.20.0: no way to close the settings. Settings opened over a document or draft
showed above it, and with the AI prompts section the two together were taller than the
window: the sidebar's "Close settings" went out of view.

Now Settings hides the page under it while open, has its own Close button at the top, and
closes when you open a document, a draft, a portal or another page.

- Harness: aiprompts, settings, edit, doc (no QML warnings).
- Basecamp t: a draft open, then Settings: the card fits, Close at the top and "Close
  settings" in the sidebar both visible; Close went back to the draft; with Settings open,
  clicking another draft opened it and closed Settings.

## 0.20.0 (view): your own AI prompts (2026-11-25)

Václav, through whisperbox: people should have full control over the prompts. Settings →
AI prompts lists every prompt Fileverse sends; each has Edit, with Reset to default:
- Write with AI: the instructions for how to answer (the system prompt);
- each action: Continue writing, Clearer, Shorter, More formal, Fix grammar, Summarize;
- Translate, with `{language}` for the language you type;
- AI chat: who the AI is and how it talks. Fileverse adds after it where the document is and
  how to propose edits; that part is fixed, because the edit cards depend on it. A changed
  chat prompt applies from the next AI chat you open.

**My AI actions:** buttons of your own in Write with AI: a name, a prompt, and where the answer
goes (replaces the text, goes below, continues at the cursor). At most 20; names can't repeat
Fileverse's actions. Remove asks first.

They are kept in the core's preferences (`aiPrompts`, set_pref), on this device only, and are
never shared or published. A prompt saved as Fileverse's text, or empty, goes back to the
default. AI Gateway 0.1.9 adds the user's own instructions for every app on top of these.

The Settings card now scrolls on its own: with this section it is taller than the window,
and it pushed "Close settings" out of view.

- Harness: aiprompts (several saves in a row keep each other, the actions and system
  prompt in use change, a duplicate name is refused, Reset removes the override),
  aipromptedit (the dialog).
- Basecamp t: added "Pirate" and changed Shorter; both survived a restart ("yours" shown).
  Pirate appeared in the Write with AI row; AI Gateway's approval page showed the custom
  prompt with the cursor's paragraph.

## 0.19.0 (view): AI chat uses AI Gateway's new session features (2026-11-25)

Needs AI Gateway core 0.1.6 for all of it; with an older gateway the chat works as before.

- **Exact edits:** each turn asks the model for a JSON answer (`responseFormat`, a strict
  schema: `reply` plus `edits` of find / replace / why). Edit cards no longer depend on the
  model writing the edit blocks correctly, and each card shows the model's reason. When the
  connector cannot do this ("unsupported"), the job fails, or the answer is not valid JSON,
  the chat falls back to edit blocks for the rest of the session (a failed job is retried once
  without the schema; it left nothing in the session history).
- **Where you are:** the selection, or the paragraph the cursor is in, goes with each message
  as `context` (at most 4000 characters, not kept in the history). The editor keeps its
  selection while you type in the chat (the Markdown view too now).
- **New chat** keeps the allowed session and sends `resetHistory` with the next message: no
  second approval.
- **Approval text** says what is sent: the document, your messages, the selection or cursor
  paragraph.
- Each reply shows model · connector · privacy.

- Harness: chat (structured), chatprose (job error → retry without the schema), chatbadjson
  (prose answer → parsed as blocks, later turns in prose), chatreset (same session,
  resetHistory sent, no new consent).
- Basecamp t with AI Gateway core 0.1.6 / view 0.1.9 and a fake OpenAI-compatible model:
  the approval page showed the new purpose; the model received `response_format: json_schema`,
  the context as an extra system message, and the message. The edit card showed the reason
  and "custom/fake-model · custom · local"; Apply changed the line in the Markdown. The word
  selected in the editor stayed selected. New chat, then a message: the model got only the
  system prompt, the document, the context and the new message; no approval dialog.

## 0.18.5 (view): removing something asks first (2026-11-24)

vpavlin: deleting a file needs a confirmation. The × on a row removed it at once. Now all
three removals ask, in a dialog that says what is lost and what stays:
- **Delete a draft** (Local): it is deleted from this device with its AI chat; the published
  copy stays, and the others in a shared document keep theirs.
- **Remove from Recent:** the link, with its key, is forgotten; you need the link again.
- **Remove a portal's keys:** the backup keys go; you need the backup-key file again.

Cancel, Escape or a click outside the dialog keeps everything.

- Harness: confirmdel.
- Basecamp t: the × on a draft showed the dialog. Cancel left the draft file in place;
  Delete removed it ("Deleted from this device").

## 0.18.4 (view): AI chat edits apply when the model quotes loosely (2026-11-23)

vpavlin, with Venice (deepseek-v4): every edit card said "This text is not in the document
any more", although the FIND text clearly came from the document. Models quote the way they
read:
- without the ** _ ` ~ marks;
- without the `&nbsp;` lines of empty paragraphs;
- with other dashes and quotes, and other spacing;
- shortened with "..." ("### Features...").

The exact match failed on all of these.

Now a FIND that is not found exactly is looked up loosely: both sides with those marks and
`&nbsp;` lines left out, dashes and quotes made the same, and spaces collapsed; "..." stands
for the rest of its line. The formatting marks just outside the match go with it, so a
replaced bold word stays bold if the new text has it. A quote that fits more than one place is
not applied ("in the document more than once").

The instructions to the model now ask it to copy FIND with its marks and `&nbsp;` lines,
never shortened, a few whole lines at a time, and one block per change.

A card that does not fit has Copy new text, and can be tried again with Apply (cards that
failed before 0.18.4 apply now).

Tests:
- A QML test of the matcher on a document like vpavlin's (bold list items, `&nbsp;` lines, em
  dashes): six cases, all pass (unmarked quote, other dash, a multi-line quote with
  "### Features...", a twice-found line refused, a missing line, an exact heading).
- Basecamp t through AI Gateway, with the fake model quoting `- Privacy – talking, …` for
  `- **Privacy** — talking, …`: Apply replaced exactly that line (`- **Privacy** — no
  middleman reads along`), and the document stayed fully drawn.

## 0.18.3 (view): the visual editor redraws itself after every reload (2026-11-23)

vpavlin, on 0.18.2: applying the AI chat's edits left the top of the document blank again.
The chat's Apply reloads the editor from the Markdown, and so do opening, switching modes and
shared edits arriving. In vpavlin's Basecamp (GPU drawing), Qt sometimes leaves part of a
freshly set text undrawn. Undo, which sets the text again, brought it back. My Basecamp
(software drawing under Xvfb) never showed it for the chat, even scrolled down, so no fix
could rely on reproducing the exact trigger.

So after every reload of the visual editor, it sets the same text once more, 150 ms later,
when layout and scrolling have settled, keeping the cursor, the selection, the scroll
position and the undo history.

Basecamp t:
- typing right after opening a document was kept, and undo then took it back word by word;
- chat Apply all while scrolled to the middle of a long document drew the whole document;
- an edit card whose text is gone says so (the message now wraps).

## 0.18.2 (view): Write with AI no longer leaves text the editor does not draw (2026-11-23)

vpavlin: after an AI edit, part of the document (the top of it) was blank in the visual editor
while the Markdown view had it all. Restyling the blank part and undoing brought it back.

Reproduced in Basecamp t with a fake model behind the real AI Gateway, on vpavlin's kind of
document (a heading, `===`, `&nbsp;` lines, a list): select from "Václav Pavlín" down to the
list, Clearer, Replace. Three faults:
1. **Blank top.** The editor's text changed while the answer panel was still open above it.
   Qt drew only the part then in view, and the part the closing panel uncovered stayed blank
   (scrolling did not help; a redo did). The panel now closes first, and the text changes
   60 ms later, once the editor has its new size.
2. **"Václav Pavlín" became a list item.** Qt's fragment insert merged the answer's first
   paragraph into the list block left at the cut. Replacing whole paragraphs and Insert below
   now build the new Markdown from the text before, the answer and the text after, and load
   it, as opening a document does; one undo step. Inside a paragraph, the fragment insert is
   still used, followed by the same reload.
3. **An extra empty paragraph** (`&nbsp;`) on each side of the replaced part: the cut included
   the paragraph breaks. It no longer does.

After the fix, in the same document:
- Replace drew the whole document and saved exactly the original's Markdown around the answer;
- Ctrl+Z restored the original byte for byte, and Ctrl+Y brought the answer back;
- Insert below (Summarize from a paragraph) put the answer right after it.

## 0.18.1 (view) + core 0.17.1: the IPFS node only when needed (2026-11-23)

vpavlin: the IPFS node eats a lot of bandwidth when it runs. Fileverse used to start it as soon
as it opened: the status poll asked ipfs_module for its endpoints, and that call starts the
daemon. Settings → IPFS NODE now has three choices (core pref `ipfsNode`):
- **Off:** never started, and stopped at once when chosen. Documents open from public
  gateways and Logos Storage; Publish goes to Logos Storage only.
- **When needed** (default): started only by Keep on my IPFS, Back up and Publish
  (`need_node`), and stopped 10 minutes after the last of them ends, unless another job
  needed it meanwhile. Reading uses the node only if it is already running (`status`,
  which never starts it).
- **Always on:** started whenever Fileverse asks, as before.

In the view:
- the sidebar says "when needed" or "off";
- Keep on my IPFS shows whenever the node can be started;
- a document pinned earlier counts as kept while the node is stopped;
- the node status is read again after Keep, Back up and Publish.

Basecamp t (0.3.2, the IPFS Node module installed, kubo stopped first):
- **When needed:** opening Fileverse, waiting, and opening two Fileverse documents (one with
  pictures) never started kubo. Keep on my IPFS started it (about 10 s) and pinned.
- **Always on:** kubo started (about 16 s); Settings showed 5 peers.
- **Off:** kubo stopped within 4 s; the sidebar said "off".
- **When needed, idle stop:** Keep on "A little image test" started kubo at 08:18:36; it stopped by itself at 08:28:47, 10 minutes after the Keep ended.
- Found and fixed there: Keep was hidden while the node was stopped, and the document did not
  show as kept after Keep, because the view still had the stopped node's empty peer id.

## 0.18.0 (view) + core 0.17.0, draft on branch ai-gateway-draft: AI chat (2026-11-22)

"💬 AI chat" (under the title) opens a panel beside the editor: a conversation with an AI
about the open document.

**One consent, then no dialogs (AI Gateway 0.1.2+ sessions).**
- The first message asks through the `ai.session` intent: Basecamp confirms it, then AI
  Gateway shows the purpose, the system prompt and the document. The user picks the model
  and presses "Allow this chat".
- Every later message goes from fileverse_core to ai_gateway_core (`ai_call`: sessionChat,
  then job polled every 0.7 s), with no dialog. The answer shows as it streams in.
- AI Gateway keeps the conversation and the latest document. Fileverse sends the new message,
  plus the whole document only when it changed.
- A lost session (no_session: closed, idle over 12 h, AI Gateway restarted) is asked for
  again once, with the earlier conversation passed along. Closing the panel, "New chat" and
  opening another document close the session.
- `uses` declares ai.ask, ai.chat and ai.session. A missing declaration is refused by
  Basecamp as "not_declared".
- ai_gateway_core is an optional dependency, with its contract vendored in
  contracts/ai_gateway_core.lidl (the builder requires one).

**Without sessions** (no ai_gateway_core, or an AI Gateway without ai.session), it falls back
to one `ai.chat` request per message, each confirmed. Each request carries the conversation,
with the document as a full copy the first time and after big changes, or as the changed
lines. Capped at 60 KB.

**Edits.** The AI proposes changes as FIND/REPLACE blocks. Each shows as a card (old text
struck through, new text) with Apply / Dismiss, plus Apply all. Apply looks the FIND text up
in the document's Markdown, exactly or ignoring trailing spaces. If it isn't there any more,
the card says so. Each applied edit is one undo step (the visual editor reloads, and the
history gets the before/after as a step). Shared documents send it like typing.

**History.** Kept per document on this device only: core `chat_load` / `chat_save` write
`<module data>/chats/<draft id>.json`, not under drafts/. Deleting the draft deletes it. "New
chat" clears it.

**Failures.** On a failure nothing counts as sent: the message goes back into the box and the
note says why.

**Layout.** The editor toolbar and the row under the title wrap onto a second line when the
panel leaves too little room. The title field shows a document's title from its start.

Tests:
- Harness:
  - chat: session opened, first turn;
  - chatmd: Apply all in Markdown mode; the second turn carries `message` + `document`;
    closing the panel closes the session;
  - chatstateless: ai.session unavailable → ai.chat requests.
- Basecamp t (0.3.2), Fileverse core 0.17.0 + view 0.18.0, AI Gateway core 0.1.2 + view 0.1.3
  from lan03, with a fake OpenAI-compatible model on 127.0.0.1 as a Custom connector
  ("On this device"):
  - the first message: Basecamp's "Use this app?", then AI Gateway's "Allow this chat"; the
    model got the system prompt with the document plus the earlier conversation;
  - the second message: no dialog; the model got the history plus the new message, with the
    document unchanged (1132 characters);
  - Apply put "A second paragraph, now **tighter**." into the draft;
  - the third message: no dialog; the updated document went along (1113 characters);
  - closing the chat: AI Gateway's Open chats said None.
  - Found and fixed there: ai.session missing from `uses` ("not_declared"), and two chat saves
    at once sharing one temporary file.
- Not tried: a real model (Venice).

## 0.17.0 (view, draft on branch ai-gateway-draft): write with AI through AI Gateway (2026-11-22)

"✨ Write with AI" (under the title, next to Download Markdown) opens a row of actions:
Continue writing, Clearer, Shorter, More formal, Fix grammar, Summarize, Translate… and
Ask AI…. Each sends one `ai.ask` request to AI Gateway (`logos.request`; the view's
metadata.json declares `"uses": [{ "intent": "ai.ask" }]`). Basecamp asks the user first, and
AI Gateway shows exactly what is sent and lets them choose the model and its privacy tier.
- Content: the selection, else the paragraph the cursor is in, as Markdown (the visual editor's
  selection via `getFormattedText` + the core's `rich_md`). Continue writing sends the text
  before the cursor; Summarize and Ask AI send the whole document when nothing is selected.
  Each string is capped at 60 000 bytes (Basecamp's limit is 64 KB).
- The answer is shown first, rendered, with the model and privacy tier. Nothing changes until
  the user picks Replace, Insert below, Insert at cursor, Copy or Discard. Replace and Insert
  below check that the text the AI worked on is still unchanged. Each insertion is one undo
  step; shared documents send it like typing.
- A code fence around the whole answer is removed.
- `unavailable` (no AI Gateway) leaves a note under the actions: "Writing with AI needs the AI
  Gateway app. Install it in Basecamp, then try again." `cancelled` says "Not sent to the AI";
  `timeout` and failures say so.

Qt details:
- an HTML fragment's first block joins the block it lands in, and Qt drops an empty first
  block, so Insert below starts with a block holding only a zero-width space (the core drops
  zero-width spaces when it saves);
- Qt drops a leading plain space, so Insert at cursor's separating space is a
  `white-space: pre` span.

The builder at this pin does not put `uses` into the package manifest, but Basecamp reads
intents from the module's metadata.json, which the package keeps.

- Harness: editai (the preview), editaiapply / editmdai (Replace in visual / Markdown), aiunavail.
- Basecamp t (0.3.2), with no AI Gateway installed: the broker logs "nothing installed provides
  ai.ask and the catalog knows no package that would", and the note shows.
- Basecamp t with a canned answer patched into the installed copy only (no model reachable
  from the rig):
  - Replace saved `This sentence is clearer and **much** shorter.`; Ctrl+Z and Ctrl+Y each
    took one step;
  - Insert at cursor added the continuation after a space;
  - Insert below made new paragraphs.
- Not tried: a real model through AI Gateway (Venice), which needs AI Gateway installed and a
  provider key.

## 0.16.2 (view): "catching up…" also while changes wait for a missing one (2026-11-11)

reflection_core 0.6.3 adds `delivery.loroPending`: received changes held back because they
depend on one this device never got (the "title only" state). The chip shows "catching up…"
for it as for `catchingUp`. Works with 0.6.2 too (the field is then absent). Harness:
sharedcatchup now sets only loroPending.

## 0.16.1 (view): the title keeps its room on shared documents (2026-11-11)

On a shared document the title row held the title, the avatars of who is here, the sharing
chip, "catching up…" and four buttons, and the title was cut off ("edback: Chat in a fresh
Basecamp"). The avatars and the chips moved to the row under the title, next to Copy id and
Download Markdown; the title row keeps the title and the buttons.

- Rig, both Basecamps on reflection_core 0.6.2 and Fileverse 0.16.0: the 10.5 KB feedback
  document shared from t, joined from u. u had the whole text after about 150 s,
  byte-identical, showing "catching up…" until then; the chip went away by itself.

## 0.16.0: Download Markdown; "catching up…" on shared documents (2026-11-11)

"Download Markdown" saves the document as a .md file in the Downloads folder (XDG_DOWNLOAD_DIR,
else ~/Downloads, made if missing), named after its title, like a browser download: no dialog,
never overwriting ("Title (2).md"), and a message says where it went. It is under the title in
the editor (the editor's text as it is now, starting with the title as a heading) and next to
"Copy Markdown" for opened documents. The core's new `download_file(title, ext, content)` does
the writing; the title is made a safe file name (no separators, not hidden, 100 characters).

Qt's own save dialog was tried first and dropped: inside Basecamp it listed the process's
working folder whatever folder it was given, and did not fill in the proposed name.

- Basecamp t, "Feedback on 0.3.3" (10.5 KB): downloaded twice, "Feedback on 0.3.3.md" and
  "… (2).md", byte-identical to the user's original Markdown.
- Core: safe names, the "(2)" rule and XDG_DOWNLOAD_DIR have tests.

Shared documents need reflection_core 0.6.2, which keeps asking for missing changes until a
note is complete (before, a joiner asked three times in its first 30 s and the sharer answered
one of them: on a slow network the note could stay at its title for good). Its
`state().current.delivery` drives a new chip: "catching up…" while others' changes are missing,
"sending…" while ours are not out yet. "Copy id" moved to the row under the title, with
"Download Markdown", so a shared document's title is not cut off. Harness: sharedcatchup.

## 0.15.1 (view): Share no longer hides a failed send (2026-11-11)

vpavlin shared an existing document; the other side saw "2 here" but no text. Joining the
same note from Basecamp t showed only its first line, the title: Share creates the note with
the title, then sets the whole text, and ignored whether that worked. A refused text (most
likely reflection_core's 100 KB limit, "The note is too long") still linked the draft and said
"Shared". Now Share checks the size first (at most 100 KB of text, with a clear message) and
the result of setting the text; on a refusal it says why and shares nothing.

- Basecamp t joined vpavlin's note 8f28acd3…: one operation arrived (the title), nothing more
  in 90 s.

## 0.15.0: published documents findable in Logos Storage; Light / Dark paper (2026-11-11)

**Storage links.** vpavlin: a published link carried only the manifest's IPFS CID, so only
the publishing device (which kept "IPFS CID -> Storage CID" in its own table) could use the
Logos Storage copy. Now publishing copies the files to Storage first, writes the manifest with
each file's Storage CID (`"storage": { ipfs CID: [storage CID, size] }`), copies that too, and
the link carries the manifest's Storage CID: `fvbc://ipfs/<manifest>?ls=<storage cid>#key=…`.
A reader uses the link's `ls` and the manifest's map for any block IPFS does not deliver;
every block is still checked against its IPFS CID. Without Storage, publishing falls back to
the IPFS-only link. Old links open as before. Storage is now always offered as a source.
Tests: `a_link_carries_the_manifests_storage_cid`, `the_manifest_names_where_each_file_is_in_storage`.

Found on the way: storage_module gives `manifests()` (the list of every stored item) one
second (`DEFAULT_TIMEOUT_MS 1000`), so on a node with ~660 items it failed and publishing lost
its Storage CIDs. Uploads now learn their CID from storage_module's `storageUploadDone` event
(session id -> cid), with `manifests()` only as the fallback. A failed Storage fetch now says
why (no Storage CID known, the download call's error, or not finished in 90 s).

- Basecamp t: published "Storage link test": "Published to IPFS (ipfs_module) and Logos
  Storage", link with `?ls=zDvZRw…`.
- Basecamp u (gateways pointed at a dead address, no IPFS node): opening the link asked Logos
  Storage for the manifest by its `ls` CID; the transfer did not complete in 90 s. Both Storage
  nodes are behind NAT here ("TCP port mapping failed"); they connected and the block-exchange
  stream closed. Device-to-device Storage transfer between NATed nodes is a known limit (a
  reachable Storage node is needed); not verified end to end.
- Seen: u without an IPFS node waits 60 s for ipfs_module before trying gateways and Storage.

**Paper.** vpavlin: the Basecamp grey-on-beige is hard to read. Settings > Paper: Basecamp,
Light (white, black text) or Dark (very dark grey). It colours the visual editor, the Markdown
source and preview, documents, tables, code, diagrams and slides; the rest of the app keeps
Basecamp's colours. Kept by the core (`set_pref`, the snapshot's `prefs`). Harness: doc-light,
doc-dark, editmd-light, edit-light, settings. Basecamp t: switched Light and Dark on an open
document; `settings.json` keeps `"prefs": {"paper": "dark"}`.

## 0.14.7: inline code stands out (2026-11-11)

vpavlin: inline code (a path in backticks) must be highlighted. It was not: the reading view
(documents, preview, slides, tables) used Qt's styled text, which ignores <code>, and the
editor showed only a monospace font. Now inline code is monospace in the accent colour on a
tinted background everywhere (reading view and tables as rich text, links tinted as before;
in the editor the core's <code> and the typed / toolbar code carry the style). After a typed
`code` or the toolbar's code the editor puts a zero-width space outside the span so typing
goes on plain; the core drops it (`inline_code_keeps_no_marker_after_it`).

- Harness editmd (preview with inline code and a link). Basecamp v: typed `~/.local/share/x`
  and toolbar code on a selected word, text typed after both plain (cases5.py).

## 0.14.6 (view): lists set in from the text (2026-11-11)

vpavlin: documents read condensed, and top-level list items sat at the left edge with the
text, so lists, paragraphs and headings were hard to tell apart. The reading view (documents,
the Markdown preview, slides) drew a list item as "•  text" with no indent. Now list items are
indented 28 px (24 more per level) with the bullet, number or checkbox in a hanging margin, so
wrapped lines align with the text; nested bullets are hollow. A little more space above H1/H2
and after paragraphs; list items stay close. The visual editor already indented lists (Qt).

- Harness: doc mode (the SDK documentation's list), before and after.

## 0.14.5 (view): the cursor after undo (2026-11-11)

vpavlin: after undo the cursor jumped to the end of the document or the next line. Undo put
it back at the step's start, counted before the editor reloaded. Now it goes where the text
changed (the end of what came back, or where the removed text was), found by comparing the
text before and after; after undoing a formatting change it stays where it was. Steps now
close just before a space or Enter, so undo removes " word" with its space, as Google Docs does.

Tests (tools/gui-tests/cases4.py, 15): undo, then type on: the letter lands where the undone
word was, in the visual and the Markdown editor, also after redo. Reproduced first on 0.14.4
(the letter went to the start of the next line).

## 0.14.4: behave like Google Docs, LibreOffice and ddocs.new (2026-11-11)

vpavlin: the editor should do what people are used to. Compared with ddocs.new's editor
(read in fileverse-ddocs: Tiptap with CommonMark emphasis rules, tab-indent.ts, Yjs undo)
and the documented defaults of Google Docs and LibreOffice Writer; where they differ,
ddocs.new's way.

- Typed emphasis: `**b**`, `__b__` bold, `*i*`, `_i_` italic, `~~s~~` strike, `` `c` `` code
  as the closing marker is typed, with ddocs.new's CommonMark rules (`5 * 3 * 2` and
  snake_case stay text); the text typed after it is plain again.
- Shift+Enter: a line break inside the paragraph, written as Markdown's backslash break; one
  at the start or end of a block (Qt writes empty lines as `<br />`) is dropped
  (`shift_enter_is_a_line_break`). Shift+Enter at the end of a heading keeps the heading.
- Tab in text and headings: an indent (four no-break spaces; Qt collapses other inserted
  spaces), Shift+Tab takes it back; the core keeps leading no-break spaces (`a_tab_indent_survives`).
- Undo: Fileverse's own history instead of Qt's (which merged all typing since the last
  formatting step, and was wiped by every remote edit or reload). Steps end at a word (space
  or Enter), a 0.7 s pause, or a formatting change; a step keeps only what it changed with
  some text around it, so undo finds that place in the current text and restores it, leaving
  other people's edits alone. Ctrl+Z, Ctrl+Shift+Z / Ctrl+Y and the toolbar, in both editors.

Tests (tools/gui-tests: cases3.py 14, cases4.py 11, undo_shared.py): all pass (Enter then two
undos removes the line with its Enter, which is how the steps are cut). Shared document, t
and u on Logos: t typed a word, u typed a word, t pressed Ctrl+Z: on both, t's word gone and
u's kept. u's word took a minute to reach t over Logos (network, as before).

## 0.14.3: editor UX pass, three people on one document (2026-11-10)

vpavlin asked for a thorough editor test (formatting, Tab leaving the editor, double Enter
not ending a list) and a test with three people. Scripted with xdotool in Basecamps t, u, v
(tools/gui-tests: edtest.py drives the editor and reads the saved Markdown back after each
case; cases1.py, cases2.py: 66 + 9 cases; collab3.py: three-person rounds, frames of every
screen). Found and fixed:

- Typed shortcuts (`# `, `- `, `1. `, `[] `, `> `) failed on a line the editor had restyled
  while empty, e.g. after Enter at the end of a heading: it holds a zero-width space.
- Double Enter did not end a list, task list or quote (new empty items kept coming); now an
  empty item ends the list (a nested one goes up one level), an empty quote line ends the
  quote, an empty last line of a code block leaves it. An empty line in a quote is a quote
  line for the core (`an_empty_line_in_a_quote_is_the_quotes`).
- Tab left the editor (and later keys went nowhere): Basecamp hosts the view in a
  QQuickWidget, which hands Tab to QML only when an item after the focused one can take
  focus. An invisible tab stop after the editor keeps it in; Tab nests a list item and
  Shift+Tab lifts it (core: `indent` / `outdent`, `tab_nests_list_items_and_shift_tab_lifts_them`),
  Tab in code indents (no-break spaces, written as spaces: `code_keeps_its_indentation_in_the_editor`),
  elsewhere it does nothing; in the Markdown editor Tab inserts four spaces.
- Ctrl+K did nothing: Basecamp binds it (search); the editor takes it (shortcut override).
- Tab or Enter in the title went to the buttons; now into the text.
- Ctrl+B / Ctrl+I with nothing selected did nothing; now they switch the style of what is
  typed next, on and off.
- Enter followed at once by typing could put the first letter before the line break: the
  Enter handler asked the core for the block kind synchronously, which let the next key in
  first. It uses the kind the editor keeps up to date now.

Still as before (noted, not changed): typed `**bold**` stays text; Ctrl+Z undoes everything
typed since the last formatting step; Shift+Enter is a space in Markdown.

Three people (t, u, v on Logos; recording in reports/, not in the repo): join, text on both
joiners after 9 s; each in turn; all three at once in different lines (identical after 12 s,
every sentence intact); all three at once at the same place (identical after 17 s, each
person's letters together). One lag: v got t's last line of round 1 only with the next edits
(over 2 min), on the transport side. On "both", one Basecamp's p2panda_core.open timed out
under load and reflection_core then could not publish that note on Logos either (reported to
jimmy-crib/vpavlin). Early runs were garbled by X key auto-repeat on the loaded test machine
(`xset r off` fixes the rig).

## 0.14.2: Reflection 0.6 networks (2026-11-10)

reflection_core 0.6.0 (jimmy-crib/vpavlin, same day) publishes on Logos, p2panda or both by its
`networks` setting, with no per-note bridge. fileverse_core requires reflection_core ~0.6.0 (LIDL
refreshed from its package; only doc comments changed); the chip shows the networks the running
node uses (`state().networks`) and its tooltip each network's status (`networkStatus`).

- Two Basecamps with reflection_core 0.6.0, p2panda_core 0.2.0 and the Reflection view 0.6.0
  (sha256 checked against the public catalogue): Settings showed Logos / p2panda / Both; Both
  in each (reflection_core's settings.json: `"networks": "both"`); a new document shared in t
  ("shared · Logos + p2panda"), joined in u (text, name, "2 here"), typed both ways, both carets;
  tooltip "Logos: connected, 29 peers · p2panda: connected, 1 peers in the last 5 min".
  This is the "two Basecamps both on both" case jimmy-crib had not run.

## 0.14.1 (view): "Local" and one My files list (2026-11-10)

vpavlin: "Drafts" was confusing. The section is "Local" now (documents kept on this device;
"draft" is gone from the view's wording), and My files lists the portal's Fileverse files and
the local documents together, newest first, each with a chip (Fileverse, Local, plus Shared
or Published, and the backup chips), with All / Fileverse / Local / Shared and the title
filter. Without an imported backup key it shows the local documents and "Import your
Fileverse files…". A local row opens in the editor, a Fileverse row as before.

- Harness: portal (merged list with both kinds), localfiles (no portal), edit (Local sidebar).
- Basecamp t: My files with 19 local documents, Shared chips on the Reflection-linked ones.

## 0.14.0: shared drafts are Reflection notes only (2026-11-10)

vpavlin: one format, so anyone with Fileverse can join anything shared from Fileverse. HashSeq
removed (engine, loam_core link, Name and Sync speed settings); reflection_core is a required
dependency; "Share…" makes the draft a Reflection note at once; one Join field; the header chip
shows the networks ("shared · Logos · 2 here"); Settings has "Shared drafts: networks"
(Logos / p2panda / Both) once reflection_core has a `networks` setting, and says which network
it runs on until then. Drafts shared with HashSeq are private drafts now. The fvdraft skill
treats Reflection-linked drafts as shared. flake.lock: 17 MB to 0.5 MB without loam_core's input.

- cargo: 63 engine tests pass without the collab module.
- Harness: shared (chip, carets, no choice panel), settings (the Networks choice with a
  reflection_core that reports `networks`).
- Two Basecamps: a new draft in t, Share (one click: "shared · Logos · only you here"); in u,
  Join with its id: the text and name arrived, "2 here"; typing both ways and both carets;
  Settings in t: "now on Logos", no choice (reflection_core 0.5.0 has no `networks`).
- Also checked the day before: Fileverse loads when reflection_core is missing (0.13.0).
  Not checked: that Basecamp's package manager installs reflection_core with Fileverse.

## 0.13.0: drafts as Reflection notes, through reflection_core (2026-11-09)

"Share…" offers, when reflection_core is installed, "As a Reflection note": the draft's text
goes into a new note of reflection_core and the draft stays linked to it; the join panel
joins a note by id or opens one from the REFLECTION NOTES list. Fileverse calls
reflection_core only through fileverse_core (`reflection_call`, a fixed list of methods),
over Basecamp's module calls; nothing of Reflection (GPL) is linked in. Shared with
Fileverse (HashSeq) stays as it was.

- Basecamp loads a module only for a caller that declared it, and the builder wants a LIDL
  contract for every declared dependency: fileverse_core lists reflection_core as an optional
  dependency with its contract vendored (`contracts/reflection_core.lidl`,
  `dependency_overrides`).
- Empty lines: Fileverse's `&nbsp;` paragraphs go onto the note as a line holding one space
  and come back as empty lines (any line of only blanks, outside code blocks), with cursor
  offsets mapped across. First tried with a no-break space: Reflection's editor reads one
  back as a plain space, its text never matches the note's again, and it stops showing
  remote edits (found in the two Basecamps: u's Reflection kept "Fil" of a line t's
  Fileverse had finished, while u's reflection_core had the whole line).
- A reply to a poll sent before a save could replace newer text in the editor: only a newer
  version than the editor's is applied now.
- A draft made for a note takes the note's name (Reflection names notes by their first line).
- "Share my cursor" for Reflection notes: reflection_core sends a cursor only when this
  device's setting is on (the same setting as Reflection's own switch, off by default).
- Two Basecamps (t: Fileverse, u: the Reflection app, then Fileverse too): a note shared
  from t's Fileverse, joined in u; typing in t's Fileverse shows in u's Reflection and the
  other way round, a word replaced mid-line, a line added at the end, both typing at the
  same time (converged, nothing lost), the empty line kept on both; u's Reflection caret
  shown in t's Fileverse at the right place; with "Share my cursor" on in t, t's caret in
  u's Reflection at the right place. A note made in u's Reflection joined by id in t's
  Fileverse (text and name arrive); "Unlink note" leaves a private draft. The join panel
  lists the Reflection notes also while one is open (filled from the open note's poll).
  Shared with Fileverse (HashSeq) again on a new share, joined in u, typed both ways.

## 0.12.2: live sync speed, cursors, empty lines, sending while typing (2026-11-09)

vpavlin on 0.12.1: text arrives slowly, cursors jump (moving one seemed to move the other's),
empty lines are missing on the other side, and nothing is sent while you keep typing.

- Speed: "Sync speed" in Settings, Live (default: save 0.2 s after a keystroke and every
  0.2 s while typing, send within 0.3 s, poll 0.3 s, cursors 4/s) or Economy (2 s, RLN
  budget).
- Cursors: the view mapped visual-editor positions to Markdown by the text before the caret
  with brackets stripped, so escaped text (`\[t typing\]`) never matched and carets fell
  back to a proportional guess. Now through a visible-text map (markers, emphasis, escapes,
  link targets removed), against the core's current text.
- Empty lines: Markdown has none, so the editor's empty paragraphs were dropped (and a caret
  on one landed in the next line). Written as `&nbsp;` paragraphs now, shown as empty
  paragraphs again (no hidden character), skipped by slides. cargo:
  `empty_lines_survive_the_round_trip`.
- Typing on during a save: the core returns the edit version (exactly the text sent); the
  next text builds on it. Found with `typing_on_while_others_change_the_text_loses_nothing`:
  a rebased insert anchored "after the left neighbour" landed after others' new line;
  rebased inserts now follow Fugue's rule as HashSeq's own inserts do.
- Two Basecamps: two empty lines and a line typed without pause in t: u showed the empty
  lines, the line growing while t typed (t's caret at its end), and all of it after 11 s
  (the relay dropped some of the small messages; the heads after the burst repaired them).

## 0.12.1: shared drafts sync both ways (2026-11-09)

vpavlin's test of 0.12.0: the joiner's edits reached the sharer, not the other way round.

- Causes: (1) "Share…" never marked the shared draft open, and a draft not open sent none
  of its edits (it still answered repairs, so the joiner got the starting text); (2) the
  relay loses messages ("No send stream" in delivery_module's log), and a lost edit was only
  noticed when someone reopened the draft (heads went out only on opening or on a gap);
  (3) a device re-sent others' operations as its own after receiving them (twice the
  traffic).
- Fixes: edits always go out (heads/presence/cursors still only for the open draft);
  sharing marks the draft open; heads 3 s after each burst of edits, so a peer that lost a
  message asks for it; received operations are not sent again. Joiners see "Leave".
- cargo: `the_sharers_edits_reach_the_joiner_even_if_not_marked_open`,
  `a_lost_edit_is_recovered_and_nothing_is_echoed`, and
  `identical_concurrent_typing_collapses_in_hashseq` (HashSeq: the same characters typed at
  the same place from the same state by two people are the same operations).
- Two Basecamps (t, u), logging ops in/out: a fresh share; three lines typed by u while t was
  closed arrived when t opened the draft; then t and u typed six lines in turn: identical
  on both, in order, carets shown.

## 0.12.0: shared drafts, edited together over Logos Delivery (2026-11-09)

- Design: docs/COLLAB.md. CRDT: HashSeq (davidrusu/hashseq @ 94f5e3c); sync after Reflection
  over Logos (vpavlin/reflection feat/logos-delivery); transport loam_core 0.7.3 (relay).
- cargo (collab.rs, an in-memory relay): sealing and topics; two editors typing at once
  converge and a late joiner catches up (repair from either peer); a stale edit is rebased;
  a draft in the background sends nothing; cursors follow inserted text; a 150,000-char draft
  crosses in several messages.
- Two Basecamp 0.3.2 instances on this host (rig sessions t on :92, u on :93), each with
  fileverse_core/ui, loam_core 0.7.3 (built from vpavlin/loam-basecamp d5c72af), ble_mesh
  0.2.1, delivery_module 0.3.0, on the Logos test network (RLN off):
  - t: new draft, Share… ("shared · only you here", transport connected); u: Join a shared
    draft with the id: the text arrived.
  - u typed a line: it appeared in t with u's avatar ("2 here") and caret.
  - Found and fixed: u did not see t (t answered presence only to "hello", but heard u's
    cursor first; now the first message from someone new gets a presence reply), and u's
    caret was placed by a stale text (now sent again after each save).
  - After a restart of both: each sees the other; typing in both at the same moment (t on
    line 1, u on line 2): identical Markdown on both, each caret where the other typed.
  - u closed, t added a line, u reopened: the line arrived (heads → repair).

## 0.11.0: agents write drafts (skill), the app notices (2026-11-04)

- `skills/fileverse-drafts/` (SKILL.md + `fvdraft.py`, Python standard library).
  Against the GUI rig's drafts directory (`FV_DRAFTS`): `new` made "Agent deck" (file
  mode 600, written via a temporary file inside the draft's own directory, since the
  app lists every JSON file in the drafts directory); `add-image` stored the picture under
  the same name the app gives it (`08c666…9a.png`) and printed an `fvimg:` reference the
  app shows; `save --base` with a stale value was refused (exit 1), with the current one
  accepted; `info` never prints the secret; `lint` reported all eight problems in a
  deliberately broken document (unlabelled diagram, `loop`, `autonumber`, a self-message,
  a web picture, `==`, unclosed columns, no title).
- Core: `draft_save` / `draft_save_rich` take `base` (the `updatedAt` the editor loaded)
  and refuse a save over a newer version (`{ conflict, draft }`).
- Basecamp GUI: "Agent deck" appeared in Drafts and opened (picture beside text in
  columns); an agent `save` while it was open and untouched showed the new line within
  seconds; an agent `save` while typing gave the banner "changed outside the editor …
  Saving is paused" (the file kept the agent's version); "Load their version" showed it;
  repeated, "Keep mine" saved the editor's text over it.
- Includes 0.10.1 (unlabelled Mermaid fences).

## 0.10.1: unlabelled Mermaid fences (2026-11-04)

vpavlin's diagram showed as code: its fence had no `mermaid` label. A fence without a
language whose first line names a Mermaid diagram type is now given the `mermaid`
language when the draft is turned into a document (so Fileverse draws it too). cargo:
`an_unlabelled_mermaid_fence_is_a_diagram`.

## 0.10.0: diagrams (Mermaid) in documents and slides (2026-11-04)

Asked by vpavlin: draw diagrams (module dependencies, data flows) in slides.

- Syntax: a code block in the `mermaid` language, which is how dDocs stores diagrams
  (`fileverse-ddocs/package/extensions/code-block`, mermaid 11), so published drafts
  show them in Fileverse too.
- Renderer chosen by a spike (three samples: module map, sequence, storage flow),
  each drawn through Qt 6.9's SVG plugin (what Basecamp ships):
  - merman 0.10.0-alpha.1: unusable through Qt (its CSS is ignored: black shapes; its
    flowchart labels are HTML in `foreignObject`), and about 35 MB more;
  - mermaid-rs-renderer 0.3.1 (MIT): plain SVG; about 5 MB more; Qt ignored the per-line
    `tspan` positions (wrapped labels ran together) and the CSS-style font list. The core
    now gives each line its own `text` and passes one font family (the view's).
- Core `diagram(source, colors, view_dir)` (a job) writes the SVG to the view's image
  cache in the view's colours; `doc::slides` gives a lone diagram the whole stage. The
  view draws `mermaid` blocks as pictures, never splits them, and shows the source with
  the reason when one cannot be drawn.
- Found on the way: the visual editor dropped every code block's language (Qt keeps
  none), so a diagram became plain code after Visual → Markdown. Now a block whose first
  line names a Mermaid diagram type is written as `mermaid`, and other languages are
  restored from the saved draft (same text, else same place).
- cargo: `flowcharts_and_sequences_render_for_qt`, `bad_input_is_an_error_not_a_crash`,
  `wrapped_labels_become_separate_lines`, `a_diagram_alone_fills_its_slide`,
  `code_languages_survive_the_visual_editor`. Harness: modes `diagram`, `diagramonly N`.
- Basecamp GUI: a new draft with a flowchart (subgraph, cylinders, a hexagon, labelled and
  dotted edges, `<br/>` line breaks) and a sequence diagram with a note, typed in the
  Markdown view: the live preview draws both; Visual → Markdown keeps ```` ```mermaid ````;
  presenting shows "How the modules fit" with the flowchart under it and the sequence
  diagram alone on a slide after `===`.

## 0.9.2: `===` page breaks and clickable links (2026-11-03)

Asked by vpavlin: `===` should start a new slide, and links should be clickable.

- `===` already broke slides on a line of its own, but directly under a line of text
  Markdown reads it as that line's heading underline (no break, the line became a
  heading). A line of only `=` (3 or more) outside code is now always a break. cargo:
  `a_line_of_equals_signs_is_a_slide_break`.
- Bare `http(s)://` addresses become links (in documents built from drafts, in the
  preview and on slides, and in the visual editor; written back bare). cargo:
  `bare_web_addresses_become_links`, `bare_addresses_are_links_in_the_editor`.
- Links did not open: inside Basecamp `Qt.openUrlExternally` returns false (the view's
  QML sandbox). They now open through the core (`open_link`: http, https and mailto
  only, one argument to `xdg-open`/`open`). cargo: `only_web_and_mail_links_open`.
- Basecamp GUI (with a stand-in `xdg-open` that logs its argument): a pasted
  `https://logos.co/deck` showed as a link in the editor; Ctrl+click opened it, a plain
  click did not (it places the cursor; `linkAt` is off by the TextArea's padding, so the
  hovered link is used); clicking it in the Markdown preview and on a slide opened it, and
  the slide did not advance; `===` typed under that line split the deck there.

## 0.9.1: lists and headings inside columns (2026-11-03)

Reported by vpavlin on 0.9.0: in a column the list buttons said "Tables keep their own
layout", `- ` did not start a list (it was saved as `\-`), the cursor behaved oddly in
columns and jumped to the top when switching between Visual and Markdown.

- Causes, found with a Qt 6.9.2 TextArea probe (`qml` offscreen):
  - the view only counted U+2029 between blocks; Qt marks each table cell with U+FDD0
    and the table's end with U+FDD1, so a block inside a column had no number of its own;
  - `getText(0, pos)` with `pos` inside a table returns the whole table (Qt widens a
    selection that ends in a cell), so the view's idea of the cursor's block was wrong
    there. The view now cuts the full text at the cursor (positions match);
  - after a table Qt keeps an empty text block it does not write out, unless text was
    typed into it. The view now says, per table, whether that piece is empty
    (`rich::At`, "7:10").
- The core restyles blocks inside a column (headings, lists, tasks, quotes; not code);
  real tables still keep their layout. `to_html` no longer closes `</body></html>` after
  every segment.
- cargo: `blocks_inside_columns_are_found_and_restyled` and
  `text_typed_after_columns_is_the_next_block` run against HTML Qt itself wrote back
  (tests/fixtures/qt_columns*.html), `block_styles_change_one_block` updated to Qt's real
  piece count (a table's cells and the piece after it).
- Basecamp GUI: in a column, "• List" turned "Text here" into a list item and Enter
  continued it; typing `- ` at the start of a line in a column made it a list item (the
  Markdown shows `- Second item`, no `\-`); H2 in the right-hand column; text typed after
  the last columns block (Ctrl+End) became an H2. Markdown → Visual and back keep the
  cursor where it was (typed "XX" / "YY" landed after "Second item" both ways).
- Also fixed: opening the editor straight after a restart showed remote pictures as thin
  strips (Qt remembered that the cache file was missing when it first tried); the view now
  reloads them with a new query once fetched, and the core ignores the query.

## 0.9.0: images and columns in the editor, a real full-screen window (2026-11-03)

- cargo: `columns_and_images_cross_the_editor`, `qt_columns_and_images` (rich.rs),
  `unixfs_files_read_back` (ipfs.rs), `a_drafts_image_is_published_encrypted`
  (tests/images.rs): a draft's picture is encrypted with a fresh key, its tag kept apart,
  stored as a UnixFS file and its reference rewritten when the draft is published.
- Harness: modes `wysiwyg` and `slidecols`.
- Basecamp GUI, on vpavlin's image document:
  - "Edit a copy" shows both images and the two columns (list beside the picture) in the
    visual editor. Markdown view shows `::: columns align-center` … `::: column` … `:::`
    and `fvimg:` references.
  - The Columns button inserts two columns at the cursor. The Image button opens Qt's file
    dialog; the chosen PNG went into the right-hand column, was stored as
    `drafts/<id>/img/<sha>.png`, and shows in the editor, the preview and on the slide.
  - Present, then F: a separate "Presentation" window opens at screen size (inside
    Basecamp, `Window.window` is an offscreen window, so making it full screen did
    nothing in 0.8.x). Arrow keys move slides in it; Esc returns to the deck in Basecamp
    on the same slide.
  - A second visit to the shared document offers "Edit my copy" (reopens the latest
    draft copied from it) beside "New copy", instead of making another copy each time.
- Found and fixed during the walk: pictures added from disk stayed "Loading image…" in the
  preview and on slides (the view needed a CID; such pictures have only a local reference
  until published); the presentation window opened 160×160 when nothing applied full
  screen (now sized to the screen first).
- Rig limits (Xvfb, no window manager): full screen itself, and focus returning to Basecamp
  after the presentation window closes (a click was needed before Esc worked again), are
  window-manager behaviour and were not seen here. The file dialog did not take keyboard
  focus until clicked.

## 0.8.1: images in Basecamp (2026-11-03)

- On vpavlin's real dDoc with two images (one alone, one beside a list in columns), 0.8.0
  showed blank images. Two causes:
  1. Fileverse serves document images from separate gateways (`images.fileverse.io`,
     `ipfsimages.mypinata.cloud`) that answer only with whole files, not hash-checkable
     blocks, so the trustless fetch found nothing. Now images are fetched whole (your node
     first, then those gateways): safe, because AES-GCM authenticates the ciphertext with
     the key and tag from the hash-checked document. The document itself only loaded through
     `apps-ipfs.fileverse.io`, now a default gateway (it serves raw blocks).
  2. Basecamp's QML sandbox blocks `data:` URLs (and anything outside the view's install
     directory); the offscreen harness has no sandbox, so it did not show. The core now
     writes decrypted images to `plugins/fileverse_ui/imgcache` (only a directory with that
     name, under a `plugins` directory, is accepted), pruned after a day and emptied when
     the core starts. Decrypted images are therefore on disk while cached.
- Basecamp GUI, same document: both images render in the document; presenting shows "Image
  one" on its own slide and "Image Two" with the list beside the picture.

## 0.8.0: slides as in fileverse-ddocs#550 (2026-11-03)

- Slides follow vpavlin's dDocs PR #550 (direct render): the core cuts at structure only (an
  H1/H2 opens a slide and content packs beneath it, page breaks end one, no bare title
  slides); the view lays each slide out on a fixed 1080x608 stage, measures it off screen,
  and breaks between blocks (list items one by one), never inside columns, tables or images;
  a heading never ends a slide, and headings stay with a block too tall to share. The stage is
  scaled to the screen. Slide numbers on the stage; `+`/`-`/`0` change the font scale and
  re-cut the deck, staying on the same content; `F` toggles full screen.
- Columns (`columns` > `column`, dDocs' image beside text) are kept as one block with each
  column's blocks; layouts `align-right`/`align-left` make one column twice as wide. Markdown
  export lists the columns one after another. Test: `doc::tests::columns_keep_an_image_beside_text`.
- Images: encrypted dDocs images (`resizableMedia` with `encryptionKey`, `nonce`, `authTag`,
  `ipfsHash`) are fetched hash-checked and decrypted with AES-256-GCM as Penumbra writes them
  (12-byte IV, tag in the node), and shown from memory as data: URIs. Test vector made with
  WebCrypto (`tests/images.rs`). Headless runtime: the encrypted block put into the session's
  ipfs_module node came back through `image` as the original PNG, byte for byte.
- Basecamp GUI: a draft presented 10 slides; `+` x3 made 12 and stayed on the same slide.
  Harness: the measured split of the Fileverse SDK doc; an H2 with columns (text | image)
  renders side by side. Full screen: `Window.window` switches to FullScreen and back in the
  harness; the Xvfb test display has no window manager, so the visible effect is untested.
- Not tested against a real Fileverse document with images or columns (none available).
  Images in Fileverse's private lane and unencrypted external images are not loaded.

## 0.7.1 (2026-10-27)

- Your own published drafts open as drafts: a recent entry records its draft (`draftId`),
  and older entries are matched by the links the draft was published under (`links`).
  Basecamp GUI: the published "SDK notes" in Recent ("Your draft") opened in the editor;
  its published view offers "Edit" (not "Edit a copy"), which opened the same draft, and no
  new draft was created.
- Store name of the core: "Fileverse Core".

## 0.7.0: visual editor (2026-10-26)

- The editor edits formatted text (Qt RichText) with a toolbar (text, H1-H3, bold, italic,
  strikethrough, inline code, link, lists, task, quote, code block, undo/redo), Ctrl+B/I/K and
  typed shortcuts (`# `, `## `, `- `, `1. `, `[] `, `> `, ```` ``` ````). Drafts stay Markdown.
- Why not Qt's Markdown mode: its writer garbled code blocks and tables that follow lists or
  quotes (seen in the harness). The core converts instead (`rich.rs`): Markdown -> HTML for Qt,
  Qt's HTML -> Markdown, and block restyling on a block list counted as Qt counts text blocks.
  `rich::tests` use HTML captured from Qt 6.9.2; Markdown -> HTML -> Markdown renders the same.
- Found in the GUI and fixed: async conversions overwrote text typed meanwhile (now blocking
  `callModule`, milliseconds); Qt drops empty headings/lists/quotes, so a block restyled while
  empty holds a zero-width space (stripped on save); Enter after a heading continued the heading.
- Basecamp 0.3.2 GUI (OpenGL): a new document typed with shortcuts and the toolbar saved as
  `# Visual editor test / **Make this bold. And** ***this italic*** / - first item / - second item /
  ## Next section / plain after heading`; a task ticked from the toolbar saved as `- [x]`; switching
  to Markdown and back keeps the document.
- Not done: tables are shown but cannot be edited structurally; headings drop inline bold.

## 0.6.0 (2026-10-26)

- Version-4 titles are AES-GCM with a **24-byte** IV in front (`aesDecrypt` in
  @fileverse/crypto); they fell back to the first line of text. Test vector made with
  WebCrypto (`gcm_with_a_24_byte_iv`); the user's renamed document now shows its title
  ("Something testful") instead of its first line.
- `check_update(url)`: re-reads the file record on Gnosis and compares its metadata/content
  CIDs with the ones last opened. Runtime test on the user's document: unchanged → `false`;
  with the stored roots made to look older → `true`. The view checks every 60 s while a
  document is open (not while presenting) and reloads it in place, keeping the tab.
  Not tested: an actual edit made in Fileverse while Basecamp watches (needs the user).

## fileverse_core 0.5.1 (2026-10-26)

- `/document/<id>#k=` links (what docs.fileverse.io's Share dialog gives now): the id is the
  document's `appFileId`. Fileverse's web app asks its indexer (`/ddoc/by-id/<id>`, refused
  without the app's Origin header) for the portal; we look in the portals this app knows (backup
  keys imported, portals opened before) with `appFileIdToFileId` and confirm with the file
  record. Real link from the user, headless runtime: cold → clear error; after one open by long
  link → the `/document/` link opens ("This is a test!").
- Version-4 files lock the file key as `{"key","iv":"","authTag":""}`: a bare key in the legacy
  JSON shape (it failed with "GCM nonce must be 12 bytes, got 0"). Unit test `file_key_wrappers`.

## 0.5.0 / ipfs_module 0.1.2 (2026-10-26)

- New UI: sidebar with navigation and a status card, kind tiles instead of `¶`/`▦` prefixes,
  status chips (IPFS, Storage), relative dates, a filter for long portals, a readable-width
  document page, an "Opening…" state that counts up. Rendered offscreen in every harness mode,
  then checked in Basecamp 0.3.2 with OpenGL (llvmpipe): icons draw there (they are tinted by a
  shader effect, which the offscreen harness and Qt's software renderer skip).
- Short links `…/d/<12 hex>#k=…`: the portal token id is looked up in the v3 AppRegistry's
  `Mint` log on Gnosis and confirmed with `appInfo` (unit test with a mock RPC that lies;
  live test `live_short_link_token`: token 1 → 0x6a45…74e5). rpc.gnosischain.com serves the
  whole log range; publicnode (50k blocks), drpc (10k) and 1rpc (50) refuse it, so the core
  tries every endpoint. Registry v1 short links are refused with a hint (only Fileverse's
  indexer can resolve them). In the GUI: a `/d/` link to token 5, file 0, with a dummy key
  resolved the portal on chain, read the file record and its blocks, and refused the key.
- Opaque `/document/<id>#k=` links: refused with an explanation (only Fileverse's coordinator
  knows which file they name).
- ipfs_module 0.1.2: a starting node reached 318 peers despite ConnMgr 10-20 and the first open
  after Basecamp started timed out on every Gnosis RPC. With a resource-manager cap (64
  connections) a 2-minute online run peaked at 44 peers with RPC calls at 60-150 ms
  (`online_connection_count_stays_bounded`); in the GUI the same open succeeded 4 s after start
  with 32 peers.

## fileverse_core 0.4.1 (2026-10-23)

- Titles of older dDocs (metadata `version: "2"`) are sealed with the share-link secret, not
  the file key, so a backup key alone cannot open them (checked on the real public legacy doc:
  the link secret opens its title, the file key does not). Fileverse's own app then shows
  "Untitled" unless the browser remembers the title. Now: the title is opened with
  `ownerLock.lockedLinkKey` when the file has one, else the first heading (or first line) of the
  document is used and marked `titleFromText`. `tests/own_files.rs::titles_sealed_with_the_link_secret`
  covers both; fixtures regenerated with `tools/make-own-fixtures.mjs`.
- Not tested against the user's real portal (this host has no copy of their key).

## 0.4.0 / ipfs_module 0.1.1 (2026-10-23)

- First real-data test by the user: a real dDocs backup key listed and opened their portal.
- Portal list cached on disk (`portals.json`): shown at once on return, refreshed in the
  background when older than 15 min. GUI: open a file, go back, the 77-file list is still there.
- Listing reads 6 files in parallel with progress; chain calls capped at 2 in flight, retried,
  and switched to other public Gnosis RPCs when the configured one fails (rpc.gnosischain.com
  timed out from the test host); a file that cannot be read is listed with the reason.
  81-slot portal: 175 s on a degraded link, 77/77 read (was 443-521 s with 27-31 lost).
- Back up everything: 77 files, 658 blocks to disk, 155 roots pinned on ipfs_module, 658 blocks
  into Logos Storage in 133 s (headless), and the same from the Basecamp GUI ("77 backed up").
- Reads: your node first for 3 s, then gateways/Storage; blocks found elsewhere are added to the
  node (`tests/node_cache.rs`: a node that never answers costs 3 s and then gets the block).
- ipfs_module 0.1.1: Kubo's defaults flooded the test host's NAT (every request timed out until
  the node stopped). Measured: UDP transports were the cause; TCP-only kept ~220 ms with 130+
  peers. Now: lowpower profile (DHT client), TCP only, 10-20 connections, announce pinned only.
  Some latency spikes remain during heavy backup/pinning; the host's baseline also spikes.
- `#k=` share links in the `/<portal>/<file>` form.


State on 2026-10-23: fileverse_core / fileverse_ui 0.3.0, ipfs_module 0.1.0.

## 1. Engines (cargo, no Logos runtime)

```sh
cd fileverse_core/rust-lib
cargo test --no-default-features                     # 28 tests
cargo test --no-default-features -- --ignored live   # the real legacy share link
cd ../../ipfs_module/rust-lib
FV_KUBO_BIN=/path/to/static/ipfs cargo test --no-default-features -- --ignored
```

| Suite | What it proves |
|---|---|
| `tests/v3_fixtures.rs` | v3 share links (raw + secretbox, API-style Argon2id + PBKDF2/CBC), gz1 dSheets, ECIES vs `@fileverse/crypto`, wrong key |
| `tests/own_files.rs` | backup keys: mixed backup parsing; current portal listed (titles, newest first, deleted skipped, post-quantum flagged) and opened (dDoc + dSheet via ECIES); legacy portal via RSA-OAEP; wrong key |
| `tests/publish.rs` | draft → Fileverse-format files + manifest → `fvbc://` link opens from a mirror with no chain; a tampering mirror is refused; wrong key; size limit |
| `md::tests` | Markdown → Yjs → renderer round trip (marks, lists, nesting, tasks, quotes, code, tables, links); source markup stays text; Markdown → Yjs → Markdown is stable |
| `doc::tests` | dDocs presentation slide rules; export marks hug text; lists end before the next block |
| `kubo::tests` (ignored) | the supervisor starts Kubo from a thread that then exits (as an IPC worker does) and the daemon survives; block round trip via API and gateway; restart keeps the peer id |

Fixtures come from `tools/make-v3-fixtures.mjs` and `tools/make-own-fixtures.mjs`, made with the
JS primitives Fileverse uses. **Not tested against real data:** a real ddocs.new v3 link, a real
dSheets link, a real backup-key file (we have none); the formats are checked against those
reference implementations instead.

## 2. Modules, headless (logosctl 0.3.2)

Sessions with the official `eth_rpc_module` 0.1.0, `ipfs_module` and `fileverse_core` (the host
bundles `storage_module` 3.0.2):

- `ipfs_module`: `endpoints` autostarts the bundled Kubo (repo in the module's data dir, random
  loopback ports); after ~1 min it has ~40 peers and fetches Fileverse's own v3 and legacy CIDs
  from the IPFS network in 0–2 s each, with no gateway. Found and fixed: PR_SET_PDEATHSIG is
  per-thread, so the daemon died when the IPC worker that started it exited.
- The real share link opens through the module's node (`gateway = 127.0.0.1:<port>`, verified).
- `copy_to_storage`: 2 blocks into Logos Storage. Then with the IPFS node stopped (autostart off),
  gateways set to a dead address and the block cache deleted, the document opens from
  **Logos Storage** alone, every block hash-checked.
- `keep`: 2 roots pinned on the module's node.
- Drafts: `draft_create`, `draft_save` (preview + slides), `publish` → pinned on ipfs_module and
  4 blocks in Logos Storage. The `fvbc://` link opens from Logos Storage only; a wrong key fails.
- **Second node** (separate session, own ipfs_module, empty cache, no Storage map, no gateways)
  opens the first node's published document over IPFS, P2P, verified.
- Public gateways (ipfs.io, dweb.link, Pinata) could **not** fetch the published document: this
  test host is behind NAT, so its node is not dialable from the internet. Reach beyond peers that
  can dial you needs a reachable node or relay (as with Logos Storage).

## 3. View, offscreen

`tools/qml-harness/run.sh MODE [N] OUT.png` (Qt 6.9.2 + the design system Basecamp bundles; mock
`logos`). Modes: doc, slides, sheet, error, settings, portal, import, edit, editslides. It caught
two load failures before Basecamp did: `short` (a reserved word) and `LogosButton.highlighted`
(no such property).

## 4. Basecamp 0.3.2 GUI (Xvfb, xdotool, scrot)

- The app loads; the footer shows `IPFS: ipfs_module · Storage` (node started inside Basecamp;
  the daemon died with Basecamp when it was stopped).
- Recent carries over from 0.2.0; open → Copy to Logos Storage ("In Logos Storage ✓");
  repeat → "0 copied, 2 already there".
- Edit a copy → editor with live preview → title and text edited → autosaved → Publish →
  "published here · IPFS · Storage" → Open published ("published from Basecamp (no chain
  record)") → Keep and Copy marks persist across reopen.
- My files → paste a backup key → keys stored (mode 600) → portal listed → a non-portal address
  says "is not a Fileverse portal on Gnosis (no contract answers there)".
- Found and fixed during the walk: stale "On my IPFS" from another node (now tied to the node's
  peer id), lost marks after reopening a published doc (CID sets compared in order), `**bold **`
  in exported Markdown, a list running into the next heading, the title duplicated in "Edit a
  copy", and an unhelpful ABI error.

Not tested: the backup-key file picker (paste and a path are; the Qt dialog under Xvfb was not
driven), macOS/ARM builds, very large documents (publishing is limited to 1 MiB per file).

## Machine notes (this test host)

The host's glibc is 2.36; logosctl and Basecamp 0.3.2 AppImages need 2.38. They were run from
their extracted contents with their ELF interpreters pointed at nix's glibc (`tools-bin/` outside
this repo: `logosctl/ctl.sh`, `basecamp/bc.sh`, `gui/{env.sh,launch.sh,install-lgx.sh}`,
`fvcall.sh`, `fvjob.sh`). A test-host workaround, nothing the packages need.
