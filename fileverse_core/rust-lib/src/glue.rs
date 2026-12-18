//! Logos module glue for `fileverse_core` (rust-first authoring).
//!
//! The builder derives the `.lidl` from the `FileverseCoreModule` trait below
//! (`codegen.rust = { trait, source: "src/glue.rs" }`). Every method returns a
//! JSON string, `{ "ok": true, ... }` or `{ "ok": false, "error": "<sentence>" }`,
//! and never panics across the boundary.
//!
//! Anything that touches the network (opening, listing a portal, publishing,
//! copying to Logos Storage) runs as a job: the method returns `{ ok, jobId }`
//! at once, the view polls `job(id)` and also hears `job_changed`.
//!
//! Where things come from:
//!   - Gnosis: eth_rpc_module (the device-wide RPC registry; chain 100 is seeded
//!     there only where absent);
//!   - IPFS: the user's own node first (ipfs_module when installed, else the node
//!     set in Settings), then gateways; every block is hash-checked;
//!   - Logos Storage (storage_module, host-owned on Basecamp 0.3): blocks copied
//!     there are read back from it when IPFS has nothing, hash-checked the same way.
//!
//! Documents are addressed by URL everywhere: a share link, `fvown://<portal>/<id>`
//! for a file opened with a backup key, or `fvbc://ipfs/<cid>#key=` for a draft
//! published from here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
// `Mutex` comes from the generated scaffold (provider_gen.rs imports std::sync::Mutex).
use std::time::{Duration, Instant};

use logos_rust_sdk::LogosError;
use serde_json::{json, Value};

use crate::backup::{self, PortalKeys};
use crate::chain::{self, Rpc, GNOSIS_CHAIN_ID};
use crate::ipfs::{BlockSource, Cid, Gateways, DEFAULT_GATEWAYS};
use crate::node::{self, Node};
use crate::{b64, doc, md, pin, publish, review, rich, viewer};
use sha2::{Digest, Sha256};

#[path = "fsync.rs"]
mod fsync;

pub trait FileverseCoreModule: Send + Sync + 'static {
    /// Start opening a document by URL (share link, fvown://, fvbc://). Returns `{ ok, jobId }`.
    fn open(&self, url: String) -> String;
    /// A job's state: `pending`, `done` (with `result`) or `failed` (with `error`).
    fn job(&self, job_id: String) -> String;
    /// Settings, recent documents, portals and drafts, for the view to poll.
    fn snapshot(&self) -> String;
    /// Replace the IPFS gateway list (a JSON array of base URLs). An empty array restores the defaults.
    fn set_gateways(&self, gateways_json: String) -> String;
    /// Remember one of the view's preferences (`key`, a JSON value); the snapshot's
    /// `prefs` has them all.
    fn set_pref(&self, key: String, value_json: String) -> String;
    /// Remove a document from the recent list.
    fn forget(&self, url: String) -> String;
    /// A manually configured IPFS node (Kubo RPC API and gateway), used when ipfs_module is not installed.
    fn set_ipfs_node(&self, api_url: String, gateway_url: String) -> String;
    /// Which IPFS node is in use and whether it answers: `{ reachable, source, api, gateway, peerId }`.
    fn node_status(&self) -> String;
    /// Copy a recent document's blocks into your IPFS node and pin them. Returns a job.
    fn keep(&self, url: String) -> String;
    /// Decrypt an image a document embeds (`img` of an image block, as JSON). Returns a
    /// job. With `view_dir` empty: `{ dataUri }`. Basecamp's QML sandbox only lets a view
    /// load files under its own install directory, so with `view_dir` (that directory,
    /// which must be a `plugins/fileverse_ui` dir) the image is written to a short-lived
    /// cache there instead: `{ fileUrl }`. The cache is emptied on start and pruned daily.
    fn image(&self, image_json: String, view_dir: String) -> String;
    /// Draw a diagram (the text of a `mermaid` code block) in the view's colours
    /// (`colors_json`: `{ background, surface, text, textSecondary, border, primary }`).
    /// The SVG is written to the view's image cache: `{ fileUrl, width, height }`, or an
    /// error saying why it cannot be drawn. Returns a job.
    fn diagram(&self, source: String, colors_json: String, view_dir: String) -> String;
    /// Whether a recently opened document has a newer version on chain than the one
    /// shown (its file record now names other blocks). Returns a job: `{ changed }`.
    fn check_update(&self, url: String) -> String;
    /// Whether Logos Storage is available: `{ available, peerId }`.
    fn storage_status(&self) -> String;
    /// Copy a recent document's blocks into Logos Storage. Returns a job.
    fn copy_to_storage(&self, url: String) -> String;
    /// Store the keys of a dDocs/dSheets backup-key file: its JSON text, or a path / file:// URL to it.
    fn import_backup(&self, backup_json: String) -> String;
    /// Delete the stored keys of one portal.
    fn forget_portal(&self, portal: String) -> String;
    /// List a portal's files (titles decrypted with its backup key). Returns a job.
    fn list_portal(&self, portal: String) -> String;
    /// The last listing of a portal, kept on this device, with each file's backup state.
    fn portal_files(&self, portal: String) -> String;
    /// Back up every file of a portal: fetch all blocks to this device, pin them on your
    /// IPFS node and copy them into Logos Storage, where available. Returns a job.
    fn backup_portal(&self, portal: String) -> String;
    /// Render Markdown the way the document view and the slide view will show it.
    fn preview(&self, markdown: String) -> String;
    /// "Download": save text in the user's Downloads folder, named after `title` with the
    /// extension `ext` ("md"), never overwriting ("Title (2).md"). Returns `{ ok, path }`.
    fn download_file(&self, title: String, ext: String, content: String) -> String;
    /// Create a draft. `source_url` names the document it was copied from (may be empty).
    fn draft_create(&self, title: String, markdown: String, source_url: String) -> String;
    /// Save a draft's title and Markdown. Returns it with a fresh preview. `base` is the
    /// `updatedAt` the editor started from: if the draft has changed since (an agent or
    /// another window wrote it), nothing is saved and `{ conflict: true, draft }` returns
    /// the current version. An empty `base` saves regardless.
    fn draft_save(&self, draft_id: String, title: String, markdown: String, base: String) -> String;
    /// Save a draft from the visual editor: its Qt rich-text HTML is converted to Markdown.
    /// `base` as for `draft_save`.
    fn draft_save_rich(&self, draft_id: String, title: String, html: String, base: String) -> String;
    /// Markdown -> HTML for the visual editor: `{ html, pending }`. Images show from the
    /// view's own directory (`view_dir`); `pending` lists the images (references) still
    /// to fetch with `image` before they appear.
    fn rich_html(&self, markdown: String, draft_id: String, view_dir: String) -> String;
    /// Restyle the editor's text block at `index` ("p", "h1".."h3", "ul", "ol",
    /// "task", "done", "quote", "code"): `{ html }` with the whole document. `index` is
    /// the cursor's text piece, optionally with one flag per table saying whether the
    /// piece after it is empty: "7" or "7:10" (see `rich::At`).
    fn rich_block(&self, html: String, index: String, kind: String, draft_id: String, view_dir: String) -> String;
    /// Put a picture (a file path or file:// URL) into a draft: kept with the draft on this
    /// device, encrypted and uploaded only when it is published. `{ md, html }` to insert.
    fn draft_add_image(&self, draft_id: String, path: String, view_dir: String) -> String;
    /// Open a web or mail link from a document in the desktop's browser or mail program
    /// (Basecamp's QML sandbox does not let the view do it): `{ ok }`. Only http, https
    /// and mailto links.
    fn open_link(&self, url: String) -> String;
    /// The style of the editor's text block at `index` (as for `rich_block`): `{ kind }`.
    fn rich_kind(&self, html: String, index: String) -> String;
    /// Link a draft to a Reflection note (reflection_core, by its 64-hex id): the view then
    /// edits the note through reflection_core and keeps the draft's text in step. "" unlinks.
    fn reflection_link(&self, draft_id: String, note_id: String) -> String;
    /// Call reflection_core (when installed) for a Reflection-linked draft: `method` one of
    /// state, create_document, join_document, set_text, set_cursor, settings;
    /// `args_json` a JSON array of strings. Returns reflection_core's answer, or an error.
    fn reflection_call(&self, method: String, args_json: String) -> String;
    /// Call chat_module (Logos Chat, when installed) for a shared draft's group chat: `method`
    /// one of init, status, get_address, get_display_name, create_group_conversation,
    /// add_group_members, list_conversations, get_messages, list_group_members, send_message;
    /// `args_json` a JSON array. Returns chat_module's answer as `{ ok, value }`, or an error.
    fn chat_call(&self, method: String, args_json: String) -> String;
    /// Link a shared draft to its group chat (chat_module conversation id; "" unlinks).
    fn chat_link(&self, draft_id: String, convo_id: String) -> String;
    /// From the Logos Chat app: a new shared document (a Reflection note) for an existing group
    /// conversation. `chat_module` is "chat_module" or "chat_module_persist". The draft's team
    /// chat is bound to `convo_id`: Fileverse only reads and sends there, and never creates a
    /// group or adds members (the chat owns membership). Returns `{ ok, draftId, joinId }`;
    /// `joinId` (the note id) is what the other members pass to join_chat_doc. The view opens
    /// the draft with the chat panel the next time it is shown.
    fn open_chat_doc(&self, convo_id: String, title: String, chat_module: String) -> String;
    /// From the Logos Chat app, for the other members: join the shared document `join_id` (a
    /// note id, also accepted as "...:<id>") and bind its team chat to `convo_id`. `title` names
    /// the draft when the note has no name here yet (it may be empty). A draft already linked to
    /// that note is reused. Returns `{ ok, draftId }`.
    fn join_chat_doc(&self, join_id: String, convo_id: String, chat_module: String, title: String) -> String;
    /// For the view: the draft open_chat_doc/join_chat_doc asked to show, once. `{ ok, draftId }`
    /// with draftId "" when there is none.
    fn take_open_request(&self) -> String;
    /// Call the app that opened an AI chat session (the provider the ai.session intent's answer
    /// names, ai-session/1 contract): `method` one of sessionChat, job, jobDelta, cancel,
    /// closeSession, sessions; `args_json` `{ provider, args }` with `args` a JSON array of
    /// strings. A session is opened by the view through the ai.session intent, which the user
    /// confirms; its turns come here, without a dialog each. The provider's answer, or an error
    /// with `absent: true` when it is not installed or not answering.
    fn ai_call(&self, method: String, args_json: String) -> String;
    /// The public cache (logos-pin, docs/PIN-HUB.md): this installation's public key (made on
    /// first use) and the hub it pins to: `{ ok, key, hub: { key, storagePeer, storageAddr } }`.
    fn pin_identity(&self) -> String;
    /// Keep a published draft on the public cache: connect to the hub, send signed pin requests
    /// over Logos Delivery and wait for the hub's signed answer. Returns a job:
    /// `{ state: "kept"|"refused"|"failed", why, kept, until }`; the draft records it as `pinned`.
    fn pin_keep(&self, draft_id: String) -> String;
    /// Review documents (fvdoc, docs/FVDOC.md): this installation's key and the name it signs
    /// with (Settings), `{ ok, key, name }`.
    fn fvdoc_identity(&self) -> String;
    /// Open a review document (`fvdoc:<location>#key=...`). Returns a job: the folded state,
    /// plus `me: { key, role }`.
    fn fvdoc_open(&self, link: String) -> String;
    /// Sign and write an item (comment, suggest, reply, decide, rev, config) to the document.
    /// Returns a job: `{ id, counted }` (counted false: this key's role may not write it).
    fn fvdoc_post(&self, link: String, item_json: String) -> String;
    /// Apply suggestions (`ids_json`: an array of ids) in a new revision, and mark the ones
    /// not yet accepted as accepted. Returns a job: `{ rev, counted }`.
    fn fvdoc_apply(&self, link: String, ids_json: String, message: String) -> String;
    /// One revision's Markdown and its line diff to the newest revision. Returns a job.
    fn fvdoc_revision(&self, link: String, rev_id: String) -> String;
    /// Create a review document at `location` (empty: a new folder on the mesh file server),
    /// owned by this installation, with a first revision. `roles_json`: `{ key: role }`.
    /// Returns a job: `{ link }`.
    fn fvdoc_new(&self, location: String, title: String, markdown: String, roles_json: String, author_may_decide: bool) -> String;
    /// The visual editor's HTML as Markdown (as `draft_save_rich` would store it), for a
    /// draft whose text another module keeps: `{ markdown }`.
    fn rich_md(&self, draft_id: String, html: String) -> String;
    /// One draft with its Markdown and preview.
    fn draft_get(&self, draft_id: String) -> String;
    /// Delete a draft (published copies stay where they are).
    fn draft_delete(&self, draft_id: String) -> String;
    /// The AI chat about a draft, kept on this device only (never shared or published):
    /// `{ ok, chat }`, `chat` the JSON value last saved, or null.
    fn chat_load(&self, draft_id: String) -> String;
    /// Replace a draft's AI chat with `chat_json` (any JSON value, at most 4 MB); "null"
    /// deletes it.
    fn chat_save(&self, draft_id: String, chat_json: String) -> String;
    /// Encrypt a draft and publish it to your IPFS node and Logos Storage. Returns a job.
    fn publish(&self, draft_id: String) -> String;

    fn on_context_ready(&self, _ctx: &RustModuleContext) {}
}

pub trait FileverseCoreModuleEvents {
    /// A job moved: re-read it with `job(id)`.
    fn job_changed(&self, job_id: String);
}

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/generated/provider_gen.rs"));

const RPC_TIMEOUT: Duration = Duration::from_secs(15);
/// Tried in order when the endpoint configured for chain 100 keeps failing.
const FALLBACK_RPCS: &[&str] = &["https://gnosis-rpc.publicnode.com", "https://gnosis.drpc.org", "https://1rpc.io/gnosis", "https://rpc.gnosischain.com"];
const CONFIG_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_RECENT: usize = 30;
const NODE_PROBE: Duration = Duration::from_millis(800);
/// ipfs_module starts its node on first use; that can take a while.
const NODE_START: Duration = Duration::from_secs(60);
/// A dependency that is not installed fails its call only after this; remember it.
const ABSENT_FOR: Duration = Duration::from_secs(60);
/// "When needed": the IPFS node stops this long after the last job that needed it.
const IPFS_IDLE: Duration = Duration::from_secs(600);
const STORAGE_CALL: Duration = Duration::from_secs(30);
const STORAGE_WAIT: Duration = Duration::from_secs(90);
const MAX_PORTAL_FILES: u64 = 200;

struct ModuleRpc;

const RPC_IN_FLIGHT: usize = 2;
static RPC_SLOTS: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
static RPC_FREED: std::sync::Condvar = std::sync::Condvar::new();

/// One of `RPC_IN_FLIGHT` chain-call slots, released on drop.
struct RpcSlot;

impl RpcSlot {
    fn take() -> RpcSlot {
        let mut n = RPC_SLOTS.lock().unwrap();
        while *n >= RPC_IN_FLIGHT {
            n = RPC_FREED.wait(n).unwrap();
        }
        *n += 1;
        RpcSlot
    }
}

impl Drop for RpcSlot {
    fn drop(&mut self) {
        *RPC_SLOTS.lock().unwrap() -= 1;
        RPC_FREED.notify_one();
    }
}

impl Rpc for ModuleRpc {
    /// Public RPCs drop or time out requests under load (a portal listing makes
    /// hundreds); retry transport failures with backoff before giving up.
    fn eth_call(&self, to: &str, data: &str) -> Result<String, String> {
        use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
        // Which endpoint answered last (0 = the configured one, i = FALLBACK_RPCS[i-1]),
        // and until when to stay on a fallback before trying the configured one again.
        static PREFERRED: AtomicUsize = AtomicUsize::new(0);
        static STICKY_UNTIL: AtomicU64 = AtomicU64::new(0);
        let transient = |e: &str| {
            let l = e.to_ascii_lowercase();
            ["timed out", "error sending", "429", "did not answer", "rate limit", "-32005", "too many"].iter().any(|t| l.contains(t))
        };
        // Public RPCs rate-limit bursts: at most two chain calls in flight, however many
        // files are being read at once (IPFS fetches stay parallel).
        let _slot = RpcSlot::take();
        let mut order: Vec<usize> = (0..=FALLBACK_RPCS.len()).collect();
        if now_ms() < STICKY_UNTIL.load(Ordering::Relaxed) {
            let p = PREFERRED.load(Ordering::Relaxed);
            order.retain(|i| *i != p);
            order.insert(0, p);
        }
        let mut last = String::new();
        for (n, i) in order.iter().enumerate() {
            let url = if *i == 0 { None } else { Some(FALLBACK_RPCS[*i - 1]) };
            // the first choice gets one quick retry; the rest one try each
            for attempt in 0..(if n == 0 { 2 } else { 1 }) {
                if attempt > 0 {
                    std::thread::sleep(Duration::from_millis(500));
                }
                match self.eth_call_once(to, data, url) {
                    Ok(v) => {
                        if *i != 0 {
                            PREFERRED.store(*i, Ordering::Relaxed);
                            STICKY_UNTIL.store(now_ms() + 10 * 60 * 1000, Ordering::Relaxed);
                        } else {
                            STICKY_UNTIL.store(0, Ordering::Relaxed);
                        }
                        return Ok(v);
                    }
                    Err(e) if transient(&e) => {
                        if e.to_ascii_lowercase().contains("rate") || e.contains("-32005") || e.contains("429") {
                            std::thread::sleep(Duration::from_millis(1500));
                        }
                        last = format!("{}: {e}", url.unwrap_or("configured endpoint"))
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        Err(last)
    }

    fn describe(&self) -> String {
        "eth_rpc_module (chain 100)".into()
    }

    /// Many public RPCs cap the block range of eth_getLogs (publicnode 50k, drpc 10k);
    /// rpc.gnosischain.com does not. Try the configured endpoint, then each fallback.
    fn get_logs(&self, filter: &Value) -> Result<Value, String> {
        let params = json!([filter]).to_string();
        let rpc = modules().eth_rpc_module;
        let mut why = vec![];
        for url in std::iter::once(None).chain(FALLBACK_RPCS.iter().rev().map(|u| Some(*u))) {
            let _slot = RpcSlot::take();
            let raw = match url {
                None => rpc.raw_rpc_with_timeout(GNOSIS_CHAIN_ID as i64, "eth_getLogs", &params, RPC_TIMEOUT),
                Some(u) => rpc.raw_rpc_url_with_timeout(GNOSIS_CHAIN_ID as i64, u, "eth_getLogs", &params, RPC_TIMEOUT),
            };
            let v: Value = match raw.map_err(|e| e.to_string()).and_then(|r| serde_json::from_str(&r).map_err(|e| e.to_string())) {
                Ok(v) => v,
                Err(e) => {
                    why.push(format!("{}: {e}", url.unwrap_or("configured endpoint")));
                    continue;
                }
            };
            if v.get("ok").and_then(Value::as_bool) == Some(true) {
                if let Some(r) = v.get("result") {
                    return Ok(r.clone());
                }
            }
            why.push(format!("{}: {}", url.unwrap_or("configured endpoint"), v.get("error").and_then(Value::as_str).unwrap_or("no result")));
        }
        Err(format!("no Gnosis RPC would search the registry's logs ({})", why.join("; ")))
    }
}

impl ModuleRpc {
    fn eth_call_once(&self, to: &str, data: &str, url: Option<&str>) -> Result<String, String> {
        let params = json!([{ "to": to, "data": data }, "latest"]).to_string();
        let rpc = modules().eth_rpc_module;
        let raw = match url {
            None => rpc.raw_rpc_with_timeout(GNOSIS_CHAIN_ID as i64, "eth_call", &params, RPC_TIMEOUT),
            Some(u) => rpc.raw_rpc_url_with_timeout(GNOSIS_CHAIN_ID as i64, u, "eth_call", &params, RPC_TIMEOUT),
        }
        .map_err(|e| format!("eth_rpc_module did not answer: {e}"))?;
        let v: Value = serde_json::from_str(&raw).map_err(|e| format!("eth_rpc_module: {e}"))?;
        if v.get("ok").and_then(Value::as_bool) != Some(true) {
            let why = v.get("error").and_then(Value::as_str).unwrap_or("eth_call failed");
            return Err(format!("Gnosis RPC: {why}"));
        }
        v.get("result")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| "Gnosis RPC returned no result".into())
    }
}

/// `{success, value, error}` from a `result`-typed call.
fn unwrap_result(v: Result<Value, LogosError>, what: &str) -> Result<Value, String> {
    let v = v.map_err(|e| format!("{what}: {e}"))?;
    if v.get("success").and_then(Value::as_bool) == Some(true) {
        return Ok(v.get("value").cloned().unwrap_or(Value::Null));
    }
    Err(format!("{what}: {}", v.get("error").and_then(Value::as_str).unwrap_or("failed")))
}

// ── Logos Storage ─────────────────────────────────────────────────────────────

/// IPFS block CID (v1) -> where its copy lives in Logos Storage.
type StorageMap = HashMap<String, (String, u64)>;

struct StorageSource {
    map: StorageMap,
    tmp: PathBuf,
    why: Mutex<Option<String>>,
}

impl BlockSource for StorageSource {
    fn name(&self) -> String {
        "Logos Storage".into()
    }

    fn block(&self, cid: &Cid) -> Option<Vec<u8>> {
        self.block_at(cid, None)
    }

    // A block this device copied (its own table), or one a link or manifest says is in
    // Logos Storage. Without a size the download is done when its bytes hash to `cid`.
    fn why_not(&self) -> Option<String> {
        self.why.lock().unwrap().clone()
    }

    fn block_at(&self, cid: &Cid, hint: Option<&(String, u64)>) -> Option<Vec<u8>> {
        *self.why.lock().unwrap() = None;
        let Some((ls_cid, size)) = self.map.get(&cid.to_v1()).or(hint).cloned() else {
            *self.why.lock().unwrap() = Some("not known there (no Storage CID for it)".into());
            return None;
        };
        let _ = std::fs::create_dir_all(&self.tmp);
        let path = self.tmp.join(format!("dl-{}", cid.to_v1()));
        let _ = std::fs::remove_file(&path);
        connect_pin_hub();
        let client = storage_module::StorageModuleClient::new();
        // "Failed to start download" can be passing (the manifest not found yet, a source just
        // connected): try twice more before giving up on Storage
        let mut started = Err(String::new());
        for attempt in 0..3 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_secs(3));
            }
            started = unwrap_result(
                client.download_to_url_with_timeout(&ls_cid, &path.to_string_lossy(), false, 65536, false, true, STORAGE_CALL),
                "download",
            );
            match &started {
                Err(e) if e.contains("Failed to start") => continue,
                _ => break,
            }
        }
        if let Err(e) = started {
            *self.why.lock().unwrap() = Some(format!("{ls_cid}: {e}"));
            return None;
        }
        let t0 = Instant::now();
        while t0.elapsed() < STORAGE_WAIT {
            let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let done = if size > 0 { len == size } else { len > 0 && std::fs::read(&path).map(|b| Sha256::digest(&b).as_slice() == cid.digest).unwrap_or(false) };
            if done {
                let b = std::fs::read(&path).ok();
                let _ = std::fs::remove_file(&path);
                return b;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        let _ = std::fs::remove_file(&path);
        *self.why.lock().unwrap() = Some(format!("{ls_cid}: the download did not finish in {} s", STORAGE_WAIT.as_secs()));
        None
    }
}

/// The public cache's Storage node announces only ~500 CIDs in the DHT, and manifests are found
/// through the DHT: connect to it directly before fetching (at most once every 10 minutes).
fn connect_pin_hub() {
    static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    {
        let mut last = LAST.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(600)) {
            return;
        }
        *last = Some(Instant::now());
    }
    let r = storage_module::StorageModuleClient::new()
        .connect_with_timeout(pin::HUB_STORAGE_PEER, &json!([pin::HUB_STORAGE_ADDR]), Duration::from_secs(15));
    eprintln!("fileverse_core: connect to the public cache's Storage node: {r:?}");
}

/// A delivery_module reply: `{ success, value, error }`, a JSON string of it, or a bare value.
fn delivery_ok(r: Result<Value, logos_rust_sdk::LogosError>) -> Result<Value, String> {
    let v = r.map_err(|e| format!("{e:?}"))?;
    let v = match v {
        Value::String(t) => serde_json::from_str(&t).unwrap_or(Value::String(t)),
        v => v,
    };
    if let Some(ok) = v.get("success").and_then(Value::as_bool) {
        return if ok { Ok(v.get("value").cloned().unwrap_or(Value::Null)) } else { Err(v["error"].as_str().map(str::to_string).unwrap_or_else(|| v.to_string())) };
    }
    if v.is_null() { Err("no answer".into()) } else { Ok(v) }
}

/// The draft open_chat_doc / join_chat_doc asked the view to show ("" when none).
fn open_request() -> &'static std::sync::Mutex<String> {
    static R: std::sync::OnceLock<std::sync::Mutex<String>> = std::sync::OnceLock::new();
    R.get_or_init(|| std::sync::Mutex::new(String::new()))
}

/// The conversation id and chat module of a chat document, checked.
fn chat_bind_args(convo_id: &str, chat_module: &str) -> Result<(String, &'static str), String> {
    let c = convo_id.trim().to_string();
    if c.is_empty() || c.len() > 128 || !c.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_') {
        return Err("not a chat conversation id".into());
    }
    let m = match chat_module.trim() {
        "" | "chat_module" => "chat_module",
        "chat_module_persist" => "chat_module_persist",
        other => return Err(format!("not a Logos Chat module: {other}")),
    };
    Ok((c, m))
}

/// A Reflection note's text as draft Markdown: a line of only blanks (outside code blocks)
/// is an empty paragraph, `&nbsp;` in Fileverse (the view's fromNote).
fn note_to_markdown(text: &str) -> String {
    let mut fence = false;
    text.split('\n')
        .map(|l| {
            let lead = l.len() - l.trim_start_matches(' ').len();
            if lead <= 3 && (l[lead..].starts_with("```") || l[lead..].starts_with("~~~")) { fence = !fence; return l.to_string(); }
            if !fence && !l.is_empty() && l.chars().all(|c| c == ' ' || c == '\t' || c == '\u{a0}') { "&nbsp;".to_string() } else { l.to_string() }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Which Logos Chat module to call: `chat_module_persist` (a test build of chat_module with
/// libchat persistence, same API, renamed so Basecamp accepts it unsigned) when it is installed
/// and answers, otherwise `chat_module`. Decided on first use, logged, kept for the session.
fn chat_module_name() -> &'static str {
    static PICK: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    PICK.get_or_init(|| {
        let probe = logos_rust_sdk::LogosModuleSDK::new()
            .plugin("chat_module_persist")
            .call_json_with_timeout("health", &json!([]), Duration::from_secs(8));
        let name = if probe.is_ok() { "chat_module_persist" } else { "chat_module" };
        eprintln!("fileverse_core: team chat uses {name}{}", if probe.is_ok() { "" } else { " (chat_module_persist not installed or not answering)" });
        name
    })
}

/// A chat_module answer: `{ success, value, error }` for `result` methods, the value itself
/// for reads. Only JSON objects and arrays arrive as text to parse: a bare string (an address,
/// a conversation id) stays a string even when it looks like a number.
fn chat_result(v: Value) -> Result<Value, String> {
    let v = match v {
        Value::String(t) if t.trim_start().starts_with('{') || t.trim_start().starts_with('[') => serde_json::from_str(&t).unwrap_or(Value::String(t)),
        v => v,
    };
    if let (Some(ok), true) = (v.get("success").and_then(Value::as_bool), v.is_object()) {
        return if ok { Ok(v.get("value").cloned().unwrap_or(Value::Null)) } else { Err(v["error"].as_str().map(str::to_string).unwrap_or_else(|| v.to_string())) };
    }
    Ok(v)
}

/// A Delivery `messageReceived` event: (topic, payload bytes). The event data is
/// `[hash, topic, payload, source, ts]`, sometimes wrapped in one more array.
fn delivery_message(data: &Value) -> Option<(String, Vec<u8>)> {
    let a = data.as_array()?;
    if a.len() == 1 && a[0].is_array() {
        return delivery_message(&a[0]);
    }
    if a.len() < 3 {
        return None;
    }
    let topic = a[1].as_str()?.to_string();
    let bytes = logos_rust_sdk::bytes::decode_lenient(&a[2])?;
    Some((topic, bytes))
}

/// Brings up this Basecamp's Delivery node the way Chat does: create it, or join the one
/// another app made; a second start is harmless. Then listens on `topic`.
fn delivery_up(proxy: &logos_rust_sdk::PluginProxy, topic: &str) -> Result<(), String> {
    let cfg = json!({ "mode": "Core", "preset": "logos.test", "messagingOverrides": { "logLevel": "ERROR" } }).to_string();
    if let Err(e) = delivery_ok(proxy.call_json_with_timeout("createNode", &json!([cfg]), Duration::from_secs(30))) {
        delivery_ok(proxy.call_json_with_timeout("getNodeInfo", &json!(["Version"]), Duration::from_secs(15)))
            .map_err(|e2| format!("Logos Delivery isn't available ({e}; {e2})"))?;
    }
    let _ = delivery_ok(proxy.call_json_with_timeout("start", &json!([]), Duration::from_secs(30)));
    let mut last = String::new();
    for _ in 0..6 {
        match delivery_ok(proxy.call_json_with_timeout("subscribe", &json!([topic]), Duration::from_secs(30))) {
            Ok(_) => return Ok(()),
            Err(e) => last = e,   // the node is still starting
        }
        std::thread::sleep(Duration::from_secs(5));
    }
    Err(format!("Logos Delivery: could not listen for the cache's answer ({last})"))
}

/// The JSON object of a storage_module event (it arrives as a JSON string, an object, or
/// an array holding one of those).
fn storage_event(v: &Value) -> Option<Value> {
    match v {
        Value::Object(_) => Some(v.clone()),
        Value::String(s) => serde_json::from_str(s).ok(),
        Value::Array(a) => a.iter().find_map(storage_event),
        _ => None,
    }
}

/// Upload blocks to Logos Storage, one file per block named by its IPFS CID, and learn
/// each one's Storage CID from its `storageUploadDone` event (the session id the upload
/// returned, and the CID). Listing every stored item (`manifests()`) instead is the
/// fallback: storage_module gives that call one second, too little on a node with many
/// items.
fn copy_blocks_to_storage(gw: &Gateways, blocks: &[String], known: &StorageMap, tmp: &Path) -> Result<StorageMap, String> {
    let client = storage_module::StorageModuleClient::new();
    std::fs::create_dir_all(tmp).map_err(|e| e.to_string())?;
    // listen before uploading, so no completion is missed
    let mut proxy = logos_rust_sdk::LogosModuleSDK::new().plugin("storage_module");
    let events = proxy.on("storageUploadDone").ok();
    let mut added = StorageMap::new();
    let mut waiting: Vec<(String, u64, String)> = vec![]; // (ipfs cid, size, session)
    for b in blocks {
        if known.contains_key(b) {
            continue;
        }
        let bytes = gw.block_bytes(b)?;
        let path = tmp.join(b);
        std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
        let session = unwrap_result(client.upload_url_with_timeout(&path.to_string_lossy(), 65536, true, STORAGE_CALL), "Logos Storage upload")?;
        waiting.push((b.clone(), bytes.len() as u64, session.as_str().unwrap_or("").to_string()));
    }
    let t0 = Instant::now();
    if let Some(sub) = &events {
        while !waiting.is_empty() && t0.elapsed() < STORAGE_WAIT {
            match sub.receiver().recv_timeout(Duration::from_millis(500)) {
                Ok(ev) => {
                    let Some(e) = storage_event(&ev.data) else { continue };
                    let sid = e["sessionId"].as_str().unwrap_or("");
                    let Some(i) = waiting.iter().position(|w| !w.2.is_empty() && w.2 == sid) else { continue };
                    let (name, size, _) = waiting.remove(i);
                    let _ = std::fs::remove_file(tmp.join(&name));
                    match (e["success"].as_bool(), e["cid"].as_str()) {
                        (Some(true), Some(cid)) if !cid.is_empty() => {
                            added.insert(name, (cid.to_string(), size));
                        }
                        _ => return Err(format!("Logos Storage upload: {}", e["error"].as_str().unwrap_or("failed"))),
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
        }
    }
    // no events (or some missed): look the rest up in the list of stored items
    let deadline = Instant::now() + STORAGE_WAIT;
    while !waiting.is_empty() {
        if Instant::now() > deadline {
            return Err(format!("Logos Storage did not finish {} upload(s) in time", waiting.len()));
        }
        std::thread::sleep(Duration::from_millis(500));
        let list = match unwrap_result(client.manifests_with_timeout(STORAGE_CALL), "Logos Storage manifests") {
            Ok(l) => l,
            Err(e) if Instant::now() > deadline => return Err(e),
            Err(_) => continue,
        };
        let list = list.as_array().cloned().unwrap_or_default();
        waiting.retain(|(name, size, _)| {
            match list.iter().find(|m| m["filename"].as_str() == Some(name.as_str()) && m["datasetSize"].as_u64() == Some(*size)) {
                Some(m) => {
                    added.insert(name.clone(), (m["cid"].as_str().unwrap_or("").to_string(), *size));
                    let _ = std::fs::remove_file(tmp.join(name));
                    false
                }
                None => true,
            }
        });
    }
    Ok(added)
}

// ── state ─────────────────────────────────────────────────────────────────────

#[derive(Clone)]
struct Job {
    state: &'static str,
    result: Value,
    error: String,
    progress: String,
    started: u64,
}

#[derive(Default)]
struct State {
    dir: Option<PathBuf>,
    gateways: Vec<String>,
    node_api: String,
    node_gateway: String,
    recent: Vec<Value>,
    storage: StorageMap,
    keys: Vec<PortalKeys>,
    /// portal -> { files, listedAt, backup: { fileId: { roots, local, ipfs, storage, at } } }
    portal_lists: HashMap<String, Value>,
    jobs: HashMap<String, Job>,
    seq: u64,
    chain_seeded: bool,
    ipfs_module_absent_until: Option<Instant>,
    /// Jobs using the IPFS node right now (Keep, Back up, Publish), and when the last ended:
    /// in "When needed" mode the node stops IPFS_IDLE after that.
    ipfs_users: u32,
    ipfs_last_use: Option<Instant>,
    /// The view's own preferences (e.g. the paper's colours), kept with the settings.
    prefs: serde_json::Map<String, Value>,
}

#[derive(Default)]
struct FileverseCoreModuleImpl {
    state: Arc<Mutex<State>>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The user's Downloads folder: XDG_DOWNLOAD_DIR from user-dirs.dirs, else ~/Downloads.
fn downloads_dir() -> std::path::PathBuf {
    let home = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()));
    let conf = std::env::var("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|_| home.join(".config"));
    if let Ok(text) = std::fs::read_to_string(conf.join("user-dirs.dirs")) {
        if let Some(d) = xdg_download_dir(&text, &home) {
            return d;
        }
    }
    home.join("Downloads")
}

fn xdg_download_dir(text: &str, home: &std::path::Path) -> Option<std::path::PathBuf> {
    let line = text.lines().map(str::trim).find(|l| l.starts_with("XDG_DOWNLOAD_DIR="))?;
    let v = line["XDG_DOWNLOAD_DIR=".len()..].trim().trim_matches('"');
    let p = if let Some(rest) = v.strip_prefix("$HOME") { home.join(rest.trim_start_matches('/')) } else { std::path::PathBuf::from(v) };
    // "$HOME/" alone means downloads are switched off: use ~/Downloads then
    if p.is_absolute() && p != home { Some(p) } else { None }
}

/// A title as a file name (without extension): no path separators or control characters,
/// not hidden, at most 100 characters.
fn safe_file_name(title: &str) -> String {
    let cleaned: String = title.chars().map(|c| if c == '/' || c == '\\' || c.is_control() || ":*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let n = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let n: String = n.trim_start_matches(|c| c == '.' || c == ' ').chars().take(100).collect();
    let n = n.trim_end_matches(|c| c == '.' || c == ' ');
    if n.is_empty() { "Untitled".into() } else { n.to_string() }
}

/// `dir/stem.ext`, or `dir/stem (2).ext` and so on if that is taken.
fn free_path(dir: &std::path::Path, stem: &str, ext: &str) -> std::path::PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..10000).map(|k| dir.join(format!("{stem} ({k}).{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

fn err(e: impl std::fmt::Display) -> String {
    json!({ "ok": false, "error": e.to_string() }).to_string()
}

fn write_private(path: &Path, text: &str) {
    let _ = std::fs::write(path, text);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
}

impl State {
    fn path(&self, name: &str) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(name))
    }

    fn save(&self) {
        if let Some(p) = self.path("settings.json") {
            let storage: HashMap<&String, Value> = self.storage.iter().map(|(k, (c, n))| (k, json!([c, n]))).collect();
            let v = json!({
                "gateways": self.gateways, "recent": self.recent, "nodeApi": self.node_api,
                "nodeGateway": self.node_gateway, "storage": storage, "prefs": self.prefs,
            });
            // Recent entries hold share-link keys: private to this user.
            write_private(&p, &v.to_string());
        }
    }

    fn save_keys(&self) {
        if let Some(p) = self.path("backup-keys.json") {
            let v: Vec<Value> = self
                .keys
                .iter()
                .map(|k| json!({ "portal": k.portal, "source": k.source, "kind": k.kind, "hasPq": k.has_pq, "rsa": k.rsa_owner, "ec": k.ec_private }))
                .collect();
            write_private(&p, &Value::Array(v).to_string());
        }
    }

    fn save_portals(&self) {
        if let Some(p) = self.path("portals.json") {
            write_private(&p, &json!(self.portal_lists).to_string());
        }
    }

    fn portal_entry(&mut self, portal: &str) -> &mut Value {
        self.portal_lists
            .entry(portal.to_ascii_lowercase())
            .or_insert_with(|| json!({ "files": [], "listedAt": null, "backup": {} }))
    }

    fn load(&mut self, dir: &Path) {
        if let Ok(b) = std::fs::read(dir.join("portals.json")) {
            if let Ok(Value::Object(m)) = serde_json::from_slice::<Value>(&b) {
                self.portal_lists = m.into_iter().collect();
            }
        }
        if let Ok(b) = std::fs::read(dir.join("settings.json")) {
            if let Ok(v) = serde_json::from_slice::<Value>(&b) {
                self.gateways = v["gateways"].as_array().map(|a| a.iter().filter_map(|g| g.as_str().map(str::to_string)).collect()).unwrap_or_default();
                self.recent = v["recent"].as_array().cloned().unwrap_or_default();
                self.node_api = v["nodeApi"].as_str().unwrap_or("").to_string();
                self.node_gateway = v["nodeGateway"].as_str().unwrap_or("").to_string();
                self.prefs = v["prefs"].as_object().cloned().unwrap_or_default();
                if let Some(m) = v["storage"].as_object() {
                    for (k, e) in m {
                        if let (Some(c), Some(n)) = (e[0].as_str(), e[1].as_u64()) {
                            self.storage.insert(k.clone(), (c.to_string(), n));
                        }
                    }
                }
            }
        }
        if let Ok(b) = std::fs::read(dir.join("backup-keys.json")) {
            if let Ok(Value::Array(a)) = serde_json::from_slice::<Value>(&b) {
                self.keys = a
                    .iter()
                    .map(|k| PortalKeys {
                        portal: k["portal"].as_str().unwrap_or("").into(),
                        source: k["source"].as_str().unwrap_or("").into(),
                        kind: k["kind"].as_str().unwrap_or("").into(),
                        has_pq: k["hasPq"].as_bool().unwrap_or(false),
                        rsa_owner: k["rsa"].as_str().map(str::to_string),
                        ec_private: k["ec"].as_str().map(str::to_string),
                    })
                    .collect();
            }
        }
    }

    fn gateway_list(&self) -> Vec<String> {
        if self.gateways.is_empty() {
            DEFAULT_GATEWAYS.iter().map(|s| s.to_string()).collect()
        } else {
            self.gateways.clone()
        }
    }

    fn drafts_dir(&self) -> Option<PathBuf> {
        self.path("drafts")
    }
}

/// Gnosis is not one of eth_rpc_module's built-in chains. `ensure_chain_config`
/// writes only absent fields, so a user's own endpoint is never replaced.
fn seed_gnosis() -> Result<(), String> {
    let cfg = json!({
        "endpoint": "https://gnosis-rpc.publicnode.com",
        "name": "Gnosis",
        "nativeSymbol": "xDAI",
        "nativeDecimals": 18,
        "testnet": false,
        "enabled": true,
    })
    .to_string();
    modules()
        .eth_rpc_module
        .ensure_chain_config_with_timeout(GNOSIS_CHAIN_ID as i64, &cfg, CONFIG_TIMEOUT)
        .map(|_| ())
        .map_err(|e| format!("could not configure Gnosis in eth_rpc_module: {e}"))
}

/// The IPFS node setting: "off" (never start it), "needed" (start it for Keep, Back up and
/// Publish, stop it IPFS_IDLE after; the default) or "always" (start it whenever asked).
fn ipfs_mode(s: &State) -> &'static str {
    match s.prefs.get("ipfsNode").and_then(|v| v.as_str()) {
        Some("off") => "off",
        Some("always") => "always",
        _ => "needed",
    }
}

fn stop_ipfs_module() {
    let _ = std::thread::Builder::new().name("fileverse-ipfs-stop".into()).spawn(|| {
        let _ = ipfs_module::IpfsModuleClient::new().stop_with_timeout(Duration::from_secs(15));
    });
}

/// A job's use of the IPFS node (see `need_node`). When the last one ends, the node stops
/// IPFS_IDLE later in "When needed" mode, unless another job needed it meanwhile.
struct NodeUse {
    state: Arc<Mutex<State>>,
    counted: bool,
}

impl Drop for NodeUse {
    fn drop(&mut self) {
        if !self.counted {
            return;
        }
        {
            let mut s = self.state.lock().unwrap();
            s.ipfs_users = s.ipfs_users.saturating_sub(1);
            s.ipfs_last_use = Some(Instant::now());
        }
        let state = self.state.clone();
        let _ = std::thread::Builder::new().name("fileverse-ipfs-idle".into()).spawn(move || {
            std::thread::sleep(IPFS_IDLE + Duration::from_secs(2));
            let idle = {
                let s = state.lock().unwrap();
                s.ipfs_users == 0 && ipfs_mode(&s) == "needed" && s.ipfs_last_use.map(|t| t.elapsed() >= IPFS_IDLE).unwrap_or(true)
            };
            if idle {
                stop_ipfs_module();
            }
        });
    }
}

impl FileverseCoreModuleImpl {
    /// This installation's review-document key (`fvdoc-key`, mode 600) and the name it signs
    /// with (Settings → Review documents; "Fileverse user" until set).
    fn fvdoc_me(&self) -> Result<(ed25519_dalek::SigningKey, String), String> {
        let s = self.state.lock().unwrap();
        let path = s.path("fvdoc-key").ok_or("no data directory")?;
        let name = s.prefs.get("fvdocName").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Fileverse user").to_string();
        drop(s);
        Ok((pin::load_or_create_key(&path)?, name))
    }
}

#[derive(Clone, Default)]
struct NodeInfo {
    source: String,
    api: String,
    gateway: String,
    peer_id: String,
}

impl FileverseCoreModuleImpl {
    /// The IPFS node to use for reading: ipfs_module's if it is running (or "Always on"),
    /// else the one configured in Settings, if it answers. Reading never starts the node in
    /// "When needed" mode: public gateways and Logos Storage serve it too.
    fn node(&self, probe: Duration) -> Option<NodeInfo> {
        self.node_start(probe, false)
    }

    /// For a job that needs the node (Keep, Back up, Publish): starts it unless the user turned
    /// it off. Keep the guard for the whole job; the node stops IPFS_IDLE after the last one.
    fn need_node(&self, probe: Duration) -> (Option<NodeInfo>, NodeUse) {
        let counted = {
            let mut s = self.state.lock().unwrap();
            let on = ipfs_mode(&s) != "off";
            if on {
                s.ipfs_users += 1;
            }
            on
        };
        (self.node_start(probe, true), NodeUse { state: self.state.clone(), counted })
    }

    fn node_start(&self, probe: Duration, need: bool) -> Option<NodeInfo> {
        let (try_module, mode) = {
            let s = self.state.lock().unwrap();
            (s.ipfs_module_absent_until.map(|t| Instant::now() > t).unwrap_or(true), ipfs_mode(&s))
        };
        if try_module && mode != "off" && !(need || mode == "always") {
            // only if it is already running: status never starts it
            match ipfs_module::IpfsModuleClient::new().status_with_timeout(Duration::from_secs(3)) {
                Ok(raw) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                        if v["running"] == true && !v["api"].as_str().unwrap_or("").is_empty() {
                            return Some(NodeInfo {
                                source: "ipfs_module".into(),
                                api: v["api"].as_str().unwrap_or("").into(),
                                gateway: v["gateway"].as_str().unwrap_or("").into(),
                                peer_id: v["peerId"].as_str().unwrap_or("").into(),
                            });
                        }
                    }
                }
                Err(_) => self.state.lock().unwrap().ipfs_module_absent_until = Some(Instant::now() + ABSENT_FOR),
            }
        } else if try_module && mode != "off" {
            match ipfs_module::IpfsModuleClient::new().endpoints_with_timeout(NODE_START) {
                Ok(raw) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                        if v["ok"] == true {
                            return Some(NodeInfo {
                                source: "ipfs_module".into(),
                                api: v["api"].as_str().unwrap_or("").into(),
                                gateway: v["gateway"].as_str().unwrap_or("").into(),
                                peer_id: v["peerId"].as_str().unwrap_or("").into(),
                            });
                        }
                    }
                }
                Err(_) => self.state.lock().unwrap().ipfs_module_absent_until = Some(Instant::now() + ABSENT_FOR),
            }
        }
        let (api, gw) = {
            let s = self.state.lock().unwrap();
            (
                if s.node_api.is_empty() { node::DEFAULT_API.to_string() } else { s.node_api.clone() },
                if s.node_gateway.is_empty() { node::DEFAULT_GATEWAY.to_string() } else { s.node_gateway.clone() },
            )
        };
        Node::new(&api, probe).id().ok().map(|id| NodeInfo {
            source: "settings".into(),
            api,
            gateway: gw,
            peer_id: id["peerId"].as_str().unwrap_or("").into(),
        })
    }

    /// Readers for this request: your node first, then gateways, then Logos Storage.
    fn gateways(&self, node: Option<&NodeInfo>) -> Gateways {
        let s = self.state.lock().unwrap();
        let list = s.gateway_list();
        let mut gw = Gateways::new(list, s.path("blocks"));
        if let Some(n) = node {
            if !n.gateway.is_empty() {
                gw.node = Some((n.gateway.clone(), n.api.clone()));
            }
        }
        // always: besides this device's own copies, links and manifests say where blocks are
        gw.extra.push(Box::new(StorageSource { map: s.storage.clone(), tmp: s.path("tmp").unwrap_or_else(std::env::temp_dir), why: Mutex::new(None) }));
        gw
    }

    fn new_job(&self) -> String {
        let mut s = self.state.lock().unwrap();
        s.seq += 1;
        let id = format!("j{}", s.seq);
        s.jobs.insert(id.clone(), Job { state: "pending", result: Value::Null, error: String::new(), progress: String::new(), started: now_ms() });
        id
    }

    /// Run `work` on its own thread; `done` updates state with the result.
    fn run_job<W, D>(&self, work: W, done: D) -> String
    where
        W: FnOnce(&FileverseCoreModuleImpl, &str) -> Result<Value, String> + Send + 'static,
        D: FnOnce(&mut State, &Value) + Send + 'static,
    {
        let id = self.new_job();
        let me = FileverseCoreModuleImpl { state: self.state.clone() };
        let job_id = id.clone();
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&me, &job_id)))
                .unwrap_or_else(|_| Err("internal error while running this job".into()));
            let mut s = me.state.lock().unwrap();
            if let Ok(v) = &r {
                done(&mut s, v);
            }
            let job = s.jobs.get_mut(&job_id).unwrap();
            match r {
                Ok(v) => {
                    job.state = "done";
                    job.result = v;
                }
                Err(e) => {
                    job.state = "failed";
                    job.error = e;
                }
            }
            drop(s);
            emit_job_changed(&job_id);
        });
        json!({ "ok": true, "jobId": id }).to_string()
    }

    fn set_progress(&self, job: &str, text: String) {
        let mut s = self.state.lock().unwrap();
        if let Some(j) = s.jobs.get_mut(job) {
            j.progress = text;
        }
        drop(s);
        emit_job_changed(job);
    }

    fn seed_chain_once(&self) {
        let seed = !self.state.lock().unwrap().chain_seeded;
        if seed {
            match seed_gnosis() {
                Ok(()) => self.state.lock().unwrap().chain_seeded = true,
                Err(e) => eprintln!("[fileverse_core] {e}"),
            }
        }
    }

    fn recent_blocks(&self, url: &str) -> Result<(Vec<String>, Vec<String>), String> {
        let s = self.state.lock().unwrap();
        let entry = s.recent.iter().find(|r| r["url"].as_str() == Some(url)).cloned().ok_or("open the document first")?;
        let strs = |k: &str| -> Vec<String> {
            entry[k].as_array().map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_string)).collect()).unwrap_or_default()
        };
        let (roots, blocks) = (strs("roots"), strs("blocks"));
        if blocks.is_empty() {
            return Err("reopen the document once with this version first".into());
        }
        Ok((roots, blocks))
    }

    /// The images a draft refers to: `fvimg:` URLs in its Markdown, and the pictures kept
    /// with it on this device (which may not be in the Markdown yet).
    fn draft_images(&self, draft_id: &str, markdown: &str) -> Vec<doc::ImageRef> {
        let mut refs: Vec<doc::ImageRef> = markdown
            .split("](")
            .skip(1)
            .filter_map(|p| doc::ImageRef::from_url(p.split(')').next().unwrap_or("")))
            .collect();
        if draft_id.chars().all(|c| c.is_ascii_alphanumeric()) && !draft_id.is_empty() {
            if let Some(dir) = self.state.lock().unwrap().drafts_dir() {
                if let Ok(rd) = std::fs::read_dir(dir.join(draft_id).join("img")) {
                    for e in rd.flatten() {
                        let file = e.file_name().to_string_lossy().to_string();
                        let local = format!("{draft_id}/{file}");
                        if !refs.iter().any(|r| r.local == local) {
                            let mime = match file.rsplit('.').next().unwrap_or("") {
                                "jpg" => "image/jpeg",
                                "gif" => "image/gif",
                                "webp" => "image/webp",
                                "svg" => "image/svg+xml",
                                _ => "image/png",
                            };
                            refs.push(doc::ImageRef { local, mime: mime.into(), width: "100%".into(), ..Default::default() });
                        }
                    }
                }
            }
        }
        refs
    }

    /// The editor's image bridge for a draft: each image as a file in the view's cache
    /// (a draft's own pictures are copied there now; others arrive with `image`), and each
    /// such file back to its reference.
    fn image_bridge(&self, _draft_id: &str, refs: Vec<doc::ImageRef>, cache: Option<PathBuf>) -> rich::Images {
        let drafts = self.state.lock().unwrap().drafts_dir();
        let by_name: HashMap<String, String> = refs.iter().map(|r| (image_cache_name(r), r.to_url())).collect();
        rich::Images {
            src_of: Box::new(move |r: &doc::ImageRef| {
                let c = cache.as_ref()?;
                let p = c.join(image_cache_name(r));
                if !r.local.is_empty() && !p.exists() {
                    let src = drafts.as_ref()?.join(local_image_path(&r.local)?);
                    std::fs::copy(src, &p).ok()?;
                }
                Some(format!("file://{}", p.display()))
            }),
            // (the view may add a query to make Qt load a picture again)
            url_of: Box::new(move |src: &str| by_name.get(src.split(['?', '#']).next()?.rsplit('/').next()?).cloned()),
        }
    }

    fn read_local_image(&self, local: &str) -> Result<Vec<u8>, String> {
        let dir = self.state.lock().unwrap().drafts_dir().ok_or("module not ready")?;
        let rel = local_image_path(local).ok_or("bad image reference")?;
        std::fs::read(dir.join(rel)).map_err(|_| "this draft's picture is no longer on this device".to_string())
    }

    /// `<module data>/chats/<draft id>.json`: beside the drafts, not among them (agents and the
    /// drafts list read every .json in drafts/).
    fn chat_path(&self, id: &str) -> Result<PathBuf, String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("bad draft id".into());
        }
        let dir = self.state.lock().unwrap().drafts_dir().ok_or("module not ready")?;
        let base = dir.parent().ok_or("module not ready")?.to_path_buf();
        Ok(base.join("chats").join(format!("{id}.json")))
    }

    /// A draft for a chat document: created, linked to Reflection note `note`, its team chat
    /// bound to `convo` in `module`, and marked to be shown. Returns its id.
    fn chat_doc_draft(&self, title: &str, markdown: &str, note: &str, convo: &str, module: &str) -> Result<String, String> {
        let c: Value = serde_json::from_str(&self.draft_create(title.to_string(), markdown.to_string(), String::new())).map_err(|e| e.to_string())?;
        let id = c["draft"]["id"].as_str().ok_or("could not create the draft")?.to_string();
        let l: Value = serde_json::from_str(&self.reflection_link(id.clone(), note.to_string())).map_err(|e| e.to_string())?;
        if l["ok"].as_bool() != Some(true) {
            return Err(l["error"].as_str().unwrap_or("could not link the draft").to_string());
        }
        self.bind_chat(&id, convo, module)?;
        *open_request().lock().unwrap() = id.clone();
        Ok(id)
    }

    /// Register a frame-synced document and ask its group for the state, from a thread of its
    /// own (a blocking call to another module from the module's thread can deadlock). Err when
    /// the chat module can't carry frames.
    fn frames_call(&self, id: String, convo: String, name: String, joining: bool) -> Result<(), String> {
        let dir = self.state.lock().unwrap().path("frames");
        fsync::init(dir);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new().name("fileverse-frames-reg".into())
            .spawn(move || { let _ = tx.send(fsync::register(&id, &convo, fsync::FRAME_MODULE, &name, joining)); })
            .map_err(|e| e.to_string())?;
        rx.recv_timeout(Duration::from_secs(35)).map_err(|_| "the chat module did not answer in time".to_string())?
    }

    fn bind_chat(&self, draft_id: &str, convo: &str, module: &str) -> Result<(), String> {
        let (p, mut d) = self.load_draft(draft_id)?;
        d["chat"] = json!({ "convo": convo, "since": now_ms(), "bound": true, "module": module });
        write_private(&p, &d.to_string());
        Ok(())
    }

    fn load_draft(&self, id: &str) -> Result<(PathBuf, Value), String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("bad draft id".into());
        }
        let dir = self.state.lock().unwrap().drafts_dir().ok_or("module not ready")?;
        let p = dir.join(format!("{id}.json"));
        let v: Value = serde_json::from_slice(&std::fs::read(&p).map_err(|_| "no such draft")?).map_err(|e| e.to_string())?;
        Ok((p, v))
    }
}

fn record_recent(s: &mut State, url: &str, v: &Value) {
    let blobs = v["provenance"]["blobs"].as_array().cloned().unwrap_or_default();
    let roots: Vec<Value> = blobs.iter().map(|b| b["cid"].clone()).collect();
    let blocks: Vec<Value> = blobs.iter().flat_map(|b| b["blocks"].as_array().cloned().unwrap_or_default()).collect();
    let prev = s.recent.iter().find(|r| r["url"].as_str() == Some(url)).cloned().unwrap_or(Value::Null);
    // A kept/stored copy is still that document only while it has the same CIDs
    // (compared as sets: publish and open list the same blocks in different orders).
    let set = |v: &Value| -> Vec<String> {
        let mut x: Vec<String> = v.as_array().map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_string)).collect()).unwrap_or_default();
        x.sort();
        x
    };
    let same = !roots.is_empty() && set(&prev["roots"]) == set(&json!(roots));
    let entry = json!({
        "url": url, "portal": v["portal"], "fileId": v["fileId"], "layout": v["layout"],
        "title": v["title"], "kind": v["kind"], "openedAt": now_ms(),
        "roots": roots, "blocks": blocks,
        "kept": if same { prev["kept"].clone() } else { Value::Null },
        "keptOn": if same { prev["keptOn"].clone() } else { Value::Null },
        "inStorage": if same { prev["inStorage"].clone() } else { Value::Null },
    });
    s.recent.retain(|r| r["url"].as_str() != Some(url));
    s.recent.insert(0, entry);
    s.recent.truncate(MAX_RECENT);
    s.save();
}

fn preview_json(markdown: &str) -> Value {
    match doc::load(&md::to_yjs(markdown)) {
        Ok(d) => json!(doc::tabs(&d)),
        Err(e) => json!({ "error": e }),
    }
}

fn draft_summary(d: &Value) -> Value {
    json!({
        "id": d["id"], "title": d["title"], "updatedAt": d["updatedAt"], "sourceUrl": d["sourceUrl"],
        "shared": d["reflection"]["id"].as_str().is_some(),
        "reflection": d["reflection"]["id"],
        "link": d["published"]["link"], "publishedAt": d["published"]["at"],
        "links": d["links"].as_array().cloned().unwrap_or_else(|| d["published"]["link"].as_str().map(|l| vec![json!(l)]).unwrap_or_default()),
    })
}

fn new_id() -> String {
    hex::encode(crate::crypto::random::<8>())
}

impl FileverseCoreModule for FileverseCoreModuleImpl {
    fn on_context_ready(&self, ctx: &RustModuleContext) {
        // Local state only: the 0.3 runtime refuses calls to other modules from here.
        let dir = PathBuf::from(&ctx.instance_persistence_path);
        // Decrypted images from the last run: Basecamp keeps module data in
        // <base>/module_data/<module>/… and views in <base>/plugins/<view>.
        if let Some(base) = dir.ancestors().find(|a| a.file_name().map(|n| n == "module_data").unwrap_or(false)).and_then(|m| m.parent()) {
            prune_image_cache(&base.join("plugins/fileverse_ui/imgcache"), Duration::ZERO);
        }
        let _ = std::fs::create_dir_all(dir.join("drafts"));
        let mut s = self.state.lock().unwrap();
        s.dir = Some(dir.clone());
        s.load(&dir);
        drop(s);
        // frame-synced chat documents (docs/FRAMES.md): load them and listen for their group
        fsync::init(Some(dir.join("frames")));
    }

    fn open(&self, url: String) -> String {
        let url = url.trim().to_string();
        let own = url.strip_prefix("fvown://").map(|r| r.to_string());
        if own.is_none() && !url.starts_with(publish::LINK_PREFIX) {
            if let Err(e) = viewer::parse_link(&url) {
                return err(e);
            }
        }
        let u2 = url.clone();
        self.run_job(
            move |me, _job| {
                me.seed_chain_once();
                let node = me.node(NODE_PROBE);
                let gw = me.gateways(node.as_ref());
                match own {
                    Some(rest) => {
                        let (portal, id) = rest.split_once('/').ok_or("bad fvown:// link")?;
                        let id: u64 = id.parse().map_err(|_| "bad file number")?;
                        let keys = {
                            let s = me.state.lock().unwrap();
                            s.keys.iter().find(|k| k.portal.eq_ignore_ascii_case(portal)).cloned()
                        }
                        .ok_or("no backup key stored for this portal")?;
                        backup::open(&ModuleRpc, &gw, &keys, id)
                    }
                    None => {
                        // Where a /document/<id> link may be: your portals, then ones opened before.
                        let known: Vec<String> = {
                            let s = me.state.lock().unwrap();
                            let mut v: Vec<String> = s.keys.iter().map(|k| k.portal.clone()).collect();
                            for r in &s.recent {
                                if let Some(p) = r["portal"].as_str().filter(|p| !p.is_empty()) {
                                    if !v.iter().any(|x| x.eq_ignore_ascii_case(p)) {
                                        v.push(p.to_string());
                                    }
                                }
                            }
                            v
                        };
                        viewer::open_link_in(&ModuleRpc, &gw, &url, &known)
                    }
                }
            },
            move |s, v| record_recent(s, &u2, v),
        )
    }

    fn job(&self, job_id: String) -> String {
        let s = self.state.lock().unwrap();
        match s.jobs.get(&job_id) {
            None => err("no such job (the core was restarted?)"),
            Some(j) => json!({
                "ok": true, "jobId": job_id, "state": j.state, "error": j.error, "progress": j.progress,
                "elapsedMs": now_ms().saturating_sub(j.started), "result": j.result,
            })
            .to_string(),
        }
    }

    fn snapshot(&self) -> String {
        let s = self.state.lock().unwrap();
        let portals: Vec<Value> = s.keys.iter().map(|k| json!(k)).collect();
        let drafts: Vec<Value> = s
            .drafts_dir()
            .and_then(|d| std::fs::read_dir(d).ok())
            .map(|it| {
                let mut v: Vec<Value> = it
                    .filter_map(|e| e.ok())
                    .filter_map(|e| std::fs::read(e.path()).ok())
                    .filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
                    .map(|d| draft_summary(&d))
                    .collect();
                v.sort_by(|a, b| b["updatedAt"].as_u64().cmp(&a["updatedAt"].as_u64()));
                v
            })
            .unwrap_or_default();
        // Recent entries carry their link keys; the view gets them so it can reopen,
        // and they never leave this device.
        json!({
            "ok": true,
            "version": env!("CARGO_PKG_VERSION"),
            "gateways": s.gateway_list(),
            "customGateways": !s.gateways.is_empty(),
            "rpc": "eth_rpc_module (chain 100)",
            "node": { "api": s.node_api, "gateway": s.node_gateway },
            "recent": s.recent,
            "portals": portals,
            "drafts": drafts,
            "storedBlocks": s.storage.len(),
            "prefs": s.prefs,
            "pending": s.jobs.values().filter(|j| j.state == "pending").count(),
        })
        .to_string()
    }

    fn set_pref(&self, key: String, value_json: String) -> String {
        let v: Value = serde_json::from_str(&value_json).unwrap_or(Value::String(value_json));
        let key = key.trim().to_string();
        if key.is_empty() || key.len() > 64 {
            return err("bad preference name");
        }
        let off = key == "ipfsNode" && v.as_str() == Some("off");
        let mut s = self.state.lock().unwrap();
        s.prefs.insert(key, v);
        s.save();
        if off {
            stop_ipfs_module();
        }
        json!({ "ok": true, "prefs": s.prefs }).to_string()
    }

    fn set_gateways(&self, gateways_json: String) -> String {
        let list: Vec<String> = match serde_json::from_str::<Vec<String>>(&gateways_json) {
            Ok(l) => l.into_iter().map(|g| g.trim().trim_end_matches('/').to_string()).filter(|g| !g.is_empty()).collect(),
            Err(_) => return err("gateways must be a JSON array of URLs"),
        };
        if let Some(bad) = list.iter().find(|g| !(g.starts_with("https://") || g.starts_with("http://"))) {
            return err(format!("not an http(s) URL: {bad}"));
        }
        let mut s = self.state.lock().unwrap();
        s.gateways = list;
        s.save();
        json!({ "ok": true, "gateways": s.gateway_list() }).to_string()
    }

    fn forget(&self, url: String) -> String {
        let mut s = self.state.lock().unwrap();
        let before = s.recent.len();
        s.recent.retain(|r| r["url"].as_str() != Some(url.as_str()));
        s.save();
        json!({ "ok": true, "removed": before - s.recent.len() }).to_string()
    }

    fn set_ipfs_node(&self, api_url: String, gateway_url: String) -> String {
        let (api, gw) = (api_url.trim().trim_end_matches('/').to_string(), gateway_url.trim().trim_end_matches('/').to_string());
        for u in [&api, &gw] {
            if !u.is_empty() && !(u.starts_with("http://") || u.starts_with("https://")) {
                return err(format!("not an http(s) URL: {u}"));
            }
        }
        let mut s = self.state.lock().unwrap();
        s.node_api = api;
        s.node_gateway = gw;
        s.save();
        json!({ "ok": true, "api": s.node_api, "gateway": s.node_gateway }).to_string()
    }

    fn node_status(&self) -> String {
        match self.node(Duration::from_secs(2)) {
            Some(n) => {
                let mode = ipfs_mode(&self.state.lock().unwrap());
                let mut v = json!({ "ok": true, "reachable": true, "mode": mode, "source": n.source, "api": n.api, "gateway": n.gateway, "peerId": n.peer_id });
                if n.source == "ipfs_module" {
                    if let Ok(raw) = ipfs_module::IpfsModuleClient::new().status_with_timeout(Duration::from_secs(5)) {
                        if let Ok(st) = serde_json::from_str::<Value>(&raw) {
                            for k in ["peers", "pins", "repoSize", "offline", "running"] {
                                v[k] = st[k].clone();
                            }
                        }
                    }
                }
                v
            }
            None => {
                let mode = ipfs_mode(&self.state.lock().unwrap());
                let why = match mode {
                    "off" => "the IPFS node is off (Settings)",
                    _ if self.state.lock().unwrap().ipfs_module_absent_until.map(|t| Instant::now() <= t).unwrap_or(false) => "no IPFS node: install the IPFS Node module, or run Kubo and set it in Settings",
                    "needed" => "the IPFS node starts when needed (Keep, Back up, Publish)",
                    _ => "no IPFS node: install the IPFS Node module, or run Kubo and set it in Settings",
                };
                json!({ "ok": true, "reachable": false, "mode": mode, "error": why })
            }
        }
        .to_string()
    }

    fn image(&self, image_json: String, view_dir: String) -> String {
        let r: doc::ImageRef = match serde_json::from_str(&image_json) {
            Ok(r) => r,
            Err(e) => return err(format!("bad image reference: {e}")),
        };
        let cache = if view_dir.trim().is_empty() {
            None
        } else {
            match image_cache_dir(&view_dir) {
                Ok(d) => Some(d),
                Err(e) => return err(e),
            }
        };
        self.run_job(
            move |me, _job| {
                let (mime, bytes) = if r.local.is_empty() {
                    let node = me.node(NODE_PROBE);
                    let gw = me.gateways(node.as_ref());
                    viewer::open_image(&gw, &r)?
                } else {
                    let b = me.read_local_image(&r.local)?;
                    (viewer::sniff_image(&b).to_string(), b)
                };
                match cache {
                    None => Ok(json!({ "ok": true, "cid": r.cid, "dataUri": format!("data:{mime};base64,{}", b64::encode(&bytes)) })),
                    Some(dir) => {
                        prune_image_cache(&dir, Duration::from_secs(24 * 3600));
                        // Not named by CID: the name says nothing about which image it is.
                        let path = dir.join(image_cache_name(&doc::ImageRef { mime: mime.clone(), ..r.clone() }));
                        std::fs::write(&path, &bytes).map_err(|e| format!("could not cache the image: {e}"))?;
                        Ok(json!({ "ok": true, "cid": r.cid, "fileUrl": format!("file://{}", path.display()) }))
                    }
                }
            },
            |_s, _v| {},
        )
    }

    fn diagram(&self, source: String, colors_json: String, view_dir: String) -> String {
        let colors: crate::diagram::Colors = serde_json::from_str(&colors_json).unwrap_or_default();
        let cache = match image_cache_dir(&view_dir) {
            Ok(d) => d,
            Err(e) => return err(e),
        };
        self.run_job(
            move |_me, _job| {
                let d = crate::diagram::render(&source, &colors)?;
                prune_image_cache(&cache, Duration::from_secs(24 * 3600));
                // named by what it shows and how: the same diagram is drawn once
                let id = format!("{source}\n{colors_json}");
                let path = cache.join(format!("d{}.svg", hex::encode(&Sha256::digest(id.as_bytes())[..12])));
                std::fs::write(&path, d.svg.as_bytes()).map_err(|e| format!("could not cache the diagram: {e}"))?;
                Ok(json!({ "ok": true, "fileUrl": format!("file://{}", path.display()), "width": d.width, "height": d.height }))
            },
            |_s, _v| {},
        )
    }

    fn check_update(&self, url: String) -> String {
        let entry = {
            let s = self.state.lock().unwrap();
            s.recent.iter().find(|r| r["url"].as_str() == Some(url.as_str())).cloned()
        };
        let Some(entry) = entry else { return err("this document is not among the recent ones") };
        let portal = entry["portal"].as_str().unwrap_or("").to_string();
        let file_id = entry["fileId"].as_u64();
        let roots: Vec<String> = entry["roots"].as_array().map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_string)).collect()).unwrap_or_default();
        self.run_job(
            move |_me, _job| {
                // Published Basecamp documents are content-addressed: they never change.
                let (Some(id), true) = (file_id, chain::valid_address(&portal)) else { return Ok(json!({ "ok": true, "changed": false })) };
                let rec = chain::read_file(&ModuleRpc, &portal, id)?;
                let same = |c: &str| c.is_empty() || roots.iter().any(|r| Cid::parse(r).map(|x| x.to_v1()).ok() == Cid::parse(c).map(|x| x.to_v1()).ok());
                let changed = !same(&rec.metadata_cid) || !same(&rec.content_cid);
                Ok(json!({ "ok": true, "changed": changed }))
            },
            |_s, _v| {},
        )
    }

    fn keep(&self, url: String) -> String {
        let (roots, blocks) = match self.recent_blocks(&url) {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        let u2 = url.clone();
        self.run_job(
            move |me, _job| {
                let (n, _use) = me.need_node(Duration::from_secs(2));
                let n = n.ok_or("no IPFS node is available (Settings → IPFS node: When needed or Always on)")?;
                let gw = me.gateways(Some(&n));
                let count = Node::new(&n.api, Duration::from_secs(60)).keep(&gw, &roots, &blocks)?;
                Ok(json!({ "ok": true, "blocks": count, "pinned": roots.len(), "node": n.source, "peerId": n.peer_id, "roots": roots }))
            },
            move |s, v| {
                if let Some(r) = s.recent.iter_mut().find(|r| r["url"].as_str() == Some(u2.as_str())) {
                    r["kept"] = v["roots"].clone();
                    r["keptOn"] = v["peerId"].clone();
                    r["keptAt"] = json!(now_ms());
                }
                s.save();
            },
        )
    }

    fn storage_status(&self) -> String {
        let client = storage_module::StorageModuleClient::new();
        match unwrap_result(client.peer_id_with_timeout(Duration::from_secs(3)), "Logos Storage") {
            Ok(id) => json!({ "ok": true, "available": true, "peerId": id }),
            Err(e) => json!({ "ok": true, "available": false, "error": e }),
        }
        .to_string()
    }

    fn copy_to_storage(&self, url: String) -> String {
        let (roots, blocks) = match self.recent_blocks(&url) {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        let u2 = url.clone();
        self.run_job(
            move |me, _job| {
                let (known, tmp) = {
                    let s = me.state.lock().unwrap();
                    (s.storage.clone(), s.path("tmp").unwrap_or_else(std::env::temp_dir))
                };
                let gw = me.gateways(None);
                let added = copy_blocks_to_storage(&gw, &blocks, &known, &tmp)?;
                let map: HashMap<&String, &String> = added.iter().map(|(k, (c, _))| (k, c)).collect();
                Ok(json!({ "ok": true, "copied": added.len(), "alreadyThere": blocks.len() - added.len(), "roots": roots, "added": map }))
            },
            move |s, v| {
                if let Some(m) = v["added"].as_object() {
                    for (k, c) in m {
                        // sizes come from the block cache, which holds every copied block
                        let size = s.path("blocks").and_then(|d| std::fs::metadata(d.join(k)).ok()).map(|m| m.len()).unwrap_or(0);
                        s.storage.insert(k.clone(), (c.as_str().unwrap_or("").to_string(), size));
                    }
                }
                if let Some(r) = s.recent.iter_mut().find(|r| r["url"].as_str() == Some(u2.as_str())) {
                    r["inStorage"] = v["roots"].clone();
                }
                s.save();
            },
        )
    }

    fn import_backup(&self, backup_json: String) -> String {
        let t = backup_json.trim();
        let text = if t.starts_with('{') {
            t.to_string()
        } else {
            let path = t.strip_prefix("file://").unwrap_or(t);
            match std::fs::read_to_string(path) {
                Ok(s) => s,
                Err(e) => return err(format!("could not read {path}: {e}")),
            }
        };
        let keys = match backup::parse(&text) {
            Ok(k) => k,
            Err(e) => return err(e),
        };
        let mut s = self.state.lock().unwrap();
        for k in &keys {
            s.keys.retain(|x| !x.portal.eq_ignore_ascii_case(&k.portal));
            s.keys.push(k.clone());
        }
        s.save_keys();
        json!({ "ok": true, "portals": keys }).to_string()
    }

    fn forget_portal(&self, portal: String) -> String {
        let mut s = self.state.lock().unwrap();
        let before = s.keys.len();
        s.keys.retain(|k| !k.portal.eq_ignore_ascii_case(&portal));
        s.save_keys();
        json!({ "ok": true, "removed": before - s.keys.len() }).to_string()
    }

    fn list_portal(&self, portal: String) -> String {
        let keys = {
            let s = self.state.lock().unwrap();
            s.keys.iter().find(|k| k.portal.eq_ignore_ascii_case(&portal)).cloned()
        };
        let Some(keys) = keys else { return err("no backup key stored for this portal") };
        self.run_job(
            move |me, job| {
                me.seed_chain_once();
                let node = me.node(NODE_PROBE);
                let gw = me.gateways(node.as_ref());
                me.set_progress(job, "reading the portal on Gnosis".into());
                let files = backup::list_with_progress(&ModuleRpc, &gw, &keys, MAX_PORTAL_FILES, &|done, all| {
                    me.set_progress(job, format!("reading files {done}/{all}"));
                })?;
                let files: Vec<Value> = files
                    .into_iter()
                    .map(|mut f| {
                        f["url"] = json!(format!("fvown://{}/{}", keys.portal, f["fileId"]));
                        f
                    })
                    .collect();
                Ok(json!({ "ok": true, "portal": keys.portal, "files": files }))
            },
            |s, v| {
                let portal = v["portal"].as_str().unwrap_or("").to_string();
                let e = s.portal_entry(&portal);
                e["files"] = v["files"].clone();
                e["listedAt"] = json!(now_ms());
                s.save_portals();
            },
        )
    }

    fn portal_files(&self, portal: String) -> String {
        let mut s = self.state.lock().unwrap();
        let e = s.portal_entry(&portal).clone();
        json!({ "ok": true, "portal": portal, "files": e["files"], "listedAt": e["listedAt"], "backup": e["backup"] }).to_string()
    }

    fn backup_portal(&self, portal: String) -> String {
        let files = {
            let mut s = self.state.lock().unwrap();
            s.portal_entry(&portal)["files"].as_array().cloned().unwrap_or_default()
        };
        // Encrypted blocks need no key to be kept: files we cannot open yet (post-quantum
        // locks) are backed up too, for the day they can be.
        let files: Vec<Value> = files.into_iter().filter(|f| f.get("cids").is_some()).collect();
        if files.is_empty() {
            return err("list the portal first (with this version), then back it up");
        }
        let portal2 = portal.clone();
        self.run_job(
            move |me, job| {
                let (node, _use) = me.need_node(Duration::from_secs(2));
                let gw = me.gateways(node.as_ref());
                // 1. every block onto this device (the verified block cache)
                let fetched = backup::fetch_files(&gw, &files, &|done, all| me.set_progress(job, format!("fetching files {done}/{all}")));
                let ok: Vec<&Value> = fetched.iter().filter(|f| f.get("error").is_none()).collect();
                let failed: Vec<Value> = fetched.iter().filter(|f| f.get("error").is_some()).cloned().collect();
                let roots: Vec<String> = ok.iter().flat_map(|f| f["roots"].as_array().cloned().unwrap_or_default()).filter_map(|c| c.as_str().map(str::to_string)).collect();
                let blocks: Vec<String> = ok.iter().flat_map(|f| f["blocks"].as_array().cloned().unwrap_or_default()).filter_map(|c| c.as_str().map(str::to_string)).collect();
                let mut out = json!({ "ok": true, "portal": portal2, "files": fetched.len(), "fetched": ok.len(), "failed": failed, "blocks": blocks.len() });
                let mut notes = vec![];
                // 2. pinned on your IPFS node
                match &node {
                    Some(n) => {
                        me.set_progress(job, format!("pinning {} blocks on your IPFS node", blocks.len()));
                        match Node::new(&n.api, Duration::from_secs(120)).keep(&gw, &roots, &blocks) {
                            Ok(_) => {
                                out["ipfs"] = json!(n.source);
                                out["peerId"] = json!(n.peer_id);
                            }
                            Err(e) => notes.push(format!("IPFS: {e}")),
                        }
                    }
                    None => notes.push("IPFS: no node available".into()),
                }
                // 3. copied into Logos Storage
                let (known, tmp) = {
                    let s = me.state.lock().unwrap();
                    (s.storage.clone(), s.path("tmp").unwrap_or_else(std::env::temp_dir))
                };
                let todo = blocks.iter().filter(|b| !known.contains_key(*b)).count();
                me.set_progress(job, format!("copying {todo} blocks to Logos Storage"));
                match copy_blocks_to_storage(&gw, &blocks, &known, &tmp) {
                    Ok(added) => {
                        let map: HashMap<&String, Value> = added.iter().map(|(k, (c, n))| (k, json!([c, n]))).collect();
                        out["storage"] = json!(map);
                    }
                    Err(e) => notes.push(format!("Logos Storage: {e}")),
                }
                out["notes"] = json!(notes);
                out["perFile"] = json!(fetched);
                Ok(out)
            },
            move |s, v| {
                if let Some(m) = v["storage"].as_object() {
                    for (k, e) in m {
                        if let (Some(c), Some(n)) = (e[0].as_str(), e[1].as_u64()) {
                            s.storage.insert(k.clone(), (c.to_string(), n));
                        }
                    }
                }
                let ipfs = v.get("ipfs").is_some();
                let storage = v.get("storage").is_some();
                let peer = v["peerId"].clone();
                let at = now_ms();
                let e = s.portal_entry(&portal);
                for f in v["perFile"].as_array().cloned().unwrap_or_default() {
                    if f.get("error").is_some() {
                        continue;
                    }
                    let id = f["fileId"].to_string();
                    e["backup"][id] = json!({ "roots": f["roots"], "local": true, "ipfs": ipfs, "keptOn": peer, "storage": storage, "at": at });
                }
                s.save();
                s.save_portals();
            },
        )
    }

    fn download_file(&self, title: String, ext: String, content: String) -> String {
        let ext: String = ext.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
        if ext.is_empty() {
            return err("no file type");
        }
        let dir = downloads_dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return err(format!("could not make {}: {e}", dir.display()));
        }
        let path = free_path(&dir, &safe_file_name(&title), &ext);
        match std::fs::write(&path, content.as_bytes()) {
            Ok(()) => json!({ "ok": true, "path": path.display().to_string(), "bytes": content.len() }).to_string(),
            Err(e) => err(format!("could not write {}: {e}", path.display())),
        }
    }

    fn preview(&self, markdown: String) -> String {
        json!({ "ok": true, "tabs": preview_json(&markdown) }).to_string()
    }

    fn draft_create(&self, title: String, markdown: String, source_url: String) -> String {
        let dir = match self.state.lock().unwrap().drafts_dir() {
            Some(d) => d,
            None => return err("module not ready"),
        };
        let id = new_id();
        let d = json!({
            "id": id, "title": if title.trim().is_empty() { "Untitled".to_string() } else { title },
            "markdown": markdown, "sourceUrl": source_url, "createdAt": now_ms(), "updatedAt": now_ms(),
            "secret": b64::encode(&crate::crypto::random::<32>()),
        });
        write_private(&dir.join(format!("{id}.json")), &d.to_string());
        let mut out = d.clone();
        out.as_object_mut().unwrap().remove("secret");
        out["preview"] = preview_json(d["markdown"].as_str().unwrap_or(""));
        json!({ "ok": true, "draft": out }).to_string()
    }

    fn draft_save(&self, draft_id: String, title: String, markdown: String, base: String) -> String {
        let (p, mut d) = match self.load_draft(&draft_id) {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        let current = d["updatedAt"].as_u64().map(|n| n.to_string()).unwrap_or_default();
        if !base.trim().is_empty() && base.trim() != current {
            let mut out = d.clone();
            out.as_object_mut().unwrap().remove("secret");
            out["preview"] = preview_json(d["markdown"].as_str().unwrap_or(""));
            return json!({ "ok": false, "conflict": true, "error": "this draft was changed outside the editor", "draft": out }).to_string();
        }
        d["title"] = json!(if title.trim().is_empty() { "Untitled".to_string() } else { title });
        d["markdown"] = json!(markdown);
        d["updatedAt"] = json!(now_ms());
        write_private(&p, &d.to_string());
        let mut out = d.clone();
        out.as_object_mut().unwrap().remove("secret");
        out["preview"] = preview_json(d["markdown"].as_str().unwrap_or(""));
        json!({ "ok": true, "draft": out }).to_string()
    }

    fn draft_save_rich(&self, draft_id: String, title: String, html: String, base: String) -> String {
        let saved = self.load_draft(&draft_id).ok().and_then(|(_, d)| d["markdown"].as_str().map(str::to_string)).unwrap_or_default();
        let refs = self.draft_images(&draft_id, &saved);
        let md = rich::with_images(self.image_bridge(&draft_id, refs, None), || rich::to_md(&html));
        // the editor keeps no code languages: give them back from the draft as saved
        let md = rich::restore_code_langs(&md, &saved);
        self.draft_save(draft_id, title, md, base)
    }

    fn rich_html(&self, markdown: String, draft_id: String, view_dir: String) -> String {
        let cache = if view_dir.trim().is_empty() { None } else { image_cache_dir(&view_dir).ok() };
        let refs = self.draft_images(&draft_id, &markdown);
        let pending: Vec<doc::ImageRef> = match &cache {
            Some(c) => refs.iter().filter(|r| r.local.is_empty() && !c.join(image_cache_name(r)).exists()).cloned().collect(),
            None => vec![],
        };
        let html = rich::with_images(self.image_bridge(&draft_id, refs, cache), || rich::to_html(&markdown));
        json!({ "ok": true, "html": html, "pending": pending }).to_string()
    }

    fn rich_block(&self, html: String, index: String, kind: String, draft_id: String, view_dir: String) -> String {
        let cache = if view_dir.trim().is_empty() { None } else { image_cache_dir(&view_dir).ok() };
        let saved = self.load_draft(&draft_id).ok().and_then(|(_, d)| d["markdown"].as_str().map(str::to_string)).unwrap_or_default();
        let refs = self.draft_images(&draft_id, &saved);
        let bridge = self.image_bridge(&draft_id, refs, cache);
        match rich::with_images(bridge, || rich::set_block(&html, rich::At::parse(&index), &kind)) {
            Ok(h) => json!({ "ok": true, "html": h }).to_string(),
            Err(e) => err(e),
        }
    }

    fn draft_add_image(&self, draft_id: String, path: String, view_dir: String) -> String {
        if self.load_draft(&draft_id).is_err() {
            return err("no such draft");
        }
        let raw = path.trim().trim_start_matches("file://");
        let raw = percent_decode(raw);
        let bytes = match std::fs::metadata(&raw) {
            Ok(m) if m.len() > 25 * 1024 * 1024 => return err("that picture is larger than 25 MB"),
            Ok(_) => match std::fs::read(&raw) {
                Ok(b) => b,
                Err(e) => return err(format!("could not read the picture: {e}")),
            },
            Err(e) => return err(format!("could not read the picture: {e}")),
        };
        let mime = viewer::sniff_image(&bytes);
        if !mime.starts_with("image/") {
            return err("that file is not a picture this app shows (PNG, JPEG, GIF, WebP or SVG)");
        }
        let Some(dir) = self.state.lock().unwrap().drafts_dir() else { return err("module not ready") };
        let img_dir = dir.join(&draft_id).join("img");
        let _ = std::fs::create_dir_all(&img_dir);
        let file = format!("{}.{}", hex::encode(&Sha256::digest(&bytes)[..12]), ext_of(mime));
        if let Err(e) = std::fs::write(img_dir.join(&file), &bytes) {
            return err(format!("could not keep the picture with the draft: {e}"));
        }
        let r = doc::ImageRef { local: format!("{draft_id}/{file}"), mime: mime.into(), width: "100%".into(), ..Default::default() };
        let src = if view_dir.trim().is_empty() {
            None
        } else {
            image_cache_dir(&view_dir).ok().and_then(|c| {
                let p = c.join(image_cache_name(&r));
                std::fs::write(&p, &bytes).ok().map(|_| format!("file://{}", p.display()))
            })
        };
        let name = std::path::Path::new(&raw).file_stem().and_then(|n| n.to_str()).unwrap_or("").replace(['[', ']'], "");
        json!({
            "ok": true,
            "md": format!("![{name}]({})", r.to_url()),
            "html": src.map(|s| format!("<img src=\"{s}\" width=\"520\" alt=\"{name}\" />")).unwrap_or_default(),
        })
        .to_string()
    }

    fn open_link(&self, url: String) -> String {
        let Some(url) = crate::viewer::safe_link(&url) else {
            return err("only web (http, https) and mail links open");
        };
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        match std::process::Command::new(opener)
            .arg(&url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                // reap it when it is done
                std::thread::spawn(move || child.wait());
                json!({ "ok": true }).to_string()
            }
            Err(e) => err(format!("could not open the link ({opener}: {e})")),
        }
    }

    fn rich_kind(&self, html: String, index: String) -> String {
        json!({ "ok": true, "kind": rich::kind_at(&html, rich::At::parse(&index)) }).to_string()
    }

    fn reflection_link(&self, draft_id: String, note_id: String) -> String {
        let (p, mut d) = match self.load_draft(&draft_id) {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        let note = note_id.trim().to_lowercase();
        if note.is_empty() {
            if let Some(o) = d.as_object_mut() {
                o.remove("reflection");
            }
        } else {
            if note.len() != 64 || !note.chars().all(|c| c.is_ascii_hexdigit()) {
                return err("a Reflection note id is 64 hex characters");
            }
            d["reflection"] = json!({ "id": note, "since": now_ms() });
        }
        write_private(&p, &d.to_string());
        json!({ "ok": true }).to_string()
    }

    fn reflection_call(&self, method: String, args_json: String) -> String {
        const ALLOWED: &[&str] = &["state", "create_document", "join_document", "set_text", "set_cursor", "settings", "set_settings", "set_chat_address"];
        if !ALLOWED.contains(&method.as_str()) {
            return err(format!("not a reflection_core call Fileverse makes: {method}"));
        }
        let args: Value = match serde_json::from_str(&args_json) {
            Ok(v @ Value::Array(_)) => v,
            _ => return err("arguments must be a JSON array"),
        };
        // a frame-synced chat document (docs/FRAMES.md) answers here, in reflection_core's shapes
        let doc = args[0].as_str().unwrap_or("").to_string();
        if !doc.is_empty() && fsync::is_frame_doc(&doc) {
            let s = |i: usize| args[i].as_str().unwrap_or("").to_string();
            return match method.as_str() {
                "state" => fsync::state(&doc),
                "set_text" => fsync::set_text(&doc, &s(1), &s(2)),
                "set_cursor" | "set_chat_address" => json!({ "ok": true, "changed": false }),
                _ => json!({ "ok": false, "error": format!("{method} is not available for a document synced in its chat group") }),
            }
            .to_string();
        }
        // Not from the module's own thread (a blocking call between modules there can
        // deadlock): a short-lived thread makes it, this one waits for the answer.
        let (tx, rx) = std::sync::mpsc::channel();
        let m = method.clone();
        let spawned = std::thread::Builder::new().name("fileverse-reflection".into()).spawn(move || {
            let r = logos_rust_sdk::LogosModuleSDK::new()
                .plugin("reflection_core")
                .call_json_with_timeout(&m, &args, Duration::from_secs(10));
            let _ = tx.send(r);
        });
        if spawned.is_err() {
            return err("could not reach reflection_core");
        }
        match rx.recv_timeout(Duration::from_secs(12)) {
            Ok(Ok(Value::String(s))) => s,
            Ok(Ok(v)) => v.to_string(),
            Ok(Err(e)) => err(format!("reflection_core is not installed or not answering ({e:?})")),
            Err(_) => err("reflection_core did not answer in time"),
        }
    }

    fn chat_call(&self, method: String, args_json: String) -> String {
        const ALLOWED: &[&str] = &["init", "status", "get_address", "get_display_name", "create_group_conversation",
            "add_group_members", "list_conversations", "get_messages", "list_group_members", "send_message", "set_display_name",
            "get_debug_data"];
        if !ALLOWED.contains(&method.as_str()) {
            return err(format!("not a chat_module call Fileverse makes: {method}"));
        }
        let args: Value = match serde_json::from_str(&args_json) {
            Ok(v @ Value::Array(_)) => v,
            _ => return err("arguments must be a JSON array"),
        };
        // From a thread of its own, never the module's (a blocking call between modules there
        // can deadlock). chat_module answers reads at once; init returns before delivery is up.
        let (tx, rx) = std::sync::mpsc::channel();
        let m = method.clone();
        let spawned = std::thread::Builder::new().name("fileverse-chat".into()).spawn(move || {
            let name = chat_module_name();
            let r = logos_rust_sdk::LogosModuleSDK::new()
                .plugin(name)
                .call_json_with_timeout(&m, &args, Duration::from_secs(20));
            let _ = tx.send((name, r));
        });
        if spawned.is_err() {
            return err("could not reach chat_module");
        }
        match rx.recv_timeout(Duration::from_secs(30)) {
            // `result` methods answer { success, value, error }; reads answer the value itself
            Ok((name, Ok(v))) => match chat_result(v) {
                Ok(v) => json!({ "ok": true, "value": v, "module": name }).to_string(),
                Err(e) => err(e),
            },
            Ok((name, Err(e))) => err(format!("{name} is not installed or not answering ({e:?})")),
            Err(_) => err("chat_module did not answer in time"),
        }
    }

    fn chat_link(&self, draft_id: String, convo_id: String) -> String {
        let (p, mut d) = match self.load_draft(&draft_id) {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        let c = convo_id.trim().to_string();
        if c.len() > 128 || !c.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_') {
            return err("not a chat conversation id");
        }
        if let Some(o) = d.as_object_mut() {
            let keep = o.get("chat").filter(|v| v["convo"].as_str() == Some(c.as_str()) && v["bound"].as_bool() == Some(true)).is_some();
            if c.is_empty() { o.remove("chat"); } else if !keep { o.insert("chat".into(), json!({ "convo": c, "since": now_ms() })); }
        }
        write_private(&p, &d.to_string());
        json!({ "ok": true }).to_string()
    }

    fn open_chat_doc(&self, convo_id: String, title: String, chat_module: String) -> String {
        let (convo, module) = match chat_bind_args(&convo_id, &chat_module) {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        let title = if title.trim().is_empty() { "Chat notes".to_string() } else { title.trim().chars().take(120).collect() };
        // chat_module_persist with frames: the document syncs inside the group (docs/FRAMES.md)
        if module == fsync::FRAME_MODULE {
            let id = crate::frames::new_id();
            match self.frames_call(id.clone(), convo.clone(), title.clone(), false) {
                Ok(()) => {
                    let draft_id = match self.chat_doc_draft(&title, "", &id, &convo, module) {
                        Ok(d) => d,
                        Err(e) => return err(e),
                    };
                    eprintln!("fileverse_core: open_chat_doc: draft {draft_id}, frame doc {id}, chat {module}:{convo}");
                    return json!({ "ok": true, "draftId": draft_id, "joinId": id, "engine": "frames" }).to_string();
                }
                Err(e) => eprintln!("fileverse_core: open_chat_doc: no frames ({e}), using Reflection"),
            }
        }
        let r: Value = serde_json::from_str(&self.reflection_call("create_document".into(), json!([title]).to_string())).unwrap_or(Value::Null);
        let note = match r["id"].as_str() {
            Some(id) if r["ok"].as_bool() != Some(false) => id.to_string(),
            _ => return err(format!("Reflection could not create the document: {}", r["error"].as_str().unwrap_or("no answer"))),
        };
        let draft_id = match self.chat_doc_draft(&title, "", &note, &convo, module) {
            Ok(id) => id,
            Err(e) => return err(e),
        };
        eprintln!("fileverse_core: open_chat_doc: draft {draft_id}, note {note}, chat {module}:{convo}");
        json!({ "ok": true, "draftId": draft_id, "joinId": note }).to_string()
    }

    fn join_chat_doc(&self, join_id: String, convo_id: String, chat_module: String, title: String) -> String {
        let (convo, module) = match chat_bind_args(&convo_id, &chat_module) {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        let note = join_id.trim().rsplit(':').next().unwrap_or("").trim().to_lowercase();
        if note.len() != 64 || !note.chars().all(|c| c.is_ascii_hexdigit()) {
            return err("not a Fileverse shared document id (64 hex characters)");
        }
        // a draft already linked to this note: bind its chat and show it
        let existing = self.state.lock().unwrap().drafts_dir().and_then(|d| std::fs::read_dir(d).ok()).and_then(|it| {
            it.filter_map(|e| e.ok())
                .filter_map(|e| std::fs::read(e.path()).ok())
                .filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
                .find(|d| d["reflection"]["id"].as_str() == Some(note.as_str()))
                .and_then(|d| d["id"].as_str().map(String::from))
        });
        if let Some(id) = existing {
            if let Err(e) = self.bind_chat(&id, &convo, module) {
                return err(e);
            }
            *open_request().lock().unwrap() = id.clone();
            return json!({ "ok": true, "draftId": id }).to_string();
        }
        if module == fsync::FRAME_MODULE {
            let given = title.trim().chars().take(120).collect::<String>();
            let name = if given.is_empty() { "Shared document".to_string() } else { given };
            match self.frames_call(note.clone(), convo.clone(), name.clone(), true) {
                Ok(()) => {
                    let draft_id = match self.chat_doc_draft(&name, "", &note, &convo, module) {
                        Ok(d) => d,
                        Err(e) => return err(e),
                    };
                    eprintln!("fileverse_core: join_chat_doc: draft {draft_id}, frame doc {note}, chat {module}:{convo}");
                    return json!({ "ok": true, "draftId": draft_id, "engine": "frames" }).to_string();
                }
                Err(e) => eprintln!("fileverse_core: join_chat_doc: no frames ({e}), using Reflection"),
            }
        }
        let j: Value = serde_json::from_str(&self.reflection_call("join_document".into(), json!([note]).to_string())).unwrap_or(Value::Null);
        if j["ok"].as_bool() != Some(true) {
            return err(format!("Reflection could not join the document: {}", j["error"].as_str().unwrap_or("no answer")));
        }
        let given = title.trim().chars().take(120).collect::<String>();
        let name = j["current"]["name"].as_str().filter(|n| !n.is_empty() && *n != "Untitled")
            .map(String::from)
            .unwrap_or_else(|| if given.is_empty() { "Shared document".to_string() } else { given });
        let text = j["current"]["text"].as_str().unwrap_or("");
        let draft_id = match self.chat_doc_draft(&name, &note_to_markdown(text), &note, &convo, module) {
            Ok(id) => id,
            Err(e) => return err(e),
        };
        eprintln!("fileverse_core: join_chat_doc: draft {draft_id}, note {note}, chat {module}:{convo}");
        json!({ "ok": true, "draftId": draft_id }).to_string()
    }

    fn take_open_request(&self) -> String {
        let id = std::mem::take(&mut *open_request().lock().unwrap());
        json!({ "ok": true, "draftId": id }).to_string()
    }

    fn ai_call(&self, method: String, args_json: String) -> String {
        const ALLOWED: &[&str] = &["sessionChat", "job", "jobDelta", "cancel", "closeSession", "sessions"];
        if !ALLOWED.contains(&method.as_str()) {
            return err(format!("not an AI Gateway call Fileverse makes: {method}"));
        }
        // `{ provider, args }`: the module that answered the ai.session intent (its result names
        // it) and the arguments, as the ai-session/1 contract defines them. Any app that offers
        // ai.session and implements the contract works; Fileverse depends on none of them.
        // A bare array is how views before 0.22 called: AI Gateway's core, then the only provider.
        let (provider, args) = match serde_json::from_str::<Value>(&args_json) {
            Ok(v @ Value::Array(_)) => ("ai_gateway_core".to_string(), v),
            Ok(Value::Object(mut o)) => match (o.remove("provider"), o.remove("args")) {
                (Some(Value::String(p)), Some(a @ Value::Array(_))) => (p, a),
                _ => return err("arguments must be { provider, args: [...] }"),
            },
            _ => return err("arguments must be { provider, args: [...] }"),
        };
        if provider.is_empty() || provider.len() > 64 || !provider.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return err(format!("not a module name: {provider}"));
        }
        // as reflection_call: not from the module's own thread
        let (tx, rx) = std::sync::mpsc::channel();
        let m = method.clone();
        let target = provider.clone();
        let spawned = std::thread::Builder::new().name("fileverse-ai".into()).spawn(move || {
            let r = logos_rust_sdk::LogosModuleSDK::new()
                .plugin(&target)
                .call_json_with_timeout(&m, &args, Duration::from_secs(15));
            let _ = tx.send(r);
        });
        if spawned.is_err() {
            return err("could not reach the AI app");
        }
        match rx.recv_timeout(Duration::from_secs(17)) {
            Ok(Ok(Value::String(s))) => s,
            Ok(Ok(v)) => v.to_string(),
            Ok(Err(e)) => json!({ "ok": false, "absent": true, "error": format!("the AI app ({provider}) is not installed or not answering ({e:?})") }).to_string(),
            Err(_) => err(format!("the AI app ({provider}) did not answer in time")),
        }
    }

    fn pin_identity(&self) -> String {
        let Some(path) = self.state.lock().unwrap().path("pin-key") else { return err("no data directory") };
        match pin::load_or_create_key(&path) {
            Ok(k) => json!({ "ok": true, "key": pin::public_hex(&k), "nameEntry": pin::NAME_ENTRY,
                             "hub": { "key": pin::HUB_KEY, "storagePeer": pin::HUB_STORAGE_PEER, "storageAddr": pin::HUB_STORAGE_ADDR } }).to_string(),
            Err(e) => err(e),
        }
    }

    fn pin_keep(&self, draft_id: String) -> String {
        let (path, d) = match self.load_draft(&draft_id) {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        let Some(link) = d["published"]["link"].as_str().map(str::to_string) else { return err("publish the document first") };
        // what Publish put where: the link's blocks, and each one's Logos Storage CID
        let (blocks, storage, key_path) = {
            let s = self.state.lock().unwrap();
            let blocks: Vec<String> = s.recent.iter().find(|r| r["url"].as_str() == Some(&link))
                .and_then(|r| r["blocks"].as_array())
                .map(|a| a.iter().filter_map(|b| b.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let storage: Vec<String> = blocks.iter().filter_map(|b| s.storage.get(b).map(|(c, _)| c.clone())).collect();
            (blocks, storage, s.path("pin-key"))
        };
        // v1.1: the LNS name this installation's key is listed on (Settings), if any
        let name: Option<String> = match self.state.lock().unwrap().prefs.get("pinName").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()) {
            Some(n) => match pin::normalize_name(n) {
                Ok(n) => Some(n),
                Err(e) => return err(e),
            },
            None => None,
        };
        if blocks.is_empty() {
            return err("this device does not know the published document's blocks any more: publish it again");
        }
        if storage.is_empty() {
            return err("the document is not in Logos Storage on this device: publish it again with Logos Storage running");
        }
        let Some(key_path) = key_path else { return err("no data directory") };
        let key = match pin::load_or_create_key(&key_path) {
            Ok(k) => k,
            Err(e) => return err(e),
        };
        let link2 = link.clone();
        self.run_job(
            move |me, job| {
                // 1. this device's Storage node holds the blocks: connect it to the hub, so the
                //    hub can fetch them over this connection even from behind NAT
                me.set_progress(job, "Connecting to the public cache…".into());
                let st = storage_module::StorageModuleClient::new();
                let _ = st.connect_with_timeout(pin::HUB_STORAGE_PEER, &json!([pin::HUB_STORAGE_ADDR]), Duration::from_secs(20));
                let info = st.debug_with_timeout(Duration::from_secs(10)).ok().map(|v| match v {
                    Value::String(t) => serde_json::from_str(&t).unwrap_or(Value::Null),
                    v => v,
                }).unwrap_or(Value::Null);
                let peer = info["id"].as_str().map(str::to_string)
                    .or_else(|| unwrap_result(st.peer_id_with_timeout(Duration::from_secs(5)), "").ok().and_then(|v| v.as_str().map(str::to_string)))
                    .unwrap_or_default();
                let addrs: Vec<String> = ["announceAddresses", "addrs"].iter()
                    .filter_map(|k| info[*k].as_array())
                    .flatten().filter_map(|a| a.as_str().map(str::to_string)).collect();
                // 2. Delivery: listen for the answer first, then ask
                me.set_progress(job, "Sending the request over Logos Delivery…".into());
                let mut proxy = logos_rust_sdk::LogosModuleSDK::new().plugin("delivery_module");
                let events = proxy.on("messageReceived").map_err(|e| format!("Logos Delivery: {e:?}"))?;
                delivery_up(&proxy, pin::STATUS_TOPIC)?;
                // Logos Storage only: the cache keeps no IPFS copies (Václav, 2026-11-26)
                let mut ids: Vec<String> = vec![];
                for (sc, ic) in pin::chunks(&storage, &[]) {
                    let id = pin::new_id();
                    let req = pin::request(&key, "pin", &id, "fileverse", &sc, &ic, &peer, &addrs, now_ms(), name.as_deref());
                    let payload = json!({ "_bytes": b64::encode(req.to_string().as_bytes()) });
                    // Delivery 0.4 refuses a send while the node has no peer yet ("NotConnected")
                    // where 0.3 queued it: a node just created needs a few seconds to find peers
                    let t_send = Instant::now();
                    let sent = loop {
                        let r = delivery_ok(proxy.call_json_with_timeout("send", &json!([pin::REQUEST_TOPIC, payload]), Duration::from_secs(30)));
                        match &r {
                            Err(e) if e.contains("NotConnected") && t_send.elapsed() < Duration::from_secs(90) => {
                                me.set_progress(job, "Waiting for Logos Delivery to find peers…".into());
                                std::thread::sleep(Duration::from_secs(3));
                            }
                            _ => break r,
                        }
                    };
                    if let Err(e) = sent {
                        if e.to_lowercase().contains("rln") || e.to_lowercase().contains("membership") {
                            return Err(format!("sending on Logos Delivery needs an RLN membership on this Basecamp ({e})"));
                        }
                        return Err(format!("Logos Delivery could not send the request ({e})"));
                    }
                    ids.push(id);
                }
                // 3. the hub's signed answers (relays repeat them: one per request and state)
                me.set_progress(job, "Waiting for the public cache to copy it (while this Basecamp stays online)…".into());
                let mut finals: HashMap<String, Value> = HashMap::new();
                let t0 = Instant::now();
                while t0.elapsed() < Duration::from_secs(35 * 60) && !ids.iter().all(|i| finals.contains_key(i)) {
                    let Ok(ev) = events.receiver().recv_timeout(Duration::from_secs(1)) else { continue };
                    let Some((topic, bytes)) = delivery_message(&ev.data) else { continue };
                    if topic != pin::STATUS_TOPIC {
                        continue;
                    }
                    let Ok(msg) = serde_json::from_slice::<Value>(&bytes) else { continue };
                    let Some(id) = msg["id"].as_str() else { continue };
                    if !ids.iter().any(|i| i == id) || finals.contains_key(id) || !pin::status_from_hub(&msg) {
                        continue;
                    }
                    match msg["state"].as_str().unwrap_or("") {
                        "kept" | "refused" | "failed" => {
                            finals.insert(id.to_string(), msg);
                        }
                        "queued" => me.set_progress(job, "Queued at the public cache…".into()),
                        _ => {}
                    }
                }
                if !ids.iter().all(|i| finals.contains_key(i)) {
                    return Err("the public cache did not answer within 35 minutes".into());
                }
                let all: Vec<&Value> = ids.iter().filter_map(|i| finals.get(i)).collect();

                let first = |st: &str| all.iter().find(|m| m["state"] == st).map(|m| m["why"].as_str().unwrap_or("").to_string());
                let mut kept: Vec<Value> = vec![];
                for m in &all {
                    kept.extend(m["kept"].as_array().cloned().unwrap_or_default());
                }
                let until = all.iter().filter_map(|m| m["until"].as_u64()).min();
                let (state, why) = if let Some(w) = first("refused") {
                    ("refused", w)
                } else if let Some(w) = first("failed") {
                    ("failed", w)
                } else {
                    // kept, perhaps not all of it: the hub says why in the same status
                    let mut whys: Vec<String> = all.iter().filter_map(|m| m["why"].as_str()).filter(|w| !w.is_empty()).map(str::to_string).collect();
                    whys.dedup();
                    ("kept", whys.join("; "))
                };
                Ok(json!({ "state": state, "why": why, "kept": kept, "until": until, "requests": ids.len(), "key": pin::public_hex(&key), "name": name }))
            },
            move |s, v| {
                let pinned = json!({ "state": v["state"], "why": v["why"], "until": v["until"], "at": now_ms(), "link": link2 });
                if let Some(r) = s.recent.iter_mut().find(|r| r["url"].as_str() == Some(&link)) {
                    r["onHub"] = pinned.clone();
                }
                s.save();
                let mut d = d.clone();
                d["pinned"] = pinned;
                write_private(&path, &d.to_string());
            },
        )
    }

    fn fvdoc_identity(&self) -> String {
        match self.fvdoc_me() {
            Ok((k, name)) => json!({ "ok": true, "key": hex::encode(k.verifying_key().to_bytes()), "name": name }).to_string(),
            Err(e) => err(e),
        }
    }

    fn fvdoc_open(&self, link: String) -> String {
        let link = match review::Link::parse(&link) {
            Ok(l) => l,
            Err(e) => return err(e),
        };
        let me = match self.fvdoc_me() {
            Ok((k, _)) => hex::encode(k.verifying_key().to_bytes()),
            Err(e) => return err(e),
        };
        self.run_job(
            move |_me, _job| {
                let store = review::store_for(&link.location)?;
                let (items, bad) = review::read_items(store.as_ref(), &link.key)?;
                let mut st = review::fold(&items)?;
                let role = st["participants"].as_array().and_then(|ps| ps.iter().find(|p| p["key"] == me.as_str())).and_then(|p| p["role"].as_str())
                    .unwrap_or("reviewer").to_string();
                st["me"] = json!({ "key": me, "role": role });
                st["unreadable"] = json!(bad);
                Ok(st)
            },
            |_, _| {},
        )
    }

    fn fvdoc_post(&self, link: String, item_json: String) -> String {
        let link = match review::Link::parse(&link) {
            Ok(l) => l,
            Err(e) => return err(e),
        };
        let item: Value = match serde_json::from_str(&item_json) {
            Ok(v @ Value::Object(_)) => v,
            _ => return err("the item must be a JSON object"),
        };
        if !["comment", "suggest", "reply", "decide", "rev", "config"].contains(&item["type"].as_str().unwrap_or("")) {
            return err("not an item Fileverse writes");
        }
        let (key, name) = match self.fvdoc_me() {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        self.run_job(
            move |_me, _job| {
                let store = review::store_for(&link.location)?;
                let (items, _) = review::read_items(store.as_ref(), &link.key)?;
                let mut item = item;
                // a revision names the newest one as its parent, and carries its content hash
                if item["type"] == "rev" {
                    let st = review::fold(&items)?;
                    item = review::rev_item(st["head"]["id"].as_str(), item["markdown"].as_str().unwrap_or(""), item["message"].as_str().unwrap_or(""));
                }
                let w = review::Writer { key: &key, name: &name, kind: "person" };
                let id = review::post(store.as_ref(), &link.key, &w, &items, item, now_ms())?;
                let (items2, _) = review::read_items(store.as_ref(), &link.key)?;
                let counted = !review::fold(&items2)?["ignored"].as_array().is_some_and(|ig| ig.iter().any(|i| i["id"] == id.as_str()));
                Ok(json!({ "id": id, "counted": counted }))
            },
            |_, _| {},
        )
    }

    fn fvdoc_apply(&self, link: String, ids_json: String, message: String) -> String {
        let link = match review::Link::parse(&link) {
            Ok(l) => l,
            Err(e) => return err(e),
        };
        let ids: Vec<String> = match serde_json::from_str(&ids_json) {
            Ok(v) => v,
            Err(_) => return err("ids must be a JSON array of strings"),
        };
        let (key, name) = match self.fvdoc_me() {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        self.run_job(
            move |_me, _job| {
                let store = review::store_for(&link.location)?;
                let (items, _) = review::read_items(store.as_ref(), &link.key)?;
                let st = review::fold(&items)?;
                let (md, applied) = review::apply_suggestions(&st, &ids)?;
                let w = review::Writer { key: &key, name: &name, kind: "person" };
                let msg = if message.trim().is_empty() { format!("applied {} suggestion(s)", applied.len()) } else { message };
                let rev = review::post(store.as_ref(), &link.key, &w, &items, review::rev_item(st["head"]["id"].as_str(), &md, &msg), now_ms())?;
                let (items2, _) = review::read_items(store.as_ref(), &link.key)?;
                for (id, already) in &applied {
                    if !already {
                        review::post(store.as_ref(), &link.key, &w, &items2, json!({ "type": "decide", "to": id, "verdict": "accepted", "reason": "applied", "revision": rev }), now_ms())?;
                    }
                }
                let (items3, _) = review::read_items(store.as_ref(), &link.key)?;
                let counted = !review::fold(&items3)?["ignored"].as_array().is_some_and(|ig| ig.iter().any(|i| i["id"] == rev.as_str()));
                Ok(json!({ "rev": rev, "counted": counted }))
            },
            |_, _| {},
        )
    }

    fn fvdoc_revision(&self, link: String, rev_id: String) -> String {
        let link = match review::Link::parse(&link) {
            Ok(l) => l,
            Err(e) => return err(e),
        };
        self.run_job(
            move |_me, _job| {
                let store = review::store_for(&link.location)?;
                let (items, _) = review::read_items(store.as_ref(), &link.key)?;
                let md = review::revision_markdown(&items, &rev_id).ok_or("no such revision")?;
                let head = review::fold(&items)?["markdown"].as_str().unwrap_or("").to_string();
                Ok(json!({ "markdown": md, "diff": review::line_diff(&md, &head) }))
            },
            |_, _| {},
        )
    }

    fn fvdoc_new(&self, location: String, title: String, markdown: String, roles_json: String, author_may_decide: bool) -> String {
        let roles: serde_json::Map<String, Value> = if roles_json.trim().is_empty() { serde_json::Map::new() } else {
            match serde_json::from_str(&roles_json) {
                Ok(Value::Object(m)) => m,
                _ => return err("roles must be a JSON object {key: role}"),
            }
        };
        let (key, name) = match self.fvdoc_me() {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        let location = if location.trim().is_empty() { format!("mesh:projects/fvdoc-{}", hex::encode(rand::random::<[u8; 6]>())) } else { location.trim().to_string() };
        self.run_job(
            move |_me, _job| {
                let link = review::Link { location, key: rand::random() };
                let store = review::store_for(&link.location)?;
                if !store.list()?.is_empty() {
                    return Err(format!("{} already holds files", link.location));
                }
                let doc = review::sign_item(&key, json!({ "type": "doc", "title": title, "ownerName": name, "ownerKind": "person",
                    "roles": roles, "settings": { "authorMayDecide": author_may_decide } }), now_ms());
                review::write_item(store.as_ref(), &link.key, &doc)?;
                if !markdown.trim().is_empty() {
                    let w = review::Writer { key: &key, name: &name, kind: "person" };
                    review::post(store.as_ref(), &link.key, &w, &[], review::rev_item(None, &markdown, "first revision"), now_ms())?;
                }
                Ok(json!({ "link": link.to_string_full() }))
            },
            |_, _| {},
        )
    }

    fn rich_md(&self, draft_id: String, html: String) -> String {
        let saved = self.load_draft(&draft_id).ok().and_then(|(_, d)| d["markdown"].as_str().map(str::to_string)).unwrap_or_default();
        let refs = self.draft_images(&draft_id, &saved);
        let md = rich::with_images(self.image_bridge(&draft_id, refs, None), || rich::to_md(&html));
        let md = rich::restore_code_langs(&md, &saved);
        json!({ "ok": true, "markdown": md }).to_string()
    }

    fn draft_get(&self, draft_id: String) -> String {
        match self.load_draft(&draft_id) {
            Ok((_, mut d)) => {
                d.as_object_mut().unwrap().remove("secret");
                d["preview"] = preview_json(d["markdown"].as_str().unwrap_or(""));
                json!({ "ok": true, "draft": d }).to_string()
            }
            Err(e) => err(e),
        }
    }

    fn draft_delete(&self, draft_id: String) -> String {
        match self.load_draft(&draft_id) {
            Ok((p, _)) => {
                let _ = std::fs::remove_file(p);
                if let Ok(c) = self.chat_path(&draft_id) {
                    let _ = std::fs::remove_file(c);
                }
                json!({ "ok": true }).to_string()
            }
            Err(e) => err(e),
        }
    }

    fn chat_load(&self, draft_id: String) -> String {
        let p = match self.chat_path(&draft_id) {
            Ok(p) => p,
            Err(e) => return err(e),
        };
        let chat: Value = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        json!({ "ok": true, "chat": chat }).to_string()
    }

    fn chat_save(&self, draft_id: String, chat_json: String) -> String {
        let p = match self.chat_path(&draft_id) {
            Ok(p) => p,
            Err(e) => return err(e),
        };
        if chat_json.len() > 4 * 1024 * 1024 {
            return err("the chat is too long to keep (over 4 MB)");
        }
        let v: Value = match serde_json::from_str(&chat_json) {
            Ok(v) => v,
            Err(e) => return err(format!("not JSON: {e}")),
        };
        if v.is_null() {
            let _ = std::fs::remove_file(&p);
            return json!({ "ok": true }).to_string();
        }
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        // a temporary file of its own: two saves can run at once (the view saves when it
        // sends and again when the answer comes)
        static SAVES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = SAVES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = p.with_extension(format!("json.{}.{n}.tmp", std::process::id()));
        match std::fs::write(&tmp, v.to_string()).and_then(|_| std::fs::rename(&tmp, &p)) {
            Ok(()) => json!({ "ok": true }).to_string(),
            Err(e) => err(format!("could not keep the chat: {e}")),
        }
    }

    fn publish(&self, draft_id: String) -> String {
        let (path, d) = match self.load_draft(&draft_id) {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        let secret: [u8; 32] = match b64::decode(d["secret"].as_str().unwrap_or("")).ok().and_then(|v| v.try_into().ok()) {
            Some(s) => s,
            None => return err("this draft has no link secret"),
        };
        // the draft's own pictures are encrypted and published with it
        let (markdown, image_blocks) = match publish::upload_local_images(d["markdown"].as_str().unwrap_or(""), |l| self.read_local_image(l)) {
            Ok(x) => x,
            Err(e) => return err(e),
        };
        let mut built = match publish::build(&draft_id, d["title"].as_str().unwrap_or(""), &markdown, &secret, now_ms()) {
            Ok(b) => b,
            Err(e) => return err(e),
        };
        built.blocks.extend(image_blocks);
        self.run_job(
            move |me, _job| {
                let (node, _use) = me.need_node(Duration::from_secs(2));
                let gw = me.gateways(node.as_ref());
                for (cid, bytes) in &built.blocks {
                    gw.cache_block(&Cid::parse(cid)?, bytes);
                }
                let mut notes = vec![];
                // Logos Storage first: the files, then a manifest that says where they are
                // in Storage, itself copied there; the link carries its Storage CID (`ls`), so
                // a reader anywhere can fetch the document from Storage, not only this device.
                let (known, tmp) = {
                    let s = me.state.lock().unwrap();
                    (s.storage.clone(), s.path("tmp").unwrap_or_else(std::env::temp_dir))
                };
                let files: Vec<String> = built.blocks.iter().map(|(c, _)| c.clone()).filter(|c| *c != built.manifest).collect();
                let mut stored: StorageMap = StorageMap::new();
                let (mut manifest, mut link) = (built.manifest.clone(), built.link.clone());
                let mut storage_err: Option<String> = None;
                match copy_blocks_to_storage(&gw, &files, &known, &tmp) {
                    Ok(added) => {
                        stored.extend(added);
                        let all = files.iter().map(|f| stored.get(f).or(known.get(f)).map(|(c, n)| (f.clone(), c.clone(), *n))).collect::<Option<Vec<_>>>();
                        match all {
                            Some(list) => {
                                let (m_cid, m_bytes) = publish::with_storage(&built.manifest_json, &list)?;
                                gw.cache_block(&Cid::parse(&m_cid)?, &m_bytes);
                                match copy_blocks_to_storage(&gw, &[m_cid.clone()], &known, &tmp) {
                                    Ok(m_added) => {
                                        let ls = m_added.get(&m_cid).map(|(c, _)| c.clone());
                                        stored.extend(m_added);
                                        link = publish::link_for(&m_cid, ls.as_deref(), &built.secret);
                                        manifest = m_cid;
                                    }
                                    Err(e) => storage_err = Some(e),
                                }
                            }
                            None => storage_err = Some("not every file reached Logos Storage".into()),
                        }
                    }
                    Err(e) => storage_err = Some(e),
                }
                if let Some(e) = &storage_err {
                    notes.push(format!("Logos Storage: {e}"));
                }
                let mut names: Vec<String> = vec![manifest.clone()];
                names.extend(files.iter().cloned());
                let mut out = json!({ "ok": true, "link": link, "manifest": manifest, "blocks": names });
                match &node {
                    Some(n) => match Node::new(&n.api, Duration::from_secs(60)).keep(&gw, &names, &names) {
                        Ok(_) => {
                            out["ipfs"] = json!(n.source);
                            out["peerId"] = json!(n.peer_id);
                        }
                        Err(e) => notes.push(format!("IPFS: {e}")),
                    },
                    None => notes.push("IPFS: no node available, so only this device and Logos Storage hold it".into()),
                }
                if !stored.is_empty() {
                    let map: HashMap<&String, Value> = stored.iter().map(|(k, (c, n))| (k, json!([c, n]))).collect();
                    out["storage"] = json!(map);
                }
                if out.get("ipfs").is_none() && out.get("storage").is_none() {
                    return Err(format!("published nowhere: {}", notes.join("; ")));
                }
                out["notes"] = json!(notes);
                Ok(out)
            },
            move |s, v| {
                let link = v["link"].as_str().unwrap_or("").to_string();
                let link2 = link.clone();
                if let Some(m) = v["storage"].as_object() {
                    for (k, e) in m {
                        if let (Some(c), Some(n)) = (e[0].as_str(), e[1].as_u64()) {
                            s.storage.insert(k.clone(), (c.to_string(), n));
                        }
                    }
                }
                let blocks = v["blocks"].clone();
                let entry = json!({
                    "url": link2, "layout": "logos", "title": d["title"], "kind": "ddoc", "openedAt": now_ms(),
                    // your own draft: opening it again should edit it, not copy it
                    "draftId": d["id"],
                    "roots": blocks, "blocks": blocks,
                    "kept": if v.get("ipfs").is_some() { blocks.clone() } else { Value::Null },
                    "keptOn": v["peerId"].clone(),
                    "inStorage": if v.get("storage").is_some() { blocks.clone() } else { Value::Null },
                });
                s.recent.retain(|r| r["url"] != entry["url"]);
                s.recent.insert(0, entry);
                s.recent.truncate(MAX_RECENT);
                s.save();
                let mut d = d.clone();
                d["published"] = json!({ "link": link, "manifest": v["manifest"], "at": now_ms() });
                // every link this draft was ever published under (each publish makes a new one)
                let mut links: Vec<Value> = d["links"].as_array().cloned().unwrap_or_default();
                if !links.contains(&json!(link)) {
                    links.push(json!(link));
                }
                d["links"] = Value::Array(links);
                write_private(&path, &d.to_string());
            },
        )
    }
}

/// Where decrypted images go so the sandboxed view may load them: `imgcache` inside the
/// view's own install directory. Refuses any directory that is not a Basecamp
/// `plugins/fileverse_ui` directory, so the call cannot be used to write elsewhere.
fn image_cache_dir(view_dir: &str) -> Result<PathBuf, String> {
    let raw = view_dir.trim().trim_start_matches("file://");
    let dir = std::fs::canonicalize(raw).map_err(|_| "the view directory does not exist".to_string())?;
    let ok = dir.file_name().map(|n| n == "fileverse_ui").unwrap_or(false)
        && dir.parent().and_then(|p| p.file_name()).map(|n| n == "plugins").unwrap_or(false);
    if !ok {
        return Err("images can only be cached in the Fileverse view's own directory".into());
    }
    let cache = dir.join("imgcache");
    std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    IMAGE_CACHES.lock().unwrap().insert(cache.clone());
    Ok(cache)
}

static IMAGE_CACHES: std::sync::Mutex<std::collections::BTreeSet<PathBuf>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

/// `<draft id>/<file>` -> `<draft id>/img/<file>`, refusing anything that could leave
/// the drafts folder.
fn local_image_path(local: &str) -> Option<PathBuf> {
    let (id, file) = local.split_once('/')?;
    let ok = !id.is_empty()
        && id.chars().all(|c| c.is_ascii_alphanumeric())
        && !file.is_empty()
        && !file.starts_with('.')
        && file.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_');
    ok.then(|| PathBuf::from(id).join("img").join(file))
}

fn ext_of(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        _ => "png",
    }
}

/// The file an image has in the view's cache. Not named by CID: the name says nothing
/// about which image it is.
fn image_cache_name(r: &doc::ImageRef) -> String {
    let id = if r.local.is_empty() { format!("{}:{}", r.cid, r.key) } else { format!("local:{}", r.local) };
    format!("{}.{}", hex::encode(&Sha256::digest(id.as_bytes())[..12]), ext_of(&r.mime))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Decrypted images are plaintext on disk: keep them only briefly.
fn prune_image_cache(dir: &std::path::Path, older_than: Duration) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|a| a >= older_than).unwrap_or(true);
            if old {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

#[no_mangle]
pub extern "Rust" fn logos_module_install() {
    install::<FileverseCoreModuleImpl>();
}


#[cfg(test)]
mod download_tests {
    use super::*;

    #[test]
    fn a_title_becomes_a_safe_file_name() {
        assert_eq!(safe_file_name("Feedback: Chat / Basecamp"), "Feedback Chat Basecamp");
        assert_eq!(safe_file_name("../../etc/passwd"), "etc passwd");
        assert_eq!(safe_file_name(" ... "), "Untitled");
        assert_eq!(safe_file_name("Notes on v0.3.3"), "Notes on v0.3.3");
    }

    #[test]
    fn a_second_download_does_not_overwrite_the_first() {
        let dir = std::env::temp_dir().join(format!("fv-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.md"), "x").unwrap();
        assert_eq!(free_path(&dir, "b", "md"), dir.join("b.md"));
        assert_eq!(free_path(&dir, "a", "md"), dir.join("a (2).md"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_xdg_download_dir_is_honoured() {
        let home = std::path::Path::new("/home/u");
        assert_eq!(xdg_download_dir("XDG_DOWNLOAD_DIR=\"$HOME/Stažené\"\n", home), Some(home.join("Stažené")));
        assert_eq!(xdg_download_dir("XDG_DOWNLOAD_DIR=\"$HOME/\"\n", home), None);
    }
}
