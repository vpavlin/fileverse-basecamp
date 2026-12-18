//! Frame-synced documents (Option B, docs/FRAMES.md): a chat-bound document's text as a
//! Yjs CRDT whose edits travel as ContentFrames (LIP 240) inside the chat group's MLS
//! session, so the group's membership is the document's access control.
//!
//! This file is the engine, plain Rust and tested here: the document, the three frame
//! payloads (domain 7000: 1 EDITS, 2 SNAPSHOT, 3 SNAPSHOT_REQUEST) and the snapshot seal.
//! The glue (chat_module_persist calls, the listener, Logos Storage) is in glue.rs.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use rand::RngCore;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{Doc, GetString, ReadTxn, StateVector, Text, Transact, Update};

use crate::b64;

pub const DOMAIN: i64 = 7000;
pub const TAG_EDITS: i64 = 1;
pub const TAG_SNAPSHOT: i64 = 2;
pub const TAG_REQUEST: i64 = 3;
/// An EDITS frame's update stays under this; a bigger catch-up goes through Logos Storage.
/// (send_frame refuses payloads over 96 KiB.)
pub const INLINE_MAX: usize = 90 * 1024;
const FORMAT: u8 = 1;
pub const FLAG_ANSWER: u8 = 1;

/// One document: its Yjs state (one Y.Text, `md`, holding the Markdown).
pub struct FrameDoc {
    doc: Doc,
}

impl Default for FrameDoc {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameDoc {
    pub fn new() -> Self {
        FrameDoc { doc: Doc::new() }
    }

    /// From a state saved with `state()`.
    pub fn load(state: &[u8]) -> Result<Self, String> {
        let d = FrameDoc::new();
        d.apply(state)?;
        Ok(d)
    }

    pub fn text(&self) -> String {
        let t = self.doc.get_or_insert_text("md");
        let txn = self.doc.transact();
        t.get_string(&txn)
    }

    /// Everything, as one Yjs update.
    pub fn state(&self) -> Vec<u8> {
        self.doc.transact().encode_state_as_update_v1(&StateVector::default())
    }

    pub fn state_vector(&self) -> Vec<u8> {
        self.doc.transact().state_vector().encode_v1()
    }

    /// What a peer at state vector `sv` lacks (all of it for an unreadable `sv`).
    pub fn diff_for(&self, sv: &[u8]) -> Vec<u8> {
        let sv = StateVector::decode_v1(sv).unwrap_or_default();
        self.doc.transact().encode_state_as_update_v1(&sv)
    }

    /// Does this document hold edits a peer at `sv` has not seen? (Insertions advance a
    /// state vector; a deletion alone does not, so a peer that missed only deletions is
    /// caught up by the next edit's frame instead.)
    pub fn ahead_of(&self, sv: &[u8]) -> bool {
        let theirs = StateVector::decode_v1(sv).unwrap_or_default();
        let ours = self.doc.transact().state_vector();
        ours.iter().any(|(c, k)| *k > theirs.get(c))
    }

    /// Has a peer at `sv` seen edits this document has not?
    pub fn behind(&self, sv: &[u8]) -> bool {
        let Ok(theirs) = StateVector::decode_v1(sv) else { return false };
        let ours = self.doc.transact().state_vector();
        theirs.iter().any(|(c, k)| *k > ours.get(c))
    }

    /// Apply a peer's update. Returns whether the text changed.
    pub fn apply(&self, update: &[u8]) -> Result<bool, String> {
        let before = self.text();
        let u = Update::decode_v1(update).map_err(|e| format!("not a Yjs update: {e}"))?;
        self.doc.transact_mut().apply_update(u).map_err(|e| format!("Yjs update: {e}"))?;
        Ok(self.text() != before)
    }

    /// The user's text, edited starting from `base` (the text they last saw). Their change is
    /// the one region `base` -> `new` differs in; when others changed the document since
    /// `base`, it is moved past their change. Returns this edit's Yjs update (empty when
    /// nothing changed).
    pub fn set_text(&self, base: &str, new: &str) -> Vec<u8> {
        let cur = self.text();
        let (os, od, oi) = region(base, new);
        if od == 0 && oi.is_empty() {
            return vec![];
        }
        // our region, in the current text's byte offsets
        let (at, del) = if cur == base {
            (os, od)
        } else {
            let (ts, td, ti) = region(base, &cur);
            if os + od <= ts {
                (os, od)
            } else if os >= ts + td {
                (os + ti.len() - td, od)
            } else {
                // we both changed the same place: keep theirs, add ours after it
                (ts + ti.len(), 0)
            }
        };
        let at = at.min(cur.len());
        let del = del.min(cur.len() - at);
        let t = self.doc.get_or_insert_text("md");
        let mut txn = self.doc.transact_mut();
        if del > 0 {
            t.remove_range(&mut txn, at as u32, del as u32);
        }
        if !oi.is_empty() {
            t.insert(&mut txn, at as u32, &oi);
        }
        txn.encode_update_v1()
    }
}

/// The one region `a` and `b` differ in, in `a`'s byte offsets: (start, bytes removed, text
/// inserted). Both ends on character boundaries.
pub fn region(a: &str, b: &str) -> (usize, usize, String) {
    let mut pre = 0;
    for ((i, ca), cb) in a.char_indices().zip(b.chars()) {
        if ca != cb {
            break;
        }
        pre = i + ca.len_utf8();
    }
    let (ra, rb) = (&a[pre..], &b[pre..]);
    let mut suf = 0;
    for (ca, cb) in ra.chars().rev().zip(rb.chars().rev()) {
        if ca != cb {
            break;
        }
        suf += ca.len_utf8();
    }
    let suf = suf.min(ra.len()).min(rb.len());
    (pre, ra.len() - suf, rb[..rb.len() - suf].to_string())
}

/// Merge several Yjs updates into one.
pub fn merge(updates: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    if updates.len() == 1 {
        return Ok(updates[0].clone());
    }
    yrs::merge_updates_v1(updates.iter().map(|u| u.as_slice())).map_err(|e| e.to_string())
}

// ── payloads ─────────────────────────────────────────────────────────────────

/// A new document id: 32 random bytes, as 64 hex characters (the shape of a Reflection
/// note id, so Chat carries it the same way).
pub fn new_id() -> String {
    let mut b = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut b);
    hex::encode(b)
}

pub fn is_id(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// EDITS: [format, flags, doc id (32 bytes), Yjs update].
pub fn edits(doc: &str, flags: u8, update: &[u8]) -> Result<Vec<u8>, String> {
    let id = hex::decode(doc).map_err(|_| "bad document id")?;
    if id.len() != 32 {
        return Err("bad document id".into());
    }
    let mut p = Vec::with_capacity(34 + update.len());
    p.push(FORMAT);
    p.push(flags);
    p.extend_from_slice(&id);
    p.extend_from_slice(update);
    Ok(p)
}

/// An EDITS payload's (doc id, flags, update).
pub fn parse_edits(p: &[u8]) -> Option<(String, u8, &[u8])> {
    if p.len() < 34 || p[0] != FORMAT {
        return None;
    }
    Some((hex::encode(&p[2..34]), p[1], &p[34..]))
}

pub fn request(doc: &str, sv: &[u8]) -> Vec<u8> {
    json!({ "v": 1, "doc": doc, "heads": b64::encode(sv) }).to_string().into_bytes()
}

/// A SNAPSHOT_REQUEST's (doc id, state vector).
pub fn parse_request(p: &[u8]) -> Option<(String, Vec<u8>)> {
    let v: Value = serde_json::from_slice(p).ok()?;
    let doc = v["doc"].as_str().filter(|d| is_id(d))?.to_lowercase();
    let sv = b64::decode(v["heads"].as_str().unwrap_or("")).unwrap_or_default();
    Some((doc, sv))
}

/// A sealed snapshot: (ciphertext = nonce || AES-256-GCM, key).
pub fn seal(state: &[u8]) -> (Vec<u8>, [u8; 32]) {
    let mut key = [0u8; 32];
    let mut nonce = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut key);
    rand::thread_rng().fill_bytes(&mut nonce);
    let c = Aes256Gcm::new_from_slice(&key).expect("32-byte key");
    let mut out = nonce.to_vec();
    out.extend(c.encrypt(Nonce::from_slice(&nonce), state).expect("encrypt"));
    (out, key)
}

pub fn open(sealed: &[u8], key: &[u8]) -> Result<Vec<u8>, String> {
    if sealed.len() < 12 + 16 || key.len() != 32 {
        return Err("not a sealed snapshot".into());
    }
    let c = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
    c.decrypt(Nonce::from_slice(&sealed[..12]), &sealed[12..]).map_err(|_| "the snapshot did not decrypt".to_string())
}

pub fn snapshot(doc: &str, cid: &str, key: &[u8], sv: &[u8], sealed: &[u8]) -> Vec<u8> {
    json!({ "v": 1, "doc": doc, "cid": cid, "key": b64::encode(key), "heads": b64::encode(sv),
            "size": sealed.len(), "sha256": hex::encode(Sha256::digest(sealed)) })
        .to_string()
        .into_bytes()
}

pub struct Snapshot {
    pub doc: String,
    pub cid: String,
    pub key: Vec<u8>,
    pub heads: Vec<u8>,
    pub size: u64,
    pub sha256: String,
}

pub fn parse_snapshot(p: &[u8]) -> Option<Snapshot> {
    let v: Value = serde_json::from_slice(p).ok()?;
    Some(Snapshot {
        doc: v["doc"].as_str().filter(|d| is_id(d))?.to_lowercase(),
        cid: v["cid"].as_str().filter(|c| !c.is_empty())?.to_string(),
        key: b64::decode(v["key"].as_str()?).ok()?,
        heads: b64::decode(v["heads"].as_str().unwrap_or("")).unwrap_or_default(),
        size: v["size"].as_u64().unwrap_or(0),
        sha256: v["sha256"].as_str().unwrap_or("").to_lowercase(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sync(a: &FrameDoc, b: &FrameDoc) {
        b.apply(&a.diff_for(&b.state_vector())).unwrap();
        a.apply(&b.diff_for(&a.state_vector())).unwrap();
    }

    #[test]
    fn region_finds_the_change() {
        assert_eq!(region("hello world", "hello brave world"), (6, 0, "brave ".into()));
        assert_eq!(region("abc", "abc"), (3, 0, String::new()));
        assert_eq!(region("aXc", "aYc"), (1, 1, "Y".into()));
        assert_eq!(region("čau", "čaau"), (3, 0, "a".into()));
        assert_eq!(region("aaa", "aa"), (2, 1, String::new()));
    }

    #[test]
    fn edits_converge() {
        let a = FrameDoc::new();
        let u = a.set_text("", "# Notes\n\nfirst line\n");
        let b = FrameDoc::new();
        assert!(b.apply(&u).unwrap());
        assert_eq!(b.text(), a.text());
        // concurrent edits at both ends
        let base = a.text();
        let ua = a.set_text(&base, &format!("{base}from a\n"));
        let ub = b.set_text(&base, &base.replace("# Notes", "# Team notes"));
        a.apply(&ub).unwrap();
        b.apply(&ua).unwrap();
        assert_eq!(a.text(), b.text());
        assert_eq!(a.text(), "# Team notes\n\nfirst line\nfrom a\n");
    }

    #[test]
    fn stale_base_moves_past_remote_change() {
        let a = FrameDoc::new();
        a.set_text("", "one two three");
        let base = a.text();
        // a remote edit at the start arrives before the user's save
        let b = FrameDoc::load(&a.state()).unwrap();
        a.apply(&b.set_text(&base, "zero one two three")).unwrap();
        // the user, still at `base`, appended at the end
        a.set_text(&base, "one two three four");
        assert_eq!(a.text(), "zero one two three four");
    }

    #[test]
    fn catch_up_by_state_vector() {
        let a = FrameDoc::new();
        a.set_text("", "hello");
        let b = FrameDoc::new();
        assert!(a.ahead_of(&b.state_vector()));
        assert!(b.behind(&a.state_vector()));
        sync(&a, &b);
        assert!(!a.ahead_of(&b.state_vector()));
        assert_eq!(b.text(), "hello");
    }

    #[test]
    fn payloads_round_trip() {
        let id = new_id();
        let p = edits(&id, FLAG_ANSWER, b"xyz").unwrap();
        assert_eq!(parse_edits(&p), Some((id.clone(), FLAG_ANSWER, &b"xyz"[..])));
        let r = request(&id, b"\x01\x02");
        assert_eq!(parse_request(&r), Some((id.clone(), vec![1, 2])));
        let (sealed, key) = seal(b"state");
        assert_eq!(open(&sealed, &key).unwrap(), b"state");
        let s = parse_snapshot(&snapshot(&id, "zDv", &key, b"\x01", &sealed)).unwrap();
        assert_eq!((s.doc, s.cid, s.key), (id, "zDv".to_string(), key.to_vec()));
    }

    #[test]
    fn merged_updates_apply() {
        let a = FrameDoc::new();
        let u1 = a.set_text("", "ab");
        let u2 = a.set_text("ab", "abc");
        let b = FrameDoc::new();
        b.apply(&merge(&[u1, u2]).unwrap()).unwrap();
        assert_eq!(b.text(), "abc");
    }
}
