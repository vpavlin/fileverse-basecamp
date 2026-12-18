//! Frame sync glue (docs/FRAMES.md): chat-bound documents whose edits travel as
//! ContentFrames in the chat group (chat_module_persist's `send_frame` / `frame_received`).
//! The engine is `crate::frames`; this is the registry, the worker thread (listen, batch,
//! answer catch-up requests) and Logos Storage snapshots.
//!
//! The view keeps talking to these documents as if they were Reflection notes:
//! `reflection_call` answers `state` / `set_text` / `set_cursor` for them from here, in
//! reflection_core's shapes, so the editor needs no second code path.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rand::Rng;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{chat_result, now_ms, storage_event, unwrap_result, write_private, STORAGE_CALL, STORAGE_WAIT};
use crate::frames::{self, FrameDoc};
use crate::b64;

/// The chat module that carries frames.
pub const FRAME_MODULE: &str = "chat_module_persist";
/// At most one EDITS frame per document this often while typing: every frame is one RLN
/// message from the node's shared budget.
const SEND_EVERY: Duration = Duration::from_secs(3);
/// Then a SNAPSHOT to Logos Storage after the first edits and every this many frames.
const SNAPSHOT_EVERY: u32 = 100;
const REQUEST_EVERY: Duration = Duration::from_secs(30);
/// A member counts as here for this long after any frame from them (frames can arrive minutes
/// late and in bursts)...
const ONLINE_FOR_MS: u64 = 10 * 60 * 1000;
/// ...and a document open in the editor says so this often: a catch-up request, which also
/// fetches anything missed (deletions included, through the answer). One RLN message.
const BEACON_EVERY: Duration = Duration::from_secs(4 * 60);

struct FDoc {
    doc: FrameDoc,
    convo: String,
    module: String,
    name: String,
    version: u64,
    texts: VecDeque<(u64, String)>,
    pending: Vec<Vec<u8>>,
    last_sent: Option<Instant>,
    frames_sent: u32,
    /// someone asked for a catch-up we can give: (when to answer, their state vector)
    answer: Option<(Instant, Vec<u8>)>,
    /// we should ask for a catch-up (on join, reopen, or seeing we are behind)
    want_request: bool,
    requested_at: Option<Instant>,
    /// sender address -> last frame from them (ms)
    seen: HashMap<String, u64>,
    snapshot_busy: bool,
    /// requests re-sent while the document is still empty (a lost answer is not stored)
    empty_retries: u8,
    /// joined (not created) here: an empty document means the catch-up hasn't arrived
    joining: bool,
    /// the view last polled this document (it polls about every 300 ms while it's open)
    viewed: Option<Instant>,
}

impl FDoc {
    fn new(doc: FrameDoc, convo: &str, module: &str, name: &str) -> Self {
        let text = doc.text();
        FDoc {
            doc, convo: convo.into(), module: module.into(), name: name.into(), version: 1,
            texts: VecDeque::from([(1, text)]), pending: vec![], last_sent: None, frames_sent: 0,
            answer: None, want_request: false, requested_at: None, seen: HashMap::new(), snapshot_busy: false, empty_retries: 0, joining: false, viewed: None,
        }
    }

    fn bump(&mut self) {
        self.version += 1;
        self.texts.push_back((self.version, self.doc.text()));
        while self.texts.len() > 64 {
            self.texts.pop_front();
        }
    }

    fn text_at(&self, version: &str) -> Option<String> {
        let v: u64 = version.parse().ok()?;
        self.texts.iter().find(|(k, _)| *k == v).map(|(_, t)| t.clone())
    }
}

#[derive(Default)]
struct Frames {
    dir: Option<PathBuf>,
    docs: HashMap<String, FDoc>,
    me: String,
    listening: bool,
    worker: bool,
    /// subscribe now (a document is waiting to send its first request)
    hurry: bool,
    last_error: String,
}

static FRAMES: Mutex<Option<Frames>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Frames) -> R) -> R {
    let mut g = FRAMES.lock().unwrap();
    f(g.get_or_insert_with(Frames::default))
}

fn save(f: &Frames, id: &str) {
    let (Some(dir), Some(d)) = (&f.dir, f.docs.get(id)) else { return };
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(dir.join(format!("{id}.bin")), d.doc.state());
    write_private(&dir.join(format!("{id}.json")), &json!({ "convo": d.convo, "module": d.module, "name": d.name }).to_string());
}

/// Point the registry at `<module data>/frames` and load the documents kept there; start the
/// worker when there are any. Cheap after the first call.
pub fn init(dir: Option<PathBuf>) {
    let start = with(|f| {
        if f.dir.is_none() {
            if let Some(dir) = dir {
                if let Ok(it) = std::fs::read_dir(&dir) {
                    for e in it.filter_map(|e| e.ok()) {
                        let p = e.path();
                        let Some(id) = p.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
                        if p.extension().and_then(|x| x.to_str()) != Some("json") || !frames::is_id(&id) {
                            continue;
                        }
                        let Ok(meta) = std::fs::read(&p).map_err(|_| ()).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|_| ())) else { continue };
                        let doc = std::fs::read(dir.join(format!("{id}.bin"))).ok().and_then(|b| FrameDoc::load(&b).ok()).unwrap_or_default();
                        let mut d = FDoc::new(doc, meta["convo"].as_str().unwrap_or(""), meta["module"].as_str().unwrap_or(FRAME_MODULE), meta["name"].as_str().unwrap_or(""));
                        d.want_request = true;   // catch up on what we missed while away
                        f.docs.insert(id, d);
                    }
                }
                f.dir = Some(dir);
            }
        }
        !f.docs.is_empty() && !f.worker
    });
    if start {
        start_worker();
    }
}

pub fn is_frame_doc(id: &str) -> bool {
    with(|f| f.docs.contains_key(id))
}

/// Register a document and ask the group for its state (on a new document nobody answers).
/// The request is also the probe: an Err means this chat module can't carry frames.
pub fn register(id: &str, convo: &str, module: &str, name: &str, joining: bool) -> Result<(), String> {
    let known = with(|f| f.docs.contains_key(id));
    if !known {
        with(|f| {
            f.docs.insert(id.to_string(), FDoc::new(FrameDoc::new(), convo, module, name));
        });
    }
    // listen before asking: an answer can come within half a second, and frames are not
    // stored, so one that arrives before the subscription is lost
    let start = with(|f| { f.hurry = true; !f.worker });
    if start {
        start_worker();
    }
    let t0 = Instant::now();
    while !with(|f| f.listening) && t0.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let listening = with(|f| f.listening);
    let sv = with(|f| f.docs[id].doc.state_vector());
    if let Err(e) = send_frame(module, convo, frames::TAG_REQUEST, &frames::request(id, &sv)) {
        if !known {
            with(|f| f.docs.remove(id));
        }
        return Err(e);
    }
    with(|f| {
        if let Some(d) = f.docs.get_mut(id) {
            d.convo = convo.into();
            d.module = module.into();
            d.requested_at = Some(Instant::now());
            // sent before we could hear the answer: ask again once listening
            d.want_request = !listening;
            d.joining = joining;
        }
        save(f, id);
    });
    eprintln!("fileverse frames: doc {id} on {module}:{convo}");
    Ok(())
}

/// reflection_core's `state(doc)` for a frame document.
pub fn state(id: &str) -> Value {
    with(|f| {
        let me = f.me.clone();
        let listening = f.listening;
        let last_error = f.last_error.clone();
        let Some(d) = f.docs.get_mut(id) else { return json!({ "ok": false, "error": "no such document" }) };
        if d.viewed.map_or(true, |t| t.elapsed() > Duration::from_secs(30)) {
            d.want_request = true;   // just opened: say so, and catch up
        }
        d.viewed = Some(Instant::now());
        let now = now_ms();
        let online: Vec<&String> = d.seen.iter().filter(|(_, t)| now.saturating_sub(**t) < ONLINE_FOR_MS).map(|(a, _)| a).collect();
        let n = online.len();
        json!({
            "ok": true, "me": me, "engine": "frames", "networks": "logos",
            "transport": { "connected": listening, "status": if listening { "listening in the chat group" } else { "not listening yet" } },
            "networkStatus": { "logos": { "used": true, "connected": listening, "peers": n,
                "status": if listening { "chat group".to_string() } else if last_error.is_empty() { "starting".to_string() } else { last_error } } },
            "current": { "id": id, "name": d.name, "text": d.doc.text(), "version": d.version, "editVersion": d.version,
                         "online": online, "cursors": [], "engine": "frames", "convo": d.convo },
        })
    })
}

/// reflection_core's `set_text(doc, base_version, text)` for a frame document.
pub fn set_text(id: &str, base_version: &str, text: &str) -> Value {
    let r = with(|f| {
        let Some(d) = f.docs.get_mut(id) else { return Err("no such document".to_string()) };
        let base = d.text_at(base_version).unwrap_or_else(|| d.doc.text());
        let u = d.doc.set_text(&base, text);
        if !u.is_empty() {
            d.pending.push(u);
            d.bump();
        }
        Ok(!d.pending.is_empty())
    });
    match r {
        Ok(changed) => {
            if changed {
                with(|f| save(f, id));
            }
            state(id)
        }
        Err(e) => json!({ "ok": false, "error": e }),
    }
}

// ── the chat module ──────────────────────────────────────────────────────────

fn send_frame(module: &str, convo: &str, tag: i64, payload: &[u8]) -> Result<(), String> {
    let args = json!([convo, frames::DOMAIN, tag, b64::encode(payload)]);
    let r = logos_rust_sdk::LogosModuleSDK::new().plugin(module).call_json_with_timeout("send_frame", &args, Duration::from_secs(20));
    match r {
        Ok(v) => chat_result(v).map(|_| ()),
        Err(e) => Err(format!("{module}: {e:?}")),
    }
}

/// A `frame_received` event: (convo, domain, tag, payload, sender). Its data comes as the
/// arguments in order, an object, or either wrapped in an array or a JSON string.
fn frame_event(v: &Value) -> Option<(String, i64, i64, Vec<u8>, String)> {
    let int = |x: &Value| x.as_i64().or_else(|| x.as_str().and_then(|s| s.parse().ok()));
    match v {
        Value::String(s) => serde_json::from_str::<Value>(s).ok().and_then(|x| frame_event(&x)),
        Value::Object(o) => Some((
            o.get("convo_id")?.as_str()?.to_string(),
            int(o.get("domain_id")?)?,
            int(o.get("tag")?)?,
            b64::decode(o.get("payload")?.as_str()?).ok()?,
            o.get("sender").and_then(Value::as_str).unwrap_or("").to_string(),
        )),
        Value::Array(a) if a.len() == 1 => frame_event(&a[0]),
        Value::Array(a) if a.len() >= 4 => Some((
            a[0].as_str()?.to_string(),
            int(&a[1])?,
            int(&a[2])?,
            b64::decode(a[3].as_str()?).ok()?,
            a.get(5).and_then(Value::as_str).unwrap_or("").to_string(),
        )),
        _ => None,
    }
}

fn start_worker() {
    with(|f| f.worker = true);
    let _ = std::thread::Builder::new().name("fileverse-frames".into()).spawn(worker);
}

fn worker() {
    let mut proxy = logos_rust_sdk::LogosModuleSDK::new().plugin(FRAME_MODULE);
    let mut sub = None;
    // not at once: the runtime refuses calls to other modules during onContextReady
    let mut next_try = Instant::now() + Duration::from_secs(5);
    let mut next_me = Instant::now();
    loop {
        if sub.is_none() && (Instant::now() >= next_try || with(|f| f.hurry)) {
            with(|f| f.hurry = false);
            match proxy.on("frame_received") {
                Ok(s) => {
                    sub = Some(s);
                    next_me = Instant::now();
                }
                Err(e) => {
                    with(|f| f.last_error = format!("{FRAME_MODULE} is not answering ({e:?})"));
                    next_try = Instant::now() + Duration::from_secs(15);
                }
            }
        }
        // listening counts once Chat is up (it has an address): asking before that fails
        // ("conversation not found")
        if sub.is_some() && !with(|f| f.listening) && Instant::now() >= next_me {
            let me = logos_rust_sdk::LogosModuleSDK::new().plugin(FRAME_MODULE)
                .call_json_with_timeout("get_address", &json!([]), Duration::from_secs(10)).ok()
                .and_then(|v| chat_result(v).ok()).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
            if me.is_empty() {
                with(|f| f.last_error = "waiting for Logos Chat to start".into());
                next_me = Instant::now() + Duration::from_secs(3);
            } else {
                eprintln!("fileverse frames: listening on {FRAME_MODULE} as {me}");
                with(|f| { f.listening = true; f.me = me; f.last_error.clear(); });
            }
        }
        if let Some(s) = &sub {
            if let Ok(ev) = s.receiver().recv_timeout(Duration::from_millis(400)) {
                if let Some(fr) = frame_event(&ev.data) {
                    received(fr);
                } else {
                    eprintln!("fileverse frames: an event I can't read: {}", ev.data);
                }
                continue;
            }
        } else {
            std::thread::sleep(Duration::from_millis(400));
        }
        tick();
    }
}

fn received((convo, domain, tag, payload, sender): (String, i64, i64, Vec<u8>, String)) {
    if domain != frames::DOMAIN {
        return;
    }
    let doc_of = |p: &[u8]| -> Option<String> {
        match tag {
            frames::TAG_EDITS => frames::parse_edits(p).map(|x| x.0),
            frames::TAG_SNAPSHOT => frames::parse_snapshot(p).map(|s| s.doc),
            frames::TAG_REQUEST => frames::parse_request(p).map(|x| x.0),
            _ => None,
        }
    };
    let Some(id) = doc_of(&payload) else {
        eprintln!("fileverse frames: unreadable tag {tag} frame in {convo}");
        return;
    };
    let mine = with(|f| !f.me.is_empty() && f.me == sender);
    let fetch = with(|f| {
        let Some(d) = f.docs.get_mut(&id) else { return None };
        // the group is the access control: only frames from the document's own group count
        if d.convo != convo {
            return None;
        }
        if !sender.is_empty() && !mine {
            d.seen.insert(sender.clone(), now_ms());
        }
        let mut changed = false;
        let mut fetch = None;
        match tag {
            frames::TAG_EDITS => {
                let (_, flags, u) = frames::parse_edits(&payload).unwrap();
                match d.doc.apply(u) {
                    Ok(c) => changed = c,
                    Err(e) => eprintln!("fileverse frames: {id}: {e}"),
                }
                if flags & frames::FLAG_ANSWER != 0 {
                    d.answer = None;   // someone answered the request
                }
            }
            frames::TAG_SNAPSHOT => {
                d.answer = None;
                let s = frames::parse_snapshot(&payload).unwrap();
                if d.doc.behind(&s.heads) || d.doc.text().is_empty() {
                    fetch = Some(s);
                }
            }
            frames::TAG_REQUEST if !mine => {
                let (_, sv) = frames::parse_request(&payload).unwrap();
                if d.doc.ahead_of(&sv) && d.answer.is_none() {
                    let wait = Duration::from_millis(rand::thread_rng().gen_range(500..4000));
                    d.answer = Some((Instant::now() + wait, sv.clone()));
                }
                if d.doc.behind(&sv) {
                    d.want_request = true;
                }
            }
            _ => {}
        }
        if changed {
            d.bump();
        }
        if changed {
            save(f, &id);
        }
        eprintln!("fileverse frames: {id}: tag {tag} from {}{}", if sender.is_empty() { "?" } else { &sender }, if changed { " (applied)" } else { "" });
        fetch
    });
    if let Some(s) = fetch {
        let _ = std::thread::Builder::new().name("fileverse-frames-fetch".into()).spawn(move || match fetch_snapshot(&s) {
            Ok(state) => with(|f| {
                if let Some(d) = f.docs.get_mut(&s.doc) {
                    if d.doc.apply(&state).unwrap_or(false) {
                        d.bump();
                        save(f, &s.doc);
                    }
                    eprintln!("fileverse frames: {}: snapshot {} applied", s.doc, s.cid);
                }
            }),
            Err(e) => eprintln!("fileverse frames: {}: snapshot {}: {e}", s.doc, s.cid),
        });
    }
}

enum Out {
    Frame { id: String, module: String, convo: String, tag: i64, payload: Vec<u8> },
    Snapshot { id: String },
}

/// Send what is due: batched edits, answers to catch-up requests, our own requests.
fn tick() {
    let now = Instant::now();
    let outs: Vec<Out> = with(|f| {
        let mut outs = vec![];
        for (id, d) in f.docs.iter_mut() {
            if !d.pending.is_empty() && d.last_sent.map_or(true, |t| now.duration_since(t) >= SEND_EVERY) {
                let u = frames::merge(&d.pending).unwrap_or_else(|_| d.doc.state());
                d.pending.clear();
                d.last_sent = Some(now);
                d.frames_sent += 1;
                if u.len() > frames::INLINE_MAX {
                    outs.push(Out::Snapshot { id: id.clone() });
                } else if let Ok(p) = frames::edits(id, 0, &u) {
                    outs.push(Out::Frame { id: id.clone(), module: d.module.clone(), convo: d.convo.clone(), tag: frames::TAG_EDITS, payload: p });
                    if (d.frames_sent == 1 || d.frames_sent % SNAPSHOT_EVERY == 0) && !d.snapshot_busy {
                        outs.push(Out::Snapshot { id: id.clone() });
                    }
                }
            }
            if let Some((at, sv)) = d.answer.clone() {
                if now >= at {
                    d.answer = None;
                    let u = d.doc.diff_for(&sv);
                    if u.len() > frames::INLINE_MAX {
                        outs.push(Out::Snapshot { id: id.clone() });
                    } else if let Ok(p) = frames::edits(id, frames::FLAG_ANSWER, &u) {
                        outs.push(Out::Frame { id: id.clone(), module: d.module.clone(), convo: d.convo.clone(), tag: frames::TAG_EDITS, payload: p });
                    }
                }
            }
            // still empty 10 s after asking: the answer may have been lost; ask again (5 times)
            let retry_empty = d.joining && d.doc.text().is_empty() && d.empty_retries < 5
                && d.requested_at.is_some_and(|t| now.duration_since(t) >= Duration::from_secs(10));
            if retry_empty && f.listening {
                d.empty_retries += 1;
                d.want_request = true;
                d.requested_at = None;
            }
            let open = d.viewed.is_some_and(|t| now.duration_since(t) < Duration::from_secs(10));
            if open && d.requested_at.is_some_and(|t| now.duration_since(t) >= BEACON_EVERY) {
                d.want_request = true;
            }
            if d.want_request && f.listening && d.requested_at.map_or(true, |t| now.duration_since(t) >= REQUEST_EVERY) {
                d.want_request = false;
                d.requested_at = Some(now);
                outs.push(Out::Frame { id: id.clone(), module: d.module.clone(), convo: d.convo.clone(), tag: frames::TAG_REQUEST,
                                       payload: frames::request(id, &d.doc.state_vector()) });
            }
        }
        outs
    });
    for o in outs {
        match o {
            Out::Frame { id, module, convo, tag, payload } => {
                let r = send_frame(&module, &convo, tag, &payload);
                eprintln!("fileverse frames: {id}: sent tag {tag} ({} bytes): {r:?}", payload.len());
                if let Err(e) = r {
                    with(|f| f.last_error = e);
                }
            }
            Out::Snapshot { id } => {
                let go = with(|f| f.docs.get_mut(&id).map(|d| !std::mem::replace(&mut d.snapshot_busy, true)).unwrap_or(false));
                if go {
                    let _ = std::thread::Builder::new().name("fileverse-frames-snap".into()).spawn(move || {
                        let r = send_snapshot(&id);
                        eprintln!("fileverse frames: {id}: snapshot: {r:?}");
                        with(|f| if let Some(d) = f.docs.get_mut(&id) { d.snapshot_busy = false });
                    });
                }
            }
        }
    }
}

// ── Logos Storage snapshots ──────────────────────────────────────────────────

fn tmp_dir() -> PathBuf {
    with(|f| f.dir.clone()).map(|d| d.join("tmp")).unwrap_or_else(std::env::temp_dir)
}

/// Seal the document's state with a fresh key, upload it to Logos Storage, send SNAPSHOT.
fn send_snapshot(id: &str) -> Result<String, String> {
    let (state, sv, module, convo) = with(|f| f.docs.get(id).map(|d| (d.doc.state(), d.doc.state_vector(), d.module.clone(), d.convo.clone()))).ok_or("no such document")?;
    // no Logos Storage running here: skip (an upload would fail with "Invalid arguments")
    let st = super::storage_module::StorageModuleClient::new();
    if unwrap_result(st.peer_id_with_timeout(Duration::from_secs(5)), "Logos Storage").is_err() {
        return Err("skipped: Logos Storage is not running on this Basecamp".into());
    }
    let (sealed, key) = frames::seal(&state);
    let tmp = tmp_dir();
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let path = tmp.join(format!("{id}-{}.fvsnap", now_ms()));
    std::fs::write(&path, &sealed).map_err(|e| e.to_string())?;
    let cid = upload(&path);
    let _ = std::fs::remove_file(&path);
    let cid = cid?;
    send_frame(&module, &convo, frames::TAG_SNAPSHOT, &frames::snapshot(id, &cid, &key, &sv, &sealed))?;
    Ok(cid)
}

fn upload(path: &std::path::Path) -> Result<String, String> {
    let client = super::storage_module::StorageModuleClient::new();
    let mut proxy = logos_rust_sdk::LogosModuleSDK::new().plugin("storage_module");
    let events = proxy.on("storageUploadDone").map_err(|e| format!("Logos Storage: {e:?}"))?;
    let session = unwrap_result(client.upload_url_with_timeout(&path.to_string_lossy(), 65536, true, STORAGE_CALL), "Logos Storage upload")?;
    let session = session.as_str().unwrap_or("").to_string();
    let t0 = Instant::now();
    while t0.elapsed() < STORAGE_WAIT {
        let Ok(ev) = events.receiver().recv_timeout(Duration::from_millis(500)) else { continue };
        let Some(e) = storage_event(&ev.data) else { continue };
        if e["sessionId"].as_str().unwrap_or("") != session {
            continue;
        }
        return match (e["success"].as_bool(), e["cid"].as_str()) {
            (Some(true), Some(cid)) if !cid.is_empty() => Ok(cid.to_string()),
            _ => Err(format!("Logos Storage upload: {}", e["error"].as_str().unwrap_or("failed"))),
        };
    }
    Err("Logos Storage upload did not finish".into())
}

fn fetch_snapshot(s: &frames::Snapshot) -> Result<Vec<u8>, String> {
    let tmp = tmp_dir();
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let path = tmp.join(format!("dl-{}-{}.fvsnap", s.doc, now_ms()));
    let client = super::storage_module::StorageModuleClient::new();
    let mut started = Err(String::new());
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_secs(3));
        }
        started = unwrap_result(client.download_to_url_with_timeout(&s.cid, &path.to_string_lossy(), false, 65536, false, true, STORAGE_CALL), "download");
        if !matches!(&started, Err(e) if e.contains("Failed to start")) {
            break;
        }
    }
    started?;
    let t0 = Instant::now();
    while t0.elapsed() < STORAGE_WAIT {
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if len > 0 && (s.size == 0 || len == s.size) {
            let b = std::fs::read(&path).map_err(|e| e.to_string())?;
            if !s.sha256.is_empty() && hex::encode(Sha256::digest(&b)) != s.sha256 {
                if s.size == 0 {
                    std::thread::sleep(Duration::from_millis(300));
                    continue;
                }
                let _ = std::fs::remove_file(&path);
                return Err("the snapshot's checksum does not match".into());
            }
            let _ = std::fs::remove_file(&path);
            return frames::open(&b, &s.key);
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    let _ = std::fs::remove_file(&path);
    Err(format!("the download did not finish in {} s", STORAGE_WAIT.as_secs()))
}
