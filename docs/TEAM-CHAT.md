# Team chat: a libchat group per shared document

Status: first version, core 0.22.0 + view 0.26.0 (2026-12-17). Requested by jimmy-crib/vpavlin
mainly as a real-app test of Logos Chat (libchat, chat_module 0.4.1). Code: `fileverse_ui/Main.qml`
(section "team chat"), `fileverse_core/rust-lib/src/glue.rs` (`chat_call`, `chat_link`).

## What it does

A draft shared through Reflection gets a **👥 Team chat** button. The panel beside the editor is
one Logos Chat group whose members are the people editing the draft. **✨ Draft a proposal from
this chat** sends the recent messages and the document to the AI chat (AI Gateway). The AI chat
turns them into the usual edit cards (Apply / Dismiss).

Team chat is optional, like AI Gateway:
- Without `chat_module`, the panel says to install "Chat" from Discover Applications.
- It is off until the user turns it on in the panel, because it publishes the user's chat
  address to the other editors.

## How membership works

- **Address in presence.** Each editor's chat address travels in their Reflection presence,
  which is signed by their p2panda key (reflection_core, jimmy-crib/vpavlin). It is published as
  `{addr, convo, live}`: the chat address, the group this editor is in, and whether they can send
  into it.
- **Finding the group.** The group's description is
  `fileverse:` + the first 16 hex digits of `md5("fileverse-chat/v1|" + note id)`. The note id itself is never
  put in chat metadata. The view matches groups in `list_conversations` by that tag and stores the
  convo id on the draft (`chat_link`). Among several matches it prefers, in order:
  1. a live group (not `history_only`);
  2. the stored one;
  3. the newest.
- **Creating.** If nobody online advertises a live group, after a 15 s grace period for presence,
  the editor with the lowest address among the online ones creates it. The group is named after the
  document.
- **Adding.** An online editor is missing from the group when either:
  - they are not on the roster; or
  - they are on it, not pending, but don't advertise this group as live (they restarted and their
    copy is `history_only`).

  The member with the lowest address among those who have the group live adds every missing
  editor in one `add_group_members` call. There is one adder because two adds in the same epoch
  drop one. The add waits 150 s after the previous one, because an add takes about 2 minutes to
  apply and a second add fails until then.
- **Restarts.** A restarted editor reads the old group as history. The adder re-adds them, which
  is the heal. If everyone restarted, nobody has the group live, so the lowest address creates a new one.
  Until then the panel shows the old group read-only; afterwards it stays in the Chat app as history.
- **Two groups.** If an editor with a lower address advertises a different live group for the
  document, you wait to be added to theirs ("You're joining: waiting for <name> to add you"). You
  don't add anyone to your own group meanwhile. Without this rule, both sides added the other to
  their own group and never met (live test, 2026-12-17, view 0.27.1).
- **A changed installation.** When an editor's Logos Chat is reset or reinstalled, it gets a new
  installation key and the registry marks the old one Revoked. The group still holds that editor's
  account under the old key. libchat ignores adding them again ("no members to add"), and the
  others log "member failed auth … status=Revoked". After two re-adds that didn't bring them
  back (about 5 minutes), the adder starts a new group, at most once every 10 minutes. The others
  converge on it and get added; earlier messages stay in the old group in the Chat app. Fileverse
  can't remove a member (chat_module has no remove call), so a new group is the only way back.
- **Stopgap.** The new-group fallback above, and the re-add heal, are workarounds for libchat
  keeping MLS state only in memory. logos-chat#398 ("keep MLS state in the store") with #405 and
  #409 (load listed conversations / GroupV3 at open) lets a restarted member rejoin the same group.
  Remove the fallback once a chat_module release ships them with LIBCHAT_PERSISTENCE_ENABLED=true
  (0.4.1 pins libchat 25f062ab with it false).

## Proposals in the chat

"Draft a proposal from this chat" sends the chat and the document to the sender's AI, in their own AI
chat, where they can refine it. **Post to team chat** then sends the edits to the group as one message:
`fileverse-proposal/v1\n` + JSON `{ by, text, edits: [{ find, replace, why }] }`, at most 12 000 characters.
Everyone sees it as a card with the edits, **Apply** per edit and **Apply all**. Applying changes the
open shared draft, so the change reaches the others like typing. The chat is told
"<name> applied n of m edits from <who>'s proposal." Which edits you applied is kept on this
device only. In the transcript sent to an AI, a proposal is summarised, not pasted as JSON.

## Documents opened from Logos Chat (core 0.23.0, view 0.27.7)

A Logos Chat build (chat_ui_persist, jimmy's test) can turn a group conversation into a shared
document. It calls fileverse_core; the contract is in docs/contracts/fileverse_core.lidl:

- `open_chat_doc(convo_id, title, chat_module)` → `{ ok, draftId, joinId }`. Creates a Reflection
  note titled `title` and a draft linked to it. The draft's chat is **bound** to `convo_id` in
  `chat_module` ("chat_module" or "chat_module_persist"). `joinId` is the note id.
- `join_chat_doc(join_id, convo_id, chat_module, title)` → `{ ok, draftId }`. For the other
  members: joins the note (`join_id`, also accepted as `something:<id>`), or reuses a draft
  already linked to it, and binds the chat the same way. `title` names the draft when the
  note's name hasn't arrived yet.
- `take_open_request()` → `{ ok, draftId }`. The view polls it every 2 s. The last open or join
  leaves a mark there; the view opens that draft with its team chat panel, turning team chat
  on if it was off.

**Since view 0.27.8 the hand-off is an intent**, so the Chat app needs no dependency on
fileverse_core. fileverse_ui provides `chat.group.open` (`handoff: true`), with params `convo_id`
and `chat_module` required, and `title` and `join_id` optional. Without `join_id` it calls
open_chat_doc; with it, join_chat_doc. It then opens the draft with its team chat and answers
`{ draftId, joinId? }`, or fails with the core's error. Any chat app can raise it. The core calls
and the take_open_request poll stay for callers that use them; the intent handler clears the
open mark so the draft doesn't open twice.

A bound chat (`draft.chat = { convo, bound: true, module }`) is the conversation, not a group
Fileverse runs. Fileverse reads and sends there, and never creates a group, adds members or
starts a new one: membership belongs to the chat. If the conversation isn't on this device, or
is read-only after a restart, the panel says so. If Fileverse uses a different chat module than
the one the conversation is in, the panel says that too. chat_link keeps a bound chat bound.

## What leaves the device

- Your chat address, to the editors of the note (in presence).
- Your messages, to the group (Logos Chat; end-to-end encrypted with MLS).
- Your display name: the chat registry's, which is public and permanent.
- With **Draft a proposal**:
  - the last 80 messages (at most 12 000 characters) of everyone in the chat go to the AI you
    picked in AI Gateway, with the document;
  - before that, a note goes to the group: "📎 *name* sent this chat to AI for a proposal".
  - A confirm dialog says this first.

## The core side

`chat_call(method, argsJson)` forwards an allow-listed chat_module call:
- The calls: `init`, `status`, `get_address`, `get_display_name`, `create_group_conversation`,
  `add_group_members`, `list_conversations`, `get_messages`, `list_group_members`, `send_message`.
- How it runs: on its own thread, with a 20 s timeout. It returns `{ok, value}` or `{ok:false, error}`.
- It cannot be used to delete, rename or read other conversations' debug data.
- chat_module is shared with the Chat app (one per Basecamp): the group also shows there, and
  deleting it there deletes it here.

`chat_link(draftId, convoId)` stores `{convo, since}` on the draft.

## Limits (chat_module 0.4.1)

- An add applies about 2 minutes later: "Adding … (about 2 minutes)".
- There is no removal or leaving: someone who stops editing stays in the group.
- After a restart, every conversation is `history_only` until someone re-adds you.
- `init` needs the contact registry (https://devnet.chat-kc.logos.co).
- On logos.test, sending needs an RLN membership.
- The Delivery node is shared, so whichever module starts it first chooses its network.
- Desktop only.

## Testing

Harness modes (`tools/qml-harness/run.sh MODE OUT.png`):
- `team`: a live group, a send;
- `teamnew`: creates the group;
- `teamnone`: chat_module missing;
- `teamoff`: not turned on;
- `teampropose`: confirm, the note to the group, the AI chat's cards.

Real runs and the libchat findings are in [TESTING.md](TESTING.md).
