//! fvdoc v1 (docs/FVDOC.md, ADR 0004): a document written and reviewed by agents and people.
//!
//! A document is a folder of never-changing files. Each file is one signed item, encrypted
//! with the document key; its name is the hash of its bytes. Items: the document itself
//! (`doc`, written once by the owner), `config` (owner), `join`, `rev` (a Markdown revision),
//! `comment`, `suggest`, `reply`, `decide`. [`fold`] turns the folder into the current state.
//! Plain Rust: the stores are a trait, so the same code serves a local folder, the mesh file
//! server and later Logos Storage.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use crate::b64;
use crate::pin::canonical;

const AAD: &[u8] = b"fvdoc/v1";
const SIG_TAG: &[u8] = b"fvdoc/v1/item\n";
/// The mesh file server (stage 1).
pub const MESH_BASE: &str = "http://files.pi5.office.mesh";

// ── keys and links ──

/// A document's address and key: `fvdoc:<location>#key=<base64url>`, location `mesh:<area>/<folder>`,
/// `dir:<path>` or an http(s) URL of the folder.
#[derive(Clone, Debug)]
pub struct Link {
    pub location: String,
    pub key: [u8; 32],
}

impl Link {
    pub fn parse(s: &str) -> Result<Link, String> {
        let s = s.trim();
        let rest = s.strip_prefix("fvdoc:").ok_or("an fvdoc link starts with fvdoc:")?;
        let (loc, frag) = rest.split_once("#key=").ok_or("the link has no #key=")?;
        let key: [u8; 32] = b64::decode(frag)?.try_into().map_err(|_| "the key must be 32 bytes".to_string())?;
        if loc.is_empty() {
            return Err("the link names no location".into());
        }
        Ok(Link { location: loc.to_string(), key })
    }
    pub fn to_string_full(&self) -> String {
        format!("fvdoc:{}#key={}", self.location, b64::encode_url(&self.key))
    }
}

/// Encrypt one item for the folder: `nonce(12) ‖ AES-256-GCM(key, item JSON, aad "fvdoc/v1")`.
pub fn seal(key: &[u8; 32], plaintext: &[u8]) -> Vec<u8> {
    let nonce: [u8; 12] = rand::random();
    let c = Aes256Gcm::new_from_slice(key).expect("32-byte key");
    let mut out = nonce.to_vec();
    out.extend(c.encrypt(Nonce::from_slice(&nonce), Payload { msg: plaintext, aad: AAD }).expect("encrypt"));
    out
}

pub fn open(key: &[u8; 32], bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() < 12 + 16 {
        return Err("too short".into());
    }
    let c = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
    c.decrypt(Nonce::from_slice(&bytes[..12]), Payload { msg: &bytes[12..], aad: AAD })
        .map_err(|_| "does not open with this document's key".to_string())
}

/// A file's name in the folder: the hash of its (encrypted) bytes.
pub fn file_name(sealed: &[u8]) -> String {
    format!("{}.fv", &hex::encode(Sha256::digest(sealed))[..40])
}

// ── items ──

fn signing_bytes(item: &Value) -> Vec<u8> {
    let mut m = item.clone();
    if let Some(o) = m.as_object_mut() {
        o.remove("sig");
        o.remove("id");
    }
    let mut out = SIG_TAG.to_vec();
    out.extend_from_slice(canonical(&m).as_bytes());
    out
}

/// Fill in `v`, `author`, `at`, then `sig` and `id` (the first 32 hex digits of the signed
/// bytes' hash, so other items can point at it).
pub fn sign_item(key: &SigningKey, mut item: Value, at: u64) -> Value {
    item["v"] = json!(1);
    item["author"] = json!(hex::encode(key.verifying_key().to_bytes()));
    item["at"] = json!(at);
    let bytes = signing_bytes(&item);
    item["sig"] = json!(hex::encode(key.sign(&bytes).to_bytes()));
    item["id"] = json!(hex::encode(Sha256::digest(&bytes))[..32].to_string());
    item
}

/// The item's signature holds under its `author`, and its `id` is its own.
pub fn verify_item(item: &Value) -> bool {
    let (Some(a), Some(s), Some(id)) = (item["author"].as_str(), item["sig"].as_str(), item["id"].as_str()) else { return false };
    let Ok(a): Result<[u8; 32], _> = hex::decode(a).unwrap_or_default().try_into() else { return false };
    let Ok(s): Result<[u8; 64], _> = hex::decode(s).unwrap_or_default().try_into() else { return false };
    let Ok(vk) = VerifyingKey::from_bytes(&a) else { return false };
    let bytes = signing_bytes(item);
    vk.verify(&bytes, &Signature::from_bytes(&s)).is_ok() && hex::encode(Sha256::digest(&bytes))[..32] == *id
}

// ── stores ──

pub trait Store {
    fn list(&self) -> Result<Vec<String>, String>;
    fn get(&self, name: &str) -> Result<Vec<u8>, String>;
    fn put(&self, name: &str, bytes: &[u8]) -> Result<(), String>;
}

pub struct DirStore(pub PathBuf);

impl Store for DirStore {
    fn list(&self) -> Result<Vec<String>, String> {
        let rd = match std::fs::read_dir(&self.0) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e.to_string()),
        };
        Ok(rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".fv")).collect())
    }
    fn get(&self, name: &str) -> Result<Vec<u8>, String> {
        std::fs::read(self.0.join(name)).map_err(|e| e.to_string())
    }
    fn put(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        std::fs::create_dir_all(&self.0).map_err(|e| e.to_string())?;
        let tmp = self.0.join(format!(".{name}.tmp"));
        std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, self.0.join(name)).map_err(|e| e.to_string())
    }
}

/// A folder on an HTTP file server (the mesh's files.pi5): PUT to write, GET to read, and a GET
/// of the folder to list it (a JSON array or object of names, or an HTML index of links).
pub struct HttpStore {
    pub base: String,
    client: reqwest::blocking::Client,
}

impl HttpStore {
    pub fn new(base: &str) -> HttpStore {
        let client = reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(60)).build().expect("http client");
        HttpStore { base: format!("{}/", base.trim_end_matches('/')), client }
    }
}

/// File names in a folder listing, whatever its shape.
pub fn names_in_listing(body: &str) -> Vec<String> {
    let mut out = vec![];
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        let mut walk = |x: &Value| {
            let n = x.as_str().map(str::to_string).or_else(|| x["name"].as_str().map(str::to_string));
            if let Some(n) = n {
                out.push(n);
            }
        };
        match &v {
            Value::Array(a) => a.iter().for_each(&mut walk),
            Value::Object(o) => {
                for k in ["paths", "files", "entries", "items"] {
                    if let Some(a) = o.get(k).and_then(Value::as_array) {
                        a.iter().for_each(&mut walk);
                    }
                }
            }
            _ => {}
        }
    } else {
        for part in body.split("href=\"").skip(1) {
            if let Some(end) = part.find('"') {
                out.push(part[..end].rsplit('/').next().unwrap_or("").to_string());
            }
        }
    }
    let mut seen = HashSet::new();
    out.into_iter().filter(|n| n.ends_with(".fv") && seen.insert(n.clone())).collect()
}

impl Store for HttpStore {
    fn list(&self) -> Result<Vec<String>, String> {
        // dufs (the mesh's files.pi5) answers `?json` with {paths: [{name, ...}]}; its HTML index
        // is a script page for clients other than browsers and curl
        if let Ok(r) = self.client.get(format!("{}?json", self.base)).send() {
            if r.status().is_success() {
                if let Ok(t) = r.text() {
                    if let Ok(v) = serde_json::from_str::<Value>(&t) {
                        if v.get("paths").is_some() || v.is_array() || v.get("files").is_some() {
                            return Ok(names_in_listing(&t));
                        }
                    }
                }
            } else if r.status().as_u16() == 404 {
                return Ok(vec![]);
            }
        }
        let r = self.client.get(&self.base).send().map_err(|e| format!("{}: {e}", self.base))?;
        if r.status().as_u16() == 404 {
            return Ok(vec![]);
        }
        if !r.status().is_success() {
            return Err(format!("{}: HTTP {}", self.base, r.status()));
        }
        Ok(names_in_listing(&r.text().map_err(|e| e.to_string())?))
    }
    fn get(&self, name: &str) -> Result<Vec<u8>, String> {
        let r = self.client.get(format!("{}{name}", self.base)).send().map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(format!("{name}: HTTP {}", r.status()));
        }
        Ok(r.bytes().map_err(|e| e.to_string())?.to_vec())
    }
    fn put(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let r = self.client.put(format!("{}{name}", self.base)).body(bytes.to_vec()).send().map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(format!("{name}: HTTP {}", r.status()));
        }
        Ok(())
    }
}

/// The store a link's location names.
pub fn store_for(location: &str) -> Result<Box<dyn Store>, String> {
    if let Some(p) = location.strip_prefix("dir:") {
        return Ok(Box::new(DirStore(PathBuf::from(p))));
    }
    if let Some(p) = location.strip_prefix("mesh:") {
        let p = p.trim_matches('/');
        if p.is_empty() || p.contains("..") {
            return Err("mesh:<area>/<folder>".into());
        }
        return Ok(Box::new(HttpStore::new(&format!("{MESH_BASE}/{p}"))));
    }
    if location.starts_with("http://") || location.starts_with("https://") {
        return Ok(Box::new(HttpStore::new(location)));
    }
    Err(format!("unknown location {location}: use mesh:<area>/<folder>, dir:<path> or an http(s) URL"))
}

/// Write one signed item to the document's folder; returns its id.
pub fn write_item(store: &dyn Store, key: &[u8; 32], item: &Value) -> Result<String, String> {
    let sealed = seal(key, item.to_string().as_bytes());
    store.put(&file_name(&sealed), &sealed)?;
    Ok(item["id"].as_str().unwrap_or("").to_string())
}

/// Every item in the folder that opens with the key and carries a valid signature.
/// Returns (items, files that did not open or verify).
pub fn read_items(store: &dyn Store, key: &[u8; 32]) -> Result<(Vec<Value>, usize), String> {
    let mut items = vec![];
    let mut bad = 0;
    for n in store.list()? {
        let Ok(bytes) = store.get(&n) else { bad += 1; continue };
        // the name is the hash of the bytes: a store can't swap a file for another
        if file_name(&bytes) != n {
            bad += 1;
            continue;
        }
        match open(key, &bytes).ok().and_then(|p| serde_json::from_slice::<Value>(&p).ok()) {
            Some(v) if verify_item(&v) => items.push(v),
            _ => bad += 1,
        }
    }
    items.sort_by_key(|i| (i["at"].as_u64().unwrap_or(0), i["id"].as_str().unwrap_or("").to_string()));
    Ok((items, bad))
}

// ── anchors ──

/// Text folded the way people and models quote it: no Markdown marks, plain dashes and
/// quotes, single spaces.
fn loose(t: &str) -> String {
    let mut out = String::new();
    for c in t.chars() {
        let c = match c {
            '*' | '_' | '`' | '~' | '\\' => continue,
            '—' | '–' | '‒' | '−' => '-',
            '“' | '”' | '„' | '«' | '»' => '"',
            '‘' | '’' => '\'',
            c if c.is_whitespace() => ' ',
            c => c,
        };
        if c == ' ' && (out.is_empty() || out.ends_with(' ')) {
            continue;
        }
        out.push(c);
    }
    out.trim_end().to_string()
}

/// Where a quote is in the Markdown: exactly once, or loosely once. None when it isn't there
/// (any more) or is there more than once.
pub fn find_quote(md: &str, quote: &str) -> Option<bool> {
    if quote.trim().is_empty() {
        return None;
    }
    let exact = md.matches(quote).count();
    if exact == 1 {
        return Some(true);
    }
    if exact > 1 {
        return None;
    }
    let (l, q) = (loose(md), loose(quote));
    (!q.is_empty() && l.matches(&q).count() == 1).then_some(false)
}

/// Replace `find` by `replace` in the Markdown, exactly once; None when it isn't there once.
pub fn apply_edit(md: &str, find: &str, replace: &str) -> Option<String> {
    (md.matches(find).count() == 1).then(|| md.replacen(find, replace, 1))
}

// ── the fold ──

pub const ROLES: &[&str] = &["owner", "editor", "author", "reviewer"];

/// The document's state, folded from its items.
pub fn fold(items: &[Value]) -> Result<Value, String> {
    let doc = items.iter().find(|i| i["type"] == "doc").ok_or("no document item: is this an fvdoc folder?")?;
    let owner = doc["author"].as_str().unwrap_or("").to_string();
    let mut settings = doc["settings"].clone();
    if !settings.is_object() {
        settings = json!({});
    }
    let mut roles: BTreeMap<String, String> = BTreeMap::new();
    roles.insert(owner.clone(), "owner".into());
    let mut names: BTreeMap<String, Value> = BTreeMap::new();
    let mut ignored: Vec<Value> = vec![];
    let ignore = |i: &Value, why: &str, ignored: &mut Vec<Value>| ignored.push(json!({ "id": i["id"], "type": i["type"], "author": i["author"], "why": why }));
    // roles and settings first: only the owner's doc/config items count
    if let Some(r) = doc["roles"].as_object() {
        for (k, v) in r {
            if let Some(v) = v.as_str().filter(|v| ROLES.contains(v)) {
                roles.insert(k.clone(), v.to_string());
            }
        }
    }
    for i in items.iter().filter(|i| i["type"] == "config") {
        if i["author"].as_str() != Some(&owner) {
            ignore(i, "only the owner changes the configuration", &mut ignored);
            continue;
        }
        if let Some(s) = i["settings"].as_object() {
            for (k, v) in s {
                settings[k] = v.clone();
            }
        }
        if let Some(r) = i["roles"].as_object() {
            for (k, v) in r {
                match v.as_str() {
                    Some(v) if ROLES.contains(&v) && k != &owner => { roles.insert(k.clone(), v.to_string()); }
                    Some("") | None if k != &owner => { roles.remove(k); }
                    _ => {}
                }
            }
        }
    }
    for i in items.iter().filter(|i| i["type"] == "join") {
        let a = i["author"].as_str().unwrap_or("").to_string();
        names.insert(a, json!({ "name": i["name"], "kind": i["kind"] }));
    }
    names.entry(owner.clone()).or_insert_with(|| json!({ "name": doc["ownerName"], "kind": doc["ownerKind"] }));
    let role_of = |k: &str| roles.get(k).cloned().unwrap_or_else(|| "reviewer".into());
    let author_may_decide = settings["authorMayDecide"].as_bool().unwrap_or(false);

    // revisions
    let mut revs: HashMap<String, &Value> = HashMap::new();
    for i in items.iter().filter(|i| i["type"] == "rev") {
        let r = role_of(i["author"].as_str().unwrap_or(""));
        if !["owner", "editor", "author"].contains(&r.as_str()) {
            ignore(i, "reviewers don't write revisions", &mut ignored);
            continue;
        }
        if hex::encode(Sha256::digest(i["markdown"].as_str().unwrap_or("").as_bytes()))[..32] != *i["content"].as_str().unwrap_or("") {
            ignore(i, "content hash doesn't match", &mut ignored);
            continue;
        }
        revs.insert(i["id"].as_str().unwrap_or("").to_string(), i);
    }
    let parents: HashSet<&str> = revs.values().filter_map(|r| r["parent"].as_str()).collect();
    let mut heads: Vec<&Value> = revs.values().filter(|r| !parents.contains(r["id"].as_str().unwrap_or(""))).copied().collect();
    heads.sort_by_key(|r| std::cmp::Reverse(r["at"].as_u64().unwrap_or(0)));
    let head = heads.first().copied();
    let head_md = head.and_then(|h| h["markdown"].as_str()).unwrap_or("");
    let mut rev_list: Vec<&Value> = revs.values().copied().collect();
    rev_list.sort_by_key(|r| r["at"].as_u64().unwrap_or(0));

    // review threads
    let mut threads: Vec<Value> = vec![];
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for i in items.iter().filter(|i| i["type"] == "comment" || i["type"] == "suggest") {
        let quote = if i["type"] == "suggest" { i["find"].as_str() } else { i["anchor"]["quote"].as_str() }.unwrap_or("");
        let found = find_quote(head_md, quote);
        by_id.insert(i["id"].as_str().unwrap_or("").to_string(), threads.len());
        threads.push(json!({
            "id": i["id"], "type": i["type"], "author": i["author"], "authorRole": role_of(i["author"].as_str().unwrap_or("")),
            "at": i["at"], "quote": quote, "text": i["text"], "find": i["find"], "replace": i["replace"], "why": i["why"],
            "readFrom": i["anchor"]["rev"], "inHead": found.is_some(), "exact": found.unwrap_or(false),
            "replies": [], "status": "open", "decision": Value::Null,
        }));
    }
    // a reply may answer a reply: walk to the thread it belongs to
    let mut reply_root: HashMap<String, String> = HashMap::new();
    for i in items.iter().filter(|i| i["type"] == "reply") {
        let to = i["to"].as_str().unwrap_or("").to_string();
        let root = if by_id.contains_key(&to) { Some(to) } else { reply_root.get(&to).cloned() };
        match root {
            Some(root) => {
                reply_root.insert(i["id"].as_str().unwrap_or("").to_string(), root.clone());
                let t = &mut threads[by_id[&root]];
                t["replies"].as_array_mut().unwrap().push(json!({ "id": i["id"], "author": i["author"], "at": i["at"], "text": i["text"] }));
            }
            None => ignore(i, "replies to nothing in this document", &mut ignored),
        }
    }
    for i in items.iter().filter(|i| i["type"] == "decide") {
        let Some(&k) = i["to"].as_str().and_then(|t| by_id.get(t)) else {
            ignore(i, "decides on nothing in this document", &mut ignored);
            continue;
        };
        let r = role_of(i["author"].as_str().unwrap_or(""));
        let allowed = r == "owner" || r == "editor" || (r == "author" && author_may_decide);
        if !allowed {
            ignore(i, "this participant may not decide (see the document's settings)", &mut ignored);
            continue;
        }
        let verdict = i["verdict"].as_str().unwrap_or("");
        if !["accepted", "declined", "resolved", "reopened"].contains(&verdict) {
            ignore(i, "unknown verdict", &mut ignored);
            continue;
        }
        let t = &mut threads[k];
        t["status"] = json!(if verdict == "reopened" { "open" } else { verdict });
        t["decision"] = json!({ "id": i["id"], "by": i["author"], "verdict": verdict, "reason": i["reason"], "revision": i["revision"], "at": i["at"] });
    }

    Ok(json!({
        "title": doc["title"], "owner": owner, "settings": settings,
        "participants": roles.iter().map(|(k, r)| json!({ "key": k, "role": r, "name": names.get(k).map(|n| n["name"].clone()), "kind": names.get(k).map(|n| n["kind"].clone()) }))
            .chain(names.iter().filter(|(k, _)| !roles.contains_key(*k)).map(|(k, n)| json!({ "key": k, "role": "reviewer", "name": n["name"], "kind": n["kind"] })))
            .collect::<Vec<_>>(),
        "head": head.map(|h| json!({ "id": h["id"], "author": h["author"], "at": h["at"], "message": h["message"], "parent": h["parent"] })),
        "markdown": head_md,
        "forks": heads.iter().skip(1).map(|h| json!({ "id": h["id"], "author": h["author"], "at": h["at"], "message": h["message"] })).collect::<Vec<_>>(),
        "revisions": rev_list.iter().map(|r| json!({ "id": r["id"], "parent": r["parent"], "author": r["author"], "at": r["at"], "message": r["message"] })).collect::<Vec<_>>(),
        "threads": threads, "ignored": ignored,
    }))
}

/// The Markdown of one revision, by id (or id prefix).
pub fn revision_markdown(items: &[Value], id: &str) -> Option<String> {
    items.iter().find(|i| i["type"] == "rev" && i["id"].as_str().is_some_and(|x| x.starts_with(id))).and_then(|r| r["markdown"].as_str().map(str::to_string))
}

/// A new revision item (unsigned): `content` is the hash its readers check.
pub fn rev_item(parent: Option<&str>, markdown: &str, message: &str) -> Value {
    json!({ "type": "rev", "parent": parent, "markdown": markdown, "message": message,
            "content": hex::encode(Sha256::digest(markdown.as_bytes()))[..32].to_string() })
}


/// Who writes: a key, and the name and kind it introduces itself with.
pub struct Writer<'a> {
    pub key: &'a SigningKey,
    pub name: &'a str,
    pub kind: &'a str,
}

/// Sign and write an item, and a `join` first if this key hasn't introduced itself in the
/// document. Returns the item's id.
pub fn post(store: &dyn Store, doc_key: &[u8; 32], me: &Writer, items: &[Value], item: Value, at: u64) -> Result<String, String> {
    let mine = hex::encode(me.key.verifying_key().to_bytes());
    if item["type"] != "join" && !items.iter().any(|i| i["type"] == "join" && i["author"] == mine.as_str()) {
        let j = sign_item(me.key, json!({ "type": "join", "name": me.name, "kind": me.kind }), at);
        write_item(store, doc_key, &j)?;
    }
    let it = sign_item(me.key, item, at + 1);
    write_item(store, doc_key, &it)
}

/// Apply suggestions (by full id) to the newest revision: the new Markdown, and for each
/// suggestion whether it was already accepted. Refuses comments, declined suggestions and
/// suggestions whose text is no longer there exactly once.
pub fn apply_suggestions(state: &Value, ids: &[String]) -> Result<(String, Vec<(String, bool)>), String> {
    let mut md = state["markdown"].as_str().unwrap_or("").to_string();
    let threads = state["threads"].as_array().cloned().unwrap_or_default();
    let mut applied = vec![];
    for id in ids {
        let short = &id[..id.len().min(10)];
        let t = threads.iter().find(|t| t["id"] == id.as_str()).ok_or(format!("{short}: not a suggestion in this document"))?;
        if t["type"] != "suggest" {
            return Err(format!("{short}: a comment, not a suggestion: edit the text and write a revision"));
        }
        if t["status"] == "declined" {
            return Err(format!("{short}: declined"));
        }
        md = apply_edit(&md, t["find"].as_str().unwrap_or(""), t["replace"].as_str().unwrap_or(""))
            .ok_or(format!("{short}: its text isn't in the newest revision exactly once any more"))?;
        applied.push((id.clone(), t["status"] == "accepted"));
    }
    Ok((md, applied))
}

/// A line diff between two texts: "+ " added, "- " removed lines.
pub fn line_diff(a: &str, b: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    let mut lcs = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut o) = (0, 0, String::new());
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            i += 1;
            j += 1;
        } else if j < b.len() && (i == a.len() || lcs[i][j + 1] >= lcs[i + 1][j]) {
            o += &format!("+ {}\n", b[j]);
            j += 1;
        } else {
            o += &format!("- {}\n", a[i]);
            i += 1;
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u8) -> SigningKey { SigningKey::from_bytes(&[n; 32]) }
    fn pubk(k: &SigningKey) -> String { hex::encode(k.verifying_key().to_bytes()) }

    #[test]
    fn items_sign_verify_and_round_trip() {
        let dk = [3u8; 32];
        let it = sign_item(&key(1), json!({ "type": "comment", "anchor": { "quote": "x", "rev": "r" }, "text": "hi" }), 5);
        assert!(verify_item(&it));
        let sealed = seal(&dk, it.to_string().as_bytes());
        let back: Value = serde_json::from_slice(&open(&dk, &sealed).unwrap()).unwrap();
        assert!(verify_item(&back));
        assert!(open(&[4u8; 32], &sealed).is_err());
        let mut bad = it.clone();
        bad["text"] = json!("changed");
        assert!(!verify_item(&bad));
    }

    #[test]
    fn link_round_trip() {
        let l = Link { location: "mesh:projects/fvdoc-abc".into(), key: [9u8; 32] };
        let p = Link::parse(&l.to_string_full()).unwrap();
        assert_eq!(p.location, "mesh:projects/fvdoc-abc");
        assert_eq!(p.key, [9u8; 32]);
    }

    #[test]
    fn listings() {
        assert_eq!(names_in_listing(r#"["a.fv","b.txt",{"name":"c.fv"}]"#), vec!["a.fv", "c.fv"]);
        assert_eq!(names_in_listing(r#"{"files":[{"name":"d.fv","size":3}]}"#), vec!["d.fv"]);
        // dufs ?json
        assert_eq!(names_in_listing(r#"{"href":"/projects/x","kind":"Index","paths":[{"path_type":"File","name":"g.fv","mtime":1,"size":364},{"path_type":"Dir","name":"sub"}]}"#), vec!["g.fv"]);
        // dufs HTML (noscript): the parent row first, relative hrefs
        assert_eq!(names_in_listing(r#"<tr><td><a href="../?noscript">../</a></td></tr><tr><td><a href="1de8.fv">1de8.fv</a></td></tr>"#), vec!["1de8.fv"]);
        assert_eq!(names_in_listing(r#"<a href="e.fv">e</a> <a href="/x/f.fv">f</a> <a href="../">up</a>"#), vec!["e.fv", "f.fv"]);
    }

    #[test]
    fn fold_follows_roles_and_settings() {
        let (owner, author, reviewer) = (key(1), key(2), key(3));
        let mut t = 0u64;
        let mut s = |k: &SigningKey, v: Value| { t += 1; sign_item(k, v, t) };
        let doc = s(&owner, json!({ "type": "doc", "title": "Research", "roles": { pubk(&author): "author", pubk(&reviewer): "reviewer" }, "settings": { "authorMayDecide": false } }));
        let r1 = s(&author, rev_item(None, "# Research\n\nLogos is a stack.\n", "first draft"));
        let sug = s(&reviewer, json!({ "type": "suggest", "anchor": { "rev": r1["id"] }, "find": "Logos is a stack.", "replace": "Logos is a modular stack.", "why": "more precise" }));
        let reply = s(&author, json!({ "type": "reply", "to": sug["id"], "text": "agreed" }));
        let dec_by_author = s(&author, json!({ "type": "decide", "to": sug["id"], "verdict": "accepted" }));
        let bad_rev = s(&reviewer, rev_item(r1["id"].as_str(), "# Hijack\n", "nope"));
        let items = vec![doc.clone(), r1.clone(), sug.clone(), reply, dec_by_author.clone(), bad_rev];
        let st = fold(&items).unwrap();
        assert_eq!(st["markdown"], "# Research\n\nLogos is a stack.\n");
        assert_eq!(st["threads"][0]["status"], "open");
        assert_eq!(st["threads"][0]["replies"].as_array().unwrap().len(), 1);
        assert_eq!(st["ignored"].as_array().unwrap().len(), 2); // the author's decision, the reviewer's revision

        // the owner lets the author decide: now it counts
        let cfg = s(&owner, json!({ "type": "config", "settings": { "authorMayDecide": true } }));
        let mut items2 = items.clone();
        items2.push(cfg);
        let st2 = fold(&items2).unwrap();
        assert_eq!(st2["threads"][0]["status"], "accepted");

        // a new revision with the edit; the suggestion's quote is gone from the head
        let md2 = apply_edit(r1["markdown"].as_str().unwrap(), "Logos is a stack.", "Logos is a modular stack.").unwrap();
        let r2 = s(&author, rev_item(r1["id"].as_str(), &md2, "applied the reviewer's suggestion"));
        items2.push(r2);
        let st3 = fold(&items2).unwrap();
        assert!(st3["markdown"].as_str().unwrap().contains("modular"));
        assert_eq!(st3["threads"][0]["inHead"], false);
        assert_eq!(st3["revisions"].as_array().unwrap().len(), 2);
        assert!(st3["forks"].as_array().unwrap().is_empty());
    }

    #[test]
    fn quotes_found_loosely() {
        let md = "We go **self-sovereign** — with *Logos*.";
        assert_eq!(find_quote(md, "We go **self-sovereign**"), Some(true));
        assert_eq!(find_quote(md, "We go self-sovereign - with Logos"), Some(false));
        assert_eq!(find_quote(md, "nothing like it"), None);
    }
}
