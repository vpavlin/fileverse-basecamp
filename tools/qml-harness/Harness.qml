// Offscreen render check for fileverse_ui/Main.qml.
// A mock `logos` (an id in this context, which the loaded view's context inherits)
// answers the core calls from fixtures. Arguments after "--": MODE [N] OUT.png with
// MODE one of doc | slides | sheet | error | settings | portal | import | edit | editslides | wysiwyg | slidecols.
import QtQuick
import QtQuick.Window

Window {
    id: win
    width: Number(Qt.application.arguments.filter(function (a) { return /^--w=/.test(a) }).map(function (a) { return a.substring(4) })[0] || 1200)
    height: Number(Qt.application.arguments.filter(function (a) { return /^--h=/.test(a) }).map(function (a) { return a.substring(4) })[0] || 800)
    visible: true

    readonly property var args: Qt.application.arguments.slice(Qt.application.arguments.indexOf("--") + 1)
    // MODE or MODE-light / MODE-dark: the paper colours to show
    property string mode: String(args[0]).replace(/-(light|dark)$/, "").replace("chatstream-end", "chatstream")
    property string paperArg: (String(args[0]).match(/-(light|dark)$/) || [null, "basecamp"])[1]
    property int slideAt: args.length > 2 ? parseInt(args[1]) : 0
    property var docJson: null
    property var lastJob: ""
    property var chatRequests: []
    property var turns: []
    property bool lastStructured: false
    property var prefs: (String(Qt.application.arguments.slice(Qt.application.arguments.indexOf("--") + 1)[0]).indexOf("pinname") === 0 ? { pinName: "alice" }
                         : /^team(?!off)/.test(String(Qt.application.arguments.slice(Qt.application.arguments.indexOf("--") + 1)[0])) ? { teamChat: true, fvdocName: "Václav" } : ({}))
    // team chat (libchat): my address, a peer's, the group, what was sent
    // teamjoin: a lower peer runs another group for this document; teamstuck: the peer is a member
    // but its installation changed, so re-adds do not bring it back
    readonly property string teamMe: mode === "teamjoin" ? "44".repeat(32) : "11".repeat(32)
    readonly property string teamPeer: "22".repeat(32)
    property var teamSent: []
    property string openReq: mode === "teambound" ? "abc123" : ""
    property var teamAdds: []
    property int polls: 0
    property var pinned: null
    property int pinPolls: 0
    readonly property string chatReply: "Two small changes would make it clearer:\n\n```edit\n<<<<<<< FIND\n- Logos Storage\n=======\n- Logos Storage (backups)\n>>>>>>> REPLACE\n```\n\n```edit\n<<<<<<< FIND\nWe go **self-sovereign**\n=======\nWe go fully **self-sovereign**\n>>>>>>> REPLACE\n```"

    QtObject {
        id: logos
        signal moduleEventReceived(string moduleName, string eventName, var data)
        // intents this view provides (chat.group.open)
        signal intentRequested(string requestId, string intent, var params, string requesterName)
        function respond(requestId, ok, data, error) { console.log("RESPOND", requestId, ok, JSON.stringify(data), error) }
        function onModuleEvent(m, e) {}
        function callModule(module, method, args) { return JSON.stringify(win.answer(method, args)) }
        function callModuleAsync(module, method, args, cb, timeout) {
            Qt.callLater(function () { cb(JSON.stringify(win.answer(method, args))) })
        }
        // Basecamp's intents (AI Gateway's ai.ask): "aiunavail" = not installed
        function request(intent, params, cb) {
            console.log("REQUEST", intent, JSON.stringify(params).substring(0, 400))
            if (win.mode === "aiunavail") { Qt.callLater(function () { cb({ ok: false, error: "unavailable" }) }); return }
            if (intent === "ai.session") {
                console.log("SESSION title=" + params.title + " document=" + String(params.document).length + " system=" + String(params.system).length)
                if (win.mode === "chatstateless") { Qt.callLater(function () { cb({ ok: false, error: "unavailable" }) }); return }
                Qt.callLater(function () { cb({ ok: true, data: Object.assign({ sessionId: "s1", model: "llama-3.3-70b", connector: "venice", privacy: "no-retention" },
                    win.mode === "chatprovider" ? { provider: "other_ai_core", api: "ai-session/1" } : win.mode === "chatnames" ? { model: "routstr_core/qwen/x", modelName: "qwen/x", connector: "routstr_core", connectorName: "Routstr", privacy: "standard" } : win.mode === "chatapi" ? { provider: "other_ai_core", api: "ai-session/2" } : {}) }) })
                return
            }
            if (intent === "ai.chat") {
                win.chatRequests.push(params.messages)
                var reply = "Two small changes would make it clearer:\n\n```edit\n<<<<<<< FIND\n- Logos Storage\n=======\n- Logos Storage (backups)\n>>>>>>> REPLACE\n```\n\n```edit\n<<<<<<< FIND\nWe go **self-sovereign**\n=======\nWe go fully **self-sovereign**\n>>>>>>> REPLACE\n```"
                Qt.callLater(function () { cb({ ok: true, data: { text: reply, model: "llama-3.3-70b", connector: "venice", privacy: "no-retention", usage: {} } }) })
                return
            }
            Qt.callLater(function () { cb({ ok: true, data: { text: "```markdown\nLogos plan, **without servers**\n```", model: "llama-3.3-70b", connector: "venice", privacy: "no-retention", usage: {} } }) })
        }
    }

    function fvState() {
        if (win.mode === "fvdocreal") { var x = new XMLHttpRequest(); x.open("GET", "file:///tmp/fvreal.json", false); x.send(); var st = JSON.parse(x.responseText); st.me = { key: st.owner, role: "owner" }; st.unreadable = 0; return st }
        var V = "e49f8bda3dcb787c1111111111111111111111111111111111111111111111aa", A = "8d61e1b6cd8222da2222222222222222222222222222222222222222222222bb", R = "37c6adfade5d80fc3333333333333333333333333333333333333333333333cc"
        var st = {
            title: "Logos Circles research", owner: V, settings: { authorMayDecide: false },
            participants: [{ key: V, role: "owner", name: "vaclav", kind: "person" }, { key: A, role: "author", name: "research-agent", kind: "agent" }, { key: R, role: "reviewer", name: "review-agent", kind: "agent" }],
            head: { id: "6593d6d65f", author: A, at: Date.now() - 600000, message: "applied the reviewer's wording", parent: "r1" },
            markdown: "# Logos Circles\n\nLogos is a modular, privacy-first technology stack.\n\nThere are 60 active Circles in 39 countries.\n\nCircles meet monthly.\n",
            forks: [], revisions: [{ id: "r1", author: A, at: Date.now() - 3600000, message: "first draft" }, { id: "6593d6d65f", author: A, at: Date.now() - 600000, message: "applied the reviewer's wording" }],
            threads: [
                { id: "843b20d5bf", type: "suggest", author: R, status: "accepted", find: "Logos is a stack.", replace: "Logos is a modular, privacy-first technology stack.", why: "too vague", inHead: false, replies: [], decision: { verdict: "accepted", by: V, reason: "yes" } },
                { id: "4b1d7e6399", type: "comment", author: R, status: "open", quote: "Circles meet monthly.", text: "Source? The handbook says it varies by Circle.", inHead: true, replies: [{ author: A, text: "Fair: I'll check the handbook." }], decision: null },
                { id: "41b1027e3e", type: "suggest", author: R, status: "open", find: "There are 60 active Circles in 39 countries.", replace: "Logos lists 60 active Circles in 39 countries (as of December 2026).", why: "date the number", inHead: true, replies: [], decision: null }],
            ignored: [], me: { key: V, role: win.mode === "fvdocreviewer" ? "reviewer" : "owner" }, unreadable: 0 }
        if (win.fvMore) st.threads.push({ id: "new1", type: "comment", author: R, status: "open", quote: "Circles meet monthly.", text: "Second look: still no source.", inHead: true, replies: [], decision: null })
        return st
    }
    function draft() {
        var md = "# Logos plan\n\nWe go **self-sovereign**: [Logos](https://logos.co).\n\n## Steps\n\n- IPFS node module\n- Logos Storage\n  - copy blocks\n\n1. edit\n2. publish\n\n> no servers\n\n```\nfvbc://ipfs/bafk…\n```\n\n| what | where |\n|---|---|\n| blocks | IPFS + Storage |\n"
        return { id: "abc123", title: "Logos plan", markdown: md, sourceUrl: "", preview: win.previewOf(), published: (mode === "edit" || (mode.indexOf("pin") === 0 && mode !== "pinname")) ? { link: "fvbc://ipfs/bafkreiexample#key=k", at: 1792700000000 } : null, pinned: win.pinned,
                 reflection: (mode === "shared" || mode === "sharedmd" || mode === "sharedcatchup" || mode.indexOf("team") === 0) ? { id: "ab".repeat(32) } : undefined,
                 // teambound: a draft the Logos Chat app made for its conversation "bound1"
                 chat: mode === "teambound" || mode === "teamintent" ? { convo: "bound1", bound: true, module: "chat_module", since: 1 } : undefined }
    }
    function previewOf() {
        var b = [
            { t: "h1", html: "Logos plan", text: "Logos plan" },
            { t: "p", html: "We go <b>self-sovereign</b>: <a href=\"https://logos.co\">Logos</a>. Drafts live in <code>~/.local/share/Logos/drafts</code>.", text: "We go self-sovereign: Logos." },
            { t: "h2", html: "Steps", text: "Steps" },
            { t: "li", html: "IPFS node module", text: "IPFS node module" },
            { t: "li", html: "Logos Storage", text: "Logos Storage" },
            { t: "li", depth: 1, html: "copy blocks", text: "copy blocks" },
            { t: "oli", num: 1, html: "edit", text: "edit" },
            { t: "oli", num: 2, html: "publish", text: "publish" },
            { t: "p", quote: true, html: "no servers", text: "no servers" },
            { t: "code", html: "", text: "fvbc://ipfs/bafk…" },
            { t: "table", html: "", text: "", rows: [["what", "where"], ["blocks", "IPFS + Storage"]] }
        ]
        return [{ id: "default", name: "Tab 1", depth: 0, blocks: b, slides: [{ kind: "title", blocks: [0] }, { kind: "content", blocks: [1] }, { kind: "content", blocks: [2, 3, 4, 5, 6, 7, 8] }, { kind: "content", blocks: [9, 10] }] }]
    }

    function answer(method, args) {
        if (method === "chat_load") return { ok: true, chat: null }
        if (method === "ai_call") {
            var pl = JSON.parse(args[1])
            var aa = Array.isArray(pl) ? pl : pl.args
            console.log("AICALL", args[0], "provider=" + (Array.isArray(pl) ? "(bare array)" : pl.provider))
            if (args[0] === "sessionChat") {
                var t = JSON.parse(aa[1]); win.turns.push(t)
                // as AI Gateway: a turn needs a message (or messages ending in a non-empty user message)
                var lastU = t.messages ? t.messages[t.messages.length - 1] : null
                if (!(t.message && String(t.message).trim()) && !(lastU && lastU.role === "user" && String(lastU.content).trim())) {
                    console.log("BAD TURN: no message", JSON.stringify(t).substring(0, 200))
                    return { ok: false, code: "bad_request", error: "the turn needs a message" }
                }
                console.log("TURN", aa[0], JSON.stringify(Object.keys(t)), t.messages ? t.messages.length + " messages" : "", t.document ? "document " + t.document.length : "no document", "| context:", JSON.stringify(String(t.context || "").substring(0, 60)), "| schema:", !!t.responseFormat, "| reset:", !!t.resetHistory)
                // mode chatprose: the provider refuses the schema (the job errors)
                win.lastStructured = !!t.responseFormat
                return { ok: true, jobId: "job" + win.turns.length }
            }
            // mode chatdelta: AI Gateway 0.1.10's jobDelta, the answer in 40 pieces; other modes: an older core refuses it
            if (args[0] === "jobDelta") {
                if (win.mode !== "chatdelta") return { ok: false, error: "not an AI Gateway call Fileverse makes: jobDelta" }
                var fullD = JSON.stringify({ reply: "Streamed by delta: ünïcödé ✓ \"quoted\" line.", edits: [{ find: "- Logos Storage", replace: "- Logos Storage (backups)", why: "Says what Storage is for." }] })
                win.polls++
                var since = parseInt(aa[1]); var upto = Math.min(fullD.length, Math.round(fullD.length * win.polls / 40))
                // positions in JS chars here stand in for the byte counts: the view only hands them back
                if (win.polls > 1) console.log("DPARTIAL", win.polls - 1, JSON.stringify(view.item.chatPartial).substring(0, 120))
                if (upto >= fullD.length) return { ok: true, state: "done", done: true, offset: since, delta: fullD.substring(since), length: fullD.length, model: "m" }
                return { ok: true, state: "running", done: false, offset: since, delta: fullD.substring(since, upto), length: upto }
            }
            if (args[0] === "job") {
                if (win.mode === "chatdelta") { console.log("JOB called after delta, polls=" + win.polls); return { state: "done", text: JSON.stringify({ reply: "Streamed by delta: ünïcödé ✓ \"quoted\" line.", edits: [{ find: "- Logos Storage", replace: "- Logos Storage (backups)", why: "Says what Storage is for." }] }), model: "llama-3.3-70b", connector: "venice", privacy: "no-retention" } }
                if (win.mode === "chatstream") {
                    // the answer arrives in 40 pieces, one per poll (~14 s): the screenshot is mid-stream
                    var full = JSON.stringify({ reply: "Here is a longer answer, so you can watch it arrive.\n\n- First, the \"title\" could say what the plan is for.\n- Second, the steps could be numbered.\n- Third, ünïcödé ✓ and a tab\there.\n\nTwo edits follow.", edits: [
                        { find: "- Logos Storage", replace: "- Logos Storage (backups)", why: "Says what Storage is for." },
                        { find: "We go **self-sovereign**", replace: "We go fully **self-sovereign**", why: "Stronger opening." } ] })
                    win.polls++
                    var it = view.item
                    if (win.polls > 1) console.log("PARTIAL", win.polls - 1, JSON.stringify(it.chatPartial).substring(0, 200))
                    if (win.polls < 40) return { state: "running", text: full.substring(0, Math.round(full.length * win.polls / 40)) }
                    return { state: "done", text: full, model: "llama-3.3-70b", connector: "venice", privacy: "no-retention" }
                }
                if (win.mode === "chatlinks") return { state: "done", text: JSON.stringify({ reply: "I checked. Logos's own Active Circles page (https://logos.co/active-circles) lists 60 active Circles in 39 countries.\nThe Logos Circles handbook (https://circles.logos.co/readme/about-logos-circles/what-is-logos) supports the core of my earlier answer.\nSources: https://logos.co/active-circles, https://forum.logos.co/c/meetups/6, [the blog](https://blog.logos.co/article/logos-circles)", edits: [] }), model: "agent", connector: "doc-64ee9d30", privacy: "standard" }
                if (win.lastStructured && win.mode === "chatprose") return { state: "error", error: "provider: response_format not supported" }
                if (win.lastStructured && win.mode === "chatbadjson") return { state: "done", text: "Sure! Here you go: " + win.chatReply, model: "m" }
                if (win.mode === "chatnames") return { state: "done", text: JSON.stringify({ reply: "Named answer.", edits: [] }), model: "routstr_core/qwen/x", modelName: "qwen/x", connector: "routstr_core", connectorName: "Routstr", node: "Cypherpunk", privacy: "standard" }
                if (win.lastStructured) return { state: "done", text: JSON.stringify({ reply: "Two small changes would make it clearer:", edits: [
                    { find: "- Logos Storage", replace: "- Logos Storage (backups)", why: "Says what Storage is for." },
                    { find: "We go **self-sovereign**", replace: "We go fully **self-sovereign**", why: "Stronger opening." } ] }), model: "llama-3.3-70b", connector: "venice", privacy: "no-retention" }
                return { state: "done", text: win.chatReply, model: "llama-3.3-70b", connector: "venice" }
            }
            if (args[0] === "closeSession") { console.log("CLOSE", aa[0]); return { ok: true } }
            return { ok: false, error: "?" }
        }
        if (method === "chat_save") return { ok: true }
        if (method === "set_pref") { var np = JSON.parse(JSON.stringify(win.prefs)); np[args[0]] = JSON.parse(args[1]); win.prefs = np; console.log("SET_PREF", args[0], args[1]); return { ok: true, prefs: Object.assign({ paper: win.paperArg }, win.prefs) } }
        if (method === "snapshot") return { ok: true, prefs: Object.assign({ paper: win.paperArg }, win.prefs), version: "0.3.0", rpc: "eth_rpc_module (chain 100)", gateways: ["https://gateway.pinata.cloud"], storedBlocks: 6,
            node: { api: "", gateway: "" },
            recent: [ { url: "x", portal: "0x81fb962e2088De6925AffA4E068dd3FAF3EFE163", fileId: 57, title: "Fileverse Agents SDK - Docs 💛", kind: "ddoc", kept: ["a"], inStorage: ["a"] },
                      { url: "fvbc://ipfs/b#key=k", layout: "logos", title: "Logos plan", kind: "ddoc" },
                      { url: "fvown://0x2222222222222222222222222222222222222222/1", portal: "0x2222222222222222222222222222222222222222", fileId: 1, title: "Budget <b>2026</b>", kind: "dsheet" } ],
            portals: [ { portal: "0x2222222222222222222222222222222222222222", kind: "ec", source: "docs.fileverse.io", hasPq: false }, { portal: "0x3333333333333333333333333333333333333333", kind: "legacy", source: "docs.fileverse.io" } ],
            drafts: [ { id: "abc123", title: "Logos plan", updatedAt: 1792700000000, link: "fvbc://x", publishedAt: 1792700000000 }, { id: "d2", title: "Notes", updatedAt: 1792690000000, shared: true, reflection: "ab" } ] }
        if (method === "node_status") return { ok: true, reachable: true, source: "ipfs_module", peers: 43, pins: 12, repoSize: 52428800, api: "http://127.0.0.1:40263", gateway: "http://127.0.0.1:34231", peerId: "12D3KooWHeYVZC3hgJsXByFqD2tnVPdbhEfHt8rzJbXh5" }
        if (method === "storage_status") return { ok: true, available: true, peerId: "16Uiu2…" }
        if (method === "open_chat_doc" || method === "join_chat_doc") { console.log("CORE", method, JSON.stringify(args)); return args[1] === "bad" || args[0] === "bad" ? { ok: false, error: "not a chat conversation id" } : { ok: true, draftId: "abc123", joinId: method === "open_chat_doc" ? "ab".repeat(32) : undefined } }
        if (method === "take_open_request") { var tr = win.openReq; win.openReq = ""; return { ok: true, draftId: tr } }
        if (method === "draft_get" || method === "draft_save" || method === "draft_save_rich" || method === "draft_create") return { ok: true, draft: win.draft() }
        // A crude stand-in for the core's Markdown -> HTML (the real one is tested in Rust).
        if (method === "rich_html") return { ok: true, html: String(args[0]).split("\n\n").map(function (b) {
            var m = b.match(/^(#{1,3}) (.*)/)
            if (m) return "<h" + m[1].length + ">" + m[2] + "</h" + m[1].length + ">"
            if (/^[-\d]/.test(b)) return "<ul>" + b.split("\n").map(function (l) { return "<li>" + l.replace(/^\s*(-|\d+\.) (\[[ x]\] )?/, "") + "</li>" }).join("") + "</ul>"
            if (/^> /.test(b)) return "<blockquote><p>" + b.substring(2) + "</p></blockquote>"
            return "<p>" + b.replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>") + "</p>"
        }).join("") }
        if (method === "rich_kind") return { ok: true, kind: "h1" }
        if (method === "image") return { ok: true, jobId: "jimg" }
        // reflection_core, as fileverse_core passes it through (reflection_call)
        if (method === "reflection_call") {
            var rm = args[0], ra = JSON.parse(args[1] || "[]")
            var cur = { id: "ab".repeat(32), name: "Logos plan", text: win.draft().markdown, version: 3, online: ["b0b", "a11"],
                        chatAddresses: mode.indexOf("team") === 0 ? { b0b: JSON.stringify({ addr: win.teamPeer, convo: mode === "teamnew" ? "" : mode === "teamstuck" || mode === "teampersist" ? "theirs1" : "c0ffee", live: mode !== "teamnew" }),
                                                             a11: JSON.stringify({ addr: "33".repeat(32), convo: "", live: false }) } : undefined,
                        cursors: [ { author: "b0b", pos: 12, anchor: 12 }, { author: "a11", pos: 60, anchor: 60 } ],
                        delivery: { unpublished: false, catchingUp: false, loroPending: mode === "sharedcatchup", waiting: 0, peersMissingOurs: [] } }
            var st = { ok: true, me: "me", transport: { status: "Logos: Connected" }, syncMode: "logos",
                       settings: { shareCursor: true, networks: mode === "sharedold" ? undefined : "both" },
                       docs: [ { id: "ab".repeat(32), name: "Logos plan", online: 2 } ] }
            if (rm === "state") { if (ra[0]) st.current = cur; return st }
            if (rm === "set_text") { cur.version = 4; cur.editVersion = 4; return { ok: true, current: cur } }
            if (rm === "set_settings") return { ok: true, settings: st.settings }
            if (rm === "set_chat_address") { console.log("ADVERTISE", ra[1]); return { ok: true } }
            return { ok: true }
        }
        if (method === "chat_call") {
            var cm = args[0], ca = JSON.parse(args[1] || "[]")
            if (mode === "teamnone") return { ok: false, error: "chat_module is not installed" }
            if (cm === "init") return { ok: true, value: true, module: mode === "teampersist" ? "chat_module_persist" : "chat_module" }
            if (cm === "get_address") return { ok: true, value: win.teamMe }
            if (cm === "set_display_name") { console.log("SET_NAME", JSON.stringify(ca)); return { ok: true, value: true } }
            if (cm === "status") return { ok: true, value: { delivery_state: "online" } }
            if (cm === "get_display_name") return { ok: true, value: ca[0] === win.teamPeer ? "Bob" : "" }
            if (cm === "list_conversations") return { ok: true, value: mode === "teamnew" ? [] : mode === "teambound" || mode === "teamintent" ? [ { convo_id: "bound1", kind: "group", name: "Design chat", description: "", history_only: false, last_activity_ms: 1, message_count: 3 } ] : [ { convo_id: mode === "teamjoin" ? "mine99" : "c0ffee", kind: "group", name: "Logos plan", description: view.item.teamTag, history_only: false, last_activity_ms: 1, message_count: 3 } ] }
            if (cm === "get_messages") return { ok: true, value: [
                { from_self: false, sender: win.teamPeer, content: "Should Storage be described as backups?", timestamp_ms: 1792700000000 },
                { from_self: true, content: "Yes, and say the IPFS node is optional.", timestamp_ms: 1792700060000 },
                { from_self: false, sender: win.teamPeer, content: "Agreed. Let's ask the AI for a proposal.", timestamp_ms: 1792700120000 } ].concat(mode === "teamprop" ? [
                { from_self: false, sender: win.teamPeer, timestamp_ms: 1792700150000, message_id: "p1", content: "fileverse-proposal/v1\n" + JSON.stringify({ by: "Bob", text: "Two changes from the chat: Storage as backups, and a stronger opening.",
                    edits: [ { find: "- Logos Storage", replace: "- Logos Storage (backups)", why: "Says what Storage is for." }, { find: "We go **self-sovereign**", replace: "We go fully **self-sovereign**", why: "Stronger opening." } ] }) } ] : []).concat(win.teamSent.map(function (t) { return { from_self: true, content: t, timestamp_ms: 1792700200000 } })) }
            if (cm === "list_group_members") return { ok: true, value: [ { address: win.teamMe, pending: false }, { address: win.teamPeer, pending: false } ] }
            if (cm === "add_group_members") { console.log("ADD_MEMBERS", JSON.stringify(ca)); return { ok: true, value: true } }
            if (cm === "create_group_conversation") { console.log("CREATE_GROUP", JSON.stringify(ca)); return { ok: true, value: "newconvo" } }
            if (cm === "send_message") { console.log("SEND", JSON.stringify(ca)); var ts = win.teamSent.slice(); ts.push(ca[1]); win.teamSent = ts; return { ok: true, value: "m1" } }
            return { ok: false, error: "unmocked " + cm }
        }
        if (method === "chat_link") { console.log("CHAT_LINK", args[1]); return { ok: true } }
        if (method === "diagram") return { ok: true, jobId: args[0].indexOf("BROKEN") >= 0 ? "jdiagbad" : "jdiag" }
        if (method === "fvdoc_open") { console.log("FVDOC_OPEN", args[0]); return { ok: true, jobId: "jfvopen" } }
        if (method === "fvdoc_post") { console.log("FVDOC_POST", args[1]); return { ok: true, jobId: "jfvpost" } }
        if (method === "fvdoc_apply") { console.log("FVDOC_APPLY", args[1]); return { ok: true, jobId: "jfvpost" } }
        if (method === "fvdoc_revision") { return { ok: true, jobId: "jfvrev" } }
        if (method === "job" && args[0] === "jfvopen") return { ok: true, state: "done", result: win.fvState() }
        if (method === "job" && args[0] === "jfvpost") return { ok: true, state: "done", result: { id: "abc123", counted: true, rev: "r3" } }
        if (method === "job" && args[0] === "jfvrev") return { ok: true, state: "done", result: { markdown: "# Logos Circles\n\nLogos is a stack.\n", diff: "+ Logos is a modular, privacy-first technology stack.\n- Logos is a stack.\n" } }
        if (method === "pin_identity") return { ok: true, key: "5f1c0a7e".repeat(8), nameEntry: "logos-pin.key", hub: { key: "cabe0c21", storagePeer: "16Uiu2HAmKRR", storageAddr: "/ip4/128.140.55.128/tcp/8499" } }
        if (method === "pin_keep") { console.log("PIN_KEEP", args[0]); return { ok: true, jobId: "jpin" } }
        if (method === "job" && args[0] === "jpin") {
            win.pinPolls++
            if (win.pinPolls < 3) return { ok: true, state: "pending", progress: "Waiting for the public cache to copy it (while this Basecamp stays online)…" }
            var res = win.mode === "pinrefused" ? { state: "refused", why: "unknown key", kept: [], until: null }
                    : win.mode === "pinnamerefused" ? { state: "refused", why: "key not on name", kept: [], until: null, name: "alice" }
                                                : { state: "kept", why: "", kept: ["zDvZ1", "zDvZ2"], until: 1798600000000 }
            win.pinned = { state: res.state, why: res.why, until: res.until, at: Date.now(), link: "fvbc://ipfs/bafkreiexample#key=k" }
            return { ok: true, state: "done", result: res }
        }
        if (method === "job") {
            var id = args[0]
            if (id === "jimg") return { ok: true, state: "done", result: { ok: true, dataUri: win.samplePng } }
            // an SVG as the core draws it (a flowchart, Logos dark colours)
            if (id === "jdiag") return { ok: true, state: "done", result: { ok: true, fileUrl: String(Qt.resolvedUrl("diagram.svg")), width: 736, height: 245 } }
            if (id === "jdiagbad") return { ok: true, state: "failed", error: "not a diagram this renderer knows: parse error" }
            if (mode === "error") return { ok: true, state: "failed", error: "the link key does not open this file (wrong or truncated link?)" }
            if (id === "jlist") return { ok: true, state: "done", result: { ok: true, portal: "0x2222222222222222222222222222222222222222", files: [
                { fileId: 3, title: "Meeting notes", kind: "ddoc", updatedAt: 1792700000000, url: "fvown://0x2222222222222222222222222222222222222222/3" },
                { fileId: 2, kind: "ddoc", error: "locked with Fileverse's post-quantum scheme, whose library is not public; open it with a share link instead", url: "u" },
                { fileId: 1, title: "Budget 2026", kind: "dsheet", updatedAt: 1792600000000, url: "u1" },
                { fileId: 0, title: "First doc", kind: "ddoc", url: "u0" } ] } }
            return { ok: true, state: "done", elapsedMs: 900, result: mode === "sheet" ? win.sheetDoc() : win.docJson }
        }
        if (method === "list_portal") return { ok: true, jobId: "jlist" }
        if (method === "portal_files") return { ok: true, portal: "0x2222222222222222222222222222222222222222", listedAt: Date.now(), backup: { "3": { local: true, ipfs: true, storage: true }, "1": { local: true, ipfs: true, storage: false } },
            files: [ { fileId: 3, title: "Meeting notes", kind: "ddoc", updatedAt: 1792700000000, url: "u3", cids: ["a","b",""] }, { fileId: 2, kind: "ddoc", error: "locked with Fileverse's post-quantum scheme, whose library is not public; open it with a share link instead", url: "u" },
                     { fileId: 1, title: "Budget 2026", kind: "dsheet", updatedAt: 1792600000000, url: "u1" }, { fileId: 0, title: "First doc", kind: "ddoc", url: "u0" } ] }
        if (method === "open") return { ok: true, jobId: "j1" }
        return { ok: true }
    }

    function sheetDoc() {
        var rows = [["Item", "Cost", "Note"]]
        for (var i = 1; i < 40; i++) rows.push(["Row " + i, "$" + (i * 1.5).toFixed(2), i % 3 === 0 ? "<img src=x>" : ""])
        return { ok: true, kind: "dsheet", title: "Budget 2026", layout: "v3", portal: "0x1111111111111111111111111111111111111111", fileId: 7,
                 provenance: { steps: ["read files(7)"], blobs: [] },
                 sheets: [ { name: "Budget", rows: rows, rowCount: 40, colCount: 3, truncated: false }, { name: "Notes", rows: [["a"]], rowCount: 1, colCount: 1, truncated: false } ] }
    }

    Loader {
        id: view
        anchors.fill: parent
        source: Qt.resolvedUrl("../../fileverse_ui/Main.qml")
        onStatusChanged: if (status === Loader.Error) { console.log("LOAD ERROR"); Qt.exit(2) }
        onLoaded: Qt.callLater(function () {
            var it = item
            it.showDetails = (win.mode === "doc")
            it.showSettings = (win.mode === "settings" || win.mode === "pinname" || win.mode === "aiprompts" || win.mode === "aipromptedit" || win.mode === "pinsettings")
            if (win.mode === "aiprompts" || win.mode === "aipromptedit") promptTimer.start()
            if (win.mode === "portal") { it.section = "files"; it.showPortal("0x2222222222222222222222222222222222222222") }
            else if (win.mode === "localfiles") { it.section = "files"; it.showPortal("") }
            else if (win.mode === "import") { it.section = "files"; it.mode = "import" }
            else if (win.mode === "confirmdel") { it.section = "drafts"; it.openDraft("abc123"); Qt.callLater(function () { it.confirm("Delete “Logos plan”?", "It is deleted from this device, with its AI chat. This cannot be undone. The published copy stays where it was published.", "Delete", function () { console.log("DELETED") }) }) }
            else if (win.mode === "fvdoc" || win.mode === "fvdocreal" || win.mode === "fvdocauto" || win.mode === "fvdocrevs" || win.mode === "fvdocpeople" || win.mode === "fvdocreviewer" || win.mode === "fvdocpanel") {
                it.openFvdoc("fvdoc:dir:/tmp/x#key=AAAA")
                if (win.mode === "fvdocpanel") Qt.callLater(function () { Qt.callLater(function () { it.fvPanelPage = true }) })
                fvTabTimer.start()
            }
            else if (win.mode === "pin" || win.mode === "pinrefused" || win.mode === "pinbusy" || win.mode === "pinnamerefused") { it.section = "drafts"; it.openDraft("abc123"); Qt.callLater(function () { Qt.callLater(function () { it.pinDraft() }) }) }
            else if (win.mode === "edit" || win.mode === "editslides" || win.mode === "wysiwyg" || win.mode === "shared" || win.mode === "sharedcatchup" || win.mode === "sharedmd" || win.mode === "editmd" || win.mode === "editai" || win.mode === "editaiapply" || win.mode === "editmdai" || win.mode === "aiunavail" || win.mode === "chat" || win.mode === "chatmd" || win.mode === "chatapply" || win.mode === "chatstateless" || win.mode === "chatprose" || win.mode === "chatbadjson" || win.mode === "chatreset" || win.mode === "chatstream" || win.mode === "chatdelta" || win.mode === "chatprovider" || win.mode === "chatapi" || win.mode === "chatlinks" || win.mode === "chatnames" || win.mode.indexOf("team") === 0) {
                it.section = "drafts"; it.openDraft("abc123")
                if (win.mode === "sharedmd" || win.mode === "editmd" || win.mode === "editmdai" || win.mode === "chatmd") Qt.callLater(function () { it.setVisualEdit(false) })
                if (win.mode === "editai" || win.mode === "editaiapply" || win.mode === "editmdai" || win.mode === "aiunavail") aiTimer.start()
                if (win.mode === "chat" || win.mode === "chatmd" || win.mode === "chatapply" || win.mode === "chatstateless" || win.mode === "chatprose" || win.mode === "chatbadjson" || win.mode === "chatreset" || win.mode === "chatstream" || win.mode === "chatdelta" || win.mode === "chatprovider" || win.mode === "chatapi" || win.mode === "chatlinks" || win.mode === "chatnames") chatTimer.start()
                if (win.mode.indexOf("team") === 0) teamTimer.start()
            }
            else if (win.mode === "home" || it.showSettings) {}
            else it.open("https://docs.fileverse.io/0x81fb962e2088De6925AffA4E068dd3FAF3EFE163/57#key=abc")
        })
    }

    // a landscape picture standing in for a decrypted image
    readonly property string samplePng: "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="640" height="400"><rect width="640" height="400" fill="#2d6cdf"/><circle cx="470" cy="140" r="70" fill="#ffd34d"/><path d="M0 400 L220 180 L380 330 L470 250 L640 400 Z" fill="#1e8f5a"/></svg>')
    Component.onCompleted: {
        var xhr = new XMLHttpRequest()
        xhr.open("GET", Qt.resolvedUrl("doc.json"), false)
        xhr.send()
        win.docJson = JSON.parse(xhr.responseText)
        if (mode === "diagram" || mode === "diagramonly") {
            // an H2 with a diagram under it, then a diagram alone, then one that cannot be drawn
            var dt = win.docJson.tabs[0], m = dt.blocks.length
            dt.blocks.push({ t: "h2", html: "How the modules fit", text: "How the modules fit" })
            dt.blocks.push({ t: "code", lang: "mermaid", html: "", text: "flowchart LR\n  ui --> core" })
            dt.blocks.push({ t: "code", lang: "mermaid", html: "", text: "flowchart LR\n  ui --> core %% alone" })
            dt.blocks.push({ t: "code", lang: "mermaid", html: "", text: "BROKEN diagram" })
            dt.slides.push({ kind: "content", blocks: [m, m + 1] })
            dt.slides.push({ kind: "image", blocks: [m + 2] })
            dt.slides.push({ kind: "content", blocks: [m + 3] })
        }
        if (mode === "slidecols") {
            // dDocs' image beside text: an H2, then columns (text | image), align-right
            var t = win.docJson.tabs[0], n = t.blocks.length
            t.blocks.push({ t: "h2", html: "Image beside text", text: "Image beside text" })
            t.blocks.push({ t: "columns", layout: "align-right", text: "", cols: [
                [ { t: "p", html: "A column of text sits to the left of the picture, the way dDocs lays out a <b>two-column</b> block.", text: "x" },
                  { t: "li", html: "Columns are never split across slides", text: "x" },
                  { t: "li", html: "Images are decrypted locally", text: "x" } ],
                [ { t: "image", text: "", img: { cid: "bafkreitest", key: "k", nonce: "n", tag: "t", mime: "image/png" } } ] ] })
            t.slides.push({ kind: "content", blocks: [n, n + 1] })
        }
    }

    Timer {
        interval: 1800; running: win.mode === "slides" || win.mode === "editslides" || win.mode === "slidecols" || win.mode === "diagram" || win.mode === "diagramonly"
        onTriggered: {
            view.item.present()
            var to = win.mode === "slidecols" ? view.item.deck.length - 1
                   : win.mode === "diagram" ? view.item.deck.length - 3
                   : win.mode === "diagramonly" ? view.item.deck.length - 2 + win.slideAt : win.slideAt
            for (var i = 0; i < to; i++) view.item.nextSlide()
            if (win.mode === "slidecols") view.item.imageSrc({ cid: "bafkreitest" })
        }
    }
    // AI chat: open the panel, send a message; then apply the edits and send another; then report
    property bool fvMore: false
    Timer {
        id: fvTabTimer; interval: 800
        onTriggered: {
            var it = view.item
            if (win.mode === "fvdocrevs") { it.fvPanelRevisions = true; it.fvShowRevision({ id: "r1", author: "8d61e1b6cd8222da2222222222222222222222222222222222222222222222bb", at: 1, message: "first draft" }) }
            if (win.mode === "fvdocpeople") it.fvPanelSettings = true
            if (win.mode === "fvdocauto") { it.fvAutoRefresh(); console.log("SAME_STATE_CHECKED"); fvAutoTimer.start() }
        }
    }
    Timer {
        id: fvAutoTimer; interval: 2500
        onTriggered: {
            var it = view.item
            console.log("AFTER_SAME toast=[" + it.toast + "] threads=" + it.fvState.threads.length)
            win.fvMore = true; it.fvAutoRefresh(); fvAutoTimer2.start()
        }
    }
    Timer {
        id: fvAutoTimer2; interval: 2500
        onTriggered: { var it = view.item; console.log("AFTER_MORE toast=[" + it.toast + "] threads=" + it.fvState.threads.length) }
    }
    Timer {
        id: teamTimer; interval: 1500
        onTriggered: {
            if (win.mode === "teamintent") {
                logos.intentRequested("r1", "chat.group.open", { convo_id: "bound1", chat_module: "chat_module_persist", title: "Design chat" }, "chat_ui_persist")
                logos.intentRequested("r2", "chat.group.open", { convo_id: "bound1", chat_module: "chat_module", title: "Design chat", join_id: "doc:" + "ab".repeat(32) }, "chat_ui_persist")
                logos.intentRequested("r3", "chat.group.open", { convo_id: "bad", chat_module: "chat_module" }, "chat_ui_persist")
                logos.intentRequested("r4", "other.intent", {}, "x")
            } else if (win.mode !== "teambound") view.item.teamToggle()
            teamTimer2.start()
        }
    }
    Timer {
        id: teamTimer3; interval: 3000
        onTriggered: { var it = view.item; console.log("AI MSGS", JSON.stringify(it.chatMsgs.map(function (m) { return m.role + ":" + String(m.text).substring(0, 80) + " edits=" + ((m.edits || []).length) }))) }
    }
    Timer {
        id: teamTimer4; interval: 3500
        onTriggered: { var it = view.item; console.log("TEAM AFTER convo=" + it.teamConvo + " linked=" + it.teamLinked + " note=[" + it.teamNote + "]") }
    }
    Timer {
        id: teamTimer2; interval: win.mode === "teamnew" ? 17000 : 4000
        onTriggered: {
            var it = view.item
            console.log("TEAM mod=" + JSON.stringify(it.teamMod) + " convo=" + it.teamConvo + " msgs=" + it.teamMsgs.length + " members=" + it.teamMembers.length + " note=[" + it.teamNote + "] names=" + JSON.stringify(it.teamNames))
            if (win.mode === "team") { it.teamSend("Sending from the harness"); }
            if (win.mode === "teamprop") { var pm = it.teamMsgs.filter(function (x) { return x.message_id === "p1" })[0]; it.teamApplyProposal(pm, -1); console.log("APPLIED", JSON.stringify(it.teamApplied)) }
            if (win.mode === "teamstuck" || win.mode === "teampersist") { var hh = {}; hh[win.teamPeer] = 2; it.teamHeal = hh; it.teamLastAdd = 0; teamTimer4.start() }
            if (win.mode === "teampropose") { it.teamPropose(); var ca = it.confirmAsk; it.confirmAsk = null; ca.run(); teamTimer3.start() }
        }
    }
    Timer {
        id: chatTimer; interval: 1500
        onTriggered: { view.item.chatToggle(); view.item.chatSend("Can you make this clearer?"); chatTimer2.start() }
    }
    Timer {
        id: chatTimer2; interval: 1800
        onTriggered: {
            var it = view.item
            if (win.mode === "chatreset") { it.chatClear(); it.chatSend("Start over, please."); chatTimer3.start(); return }
            if (win.mode !== "chat" && win.mode !== "chatstream" && win.mode !== "chatdelta" && win.mode !== "chatlinks") {
                it.chatApplyAll(it.chatMsgs.length - 1)
                console.log("AFTER APPLY:", JSON.stringify(it.editorMarkdown().substring(0, 160)))
                console.log("EDIT STATES:", JSON.stringify(it.chatMsgs[it.chatMsgs.length - 1].edits.map(function (e) { return e.state })))
                it.chatSend("Thanks. And now?")
            }
            chatTimer3.start()
        }
    }
    Timer {
        id: chatTimer3; interval: 1500
        onTriggered: {
            win.chatRequests.forEach(function (msgs, n) {
                console.log("REQUEST " + (n + 1) + ": " + msgs.length + " messages; " + msgs.map(function (m) { return m.role + "(" + m.content.length + "):" + JSON.stringify(m.content.substring(0, 60)) }).join(" | "))
            })
            console.log("MSGS:", JSON.stringify(view.item.chatMsgs.map(function (m) { return m.role })))
            if (win.mode === "chatmd") { view.item.chatToggle() }
            console.log("SESSION STATE:", JSON.stringify(view.item.chatSession))
        }
    }
    Timer { id: aiPrint; interval: 400; onTriggered: console.log("AFTER REPLACE:", JSON.stringify(view.item.editorMarkdown().substring(0, 120))) }
    // AI prompts: change some, add an action, check what would be sent, reset one
    Timer {
        id: promptTimer; interval: 1200
        onTriggered: {
            var it = view.item
            var shorter = it.aiActions[2]
            it.aiSetPrompt("a:Shorter", shorter[1], "Make it tiny.")
            it.aiSetPrompt("system", it.aiSystem, "Answer like a pirate. Text only.")
            it.aiSetPrompt("translate", it.aiTranslateDefault, "Into {language}, please, word for word.")
            it.aiSetMine(-1, "Friendlier", "Make this friendlier.", "replace")
            it.aiSetMine(-1, "Shorter", "dup", "replace")
            it.aiSetPrompt("chat", it.chatRole, "You are a terse editor.")
            Qt.callLater(function () {
                console.log("ACTIONS", JSON.stringify(it.aiActionsNow))
                console.log("SYSTEM", it.aiSystemNow)
                console.log("TRANSLATE", it.aiTranslateNow)
                console.log("CHATSYS", it.chatSessionSystem.substring(0, 120))
                console.log("LEGACY", it.chatSystem.substring(0, 120))
                console.log("EDITED shorter=" + it.aiPromptEdited("a:Shorter", shorter[1]) + " clearer=" + it.aiPromptEdited("a:Clearer", it.aiActions[1][1]))
                it.aiSetPrompt("a:Shorter", shorter[1], shorter[1])
                Qt.callLater(function () {
                    console.log("AFTER RESET", JSON.stringify(win.prefs.aiPrompts))
                    if (win.mode === "aipromptedit") it.promptEdit = { key: "chat", title: "AI chat: who the AI is and how it talks", def: it.chatRole, text: it.aiPromptNow("chat", it.chatRole) }
                })
            })
        }
    }
    // AI: open the row, "Clearer" on the paragraph the cursor is in (the title), then maybe Replace
    Timer {
        id: aiTimer; interval: 1500
        onTriggered: {
            var it = view.item
            it.aiOpen = true
            it.aiRun("Clearer", "Rewrite this text to be clearer.", "target", "replace")
            if (win.mode === "editaiapply" || win.mode === "editmdai") Qt.callLater(function () { Qt.callLater(function () {
                it.aiApply("replace")
                aiPrint.start()
            }) })
            if (win.mode === "aiunavail") Qt.callLater(function () { Qt.callLater(function () { console.log("note:", it.aiNote, "| toast:", it.toast, "| error:", it.error) }) })
        }
    }
    Timer {
        interval: String(win.args[0]) === "chatstream-end" || win.mode === "chatdelta" ? 17000 : win.mode === "fvdocauto" ? 7500 : win.mode === "teamnew" ? 21000 : win.mode === "teampropose" ? 13000 : win.mode.indexOf("team") === 0 ? 8000 : win.mode.indexOf("chat") === 0 ? 6500 : 3500; running: true
        onTriggered: {
            if (String(win.args[0]) === "chatstream-end" || win.mode === "chatdelta") { var lm = view.item.chatMsgs[view.item.chatMsgs.length - 1]; console.log("FINAL", lm.role, JSON.stringify(lm.text), "edits:", JSON.stringify((lm.edits || []).map(function (e) { return e.why })), "partial:", JSON.stringify(view.item.chatPartial), "busy:", view.item.chatBusy) }
            if (win.mode === "slides" || win.mode === "editslides" || win.mode === "slidecols" || win.mode === "diagram" || win.mode === "diagramonly") {
                console.log("deck", view.item.deck.length, "slides; showing", view.item.slideIndex + 1, "kind", view.item.slide ? view.item.slide.kind : "-")
                console.log("slides:", JSON.stringify(view.item.deck.map(function (d) { return d.blocks })))
            }
            if (win.mode === "error") console.log("error shown:", view.item.error)
            if (win.mode === "edit") console.log("editor md chars:", view.item.draft ? view.item.draft.markdown.length : -1, "preview blocks:", view.item.blocks.length)
            view.grabToImage(function (r) { r.saveToFile(win.args.filter(function (a) { return !/^--[wh]=/.test(a) }).slice(-1)[0]); console.log("SAVED"); Qt.exit(0) })
        }
    }
}
