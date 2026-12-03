//! fvdoc: write and review Fileverse documents together (docs/FVDOC.md, ADR 0004).
//! Run `fvdoc help`.

use ed25519_dalek::SigningKey;
use fileverse_core::review::{self, Link, Store};
use serde_json::{json, Value};
use std::path::PathBuf;

const HELP: &str = "fvdoc: write and review Fileverse documents together (agents and people)

  fvdoc init --name NAME [--kind agent|person]      make this machine's identity (once)
  fvdoc whoami                                       your key, name and kind
  fvdoc new --title T [--at LOCATION] [--file F.md] [--message M]
            [--author KEY] [--editor KEY] [--reviewer KEY] [--author-may-decide]
                                                     create a document; prints its link
  fvdoc show LINK [--json]                           the current document and its review
  fvdoc export LINK [--rev ID]                       the Markdown of the newest (or a given) revision
  fvdoc diff LINK --from ID [--to ID]                line diff between two revisions
  fvdoc revise LINK --file F.md --message M          write a new revision
  fvdoc comment LINK --quote Q --text T              comment on a passage
  fvdoc suggest LINK --find F --replace R --why W    suggest an edit
  fvdoc reply LINK --to ID --text T                  answer a comment, suggestion or reply
  fvdoc decide LINK --to ID (--accept|--decline|--resolve|--reopen) [--reason R] [--revision ID]
  fvdoc apply LINK --to ID[,ID...] [--message M]     apply suggestions in a new revision and mark them accepted
  fvdoc config LINK [--role KEY=ROLE ...] [--author-may-decide on|off]   (owner only)

LINK is fvdoc:<location>#key=..., LOCATION is mesh:<area>/<folder> (the mesh file server),
dir:<path> or an http(s) folder URL. Default for new: mesh:projects/fvdoc-<random>.
IDs may be shortened to their first 6+ characters. Roles: owner, editor, author, reviewer.
Identity: $FVDOC_HOME (default ~/.config/fvdoc)/identity.json, mode 600.";

struct Args(Vec<String>);

impl Args {
    fn flag(&mut self, name: &str) -> bool {
        if let Some(i) = self.0.iter().position(|a| a == name) {
            self.0.remove(i);
            true
        } else {
            false
        }
    }
    fn opt(&mut self, name: &str) -> Option<String> {
        let i = self.0.iter().position(|a| a == name)?;
        if i + 1 >= self.0.len() {
            return None;
        }
        let v = self.0.remove(i + 1);
        self.0.remove(i);
        Some(v)
    }
    fn many(&mut self, name: &str) -> Vec<String> {
        let mut out = vec![];
        while let Some(v) = self.opt(name) {
            out.push(v);
        }
        out
    }
    fn need(&mut self, name: &str) -> Result<String, String> {
        self.opt(name).ok_or_else(|| format!("{name} is needed (fvdoc help)"))
    }
    fn pos(&mut self) -> Result<String, String> {
        if self.0.is_empty() {
            return Err("the document's link is needed".into());
        }
        Ok(self.0.remove(0))
    }
}

fn home() -> PathBuf {
    std::env::var_os("FVDOC_HOME").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/fvdoc")
    })
}

struct Me {
    key: SigningKey,
    name: String,
    kind: String,
}

fn identity() -> Result<Me, String> {
    let p = home().join("identity.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).map_err(|_| format!("no identity at {}: run fvdoc init --name NAME", p.display()))?)
        .map_err(|e| e.to_string())?;
    let seed: [u8; 32] = hex::decode(v["seed"].as_str().unwrap_or("")).unwrap_or_default().try_into().map_err(|_| "identity.json is damaged".to_string())?;
    Ok(Me { key: SigningKey::from_bytes(&seed), name: v["name"].as_str().unwrap_or("").into(), kind: v["kind"].as_str().unwrap_or("agent").into() })
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn me_hex(me: &Me) -> String {
    hex::encode(me.key.verifying_key().to_bytes())
}

/// Write an item, and a `join` first if this identity hasn't introduced itself in the document.
fn post(store: &dyn Store, link: &Link, me: &Me, items: &[Value], item: Value) -> Result<String, String> {
    let mine = me_hex(me);
    if !items.iter().any(|i| i["type"] == "join" && i["author"] == mine) && item["type"] != "join" {
        let j = review::sign_item(&me.key, json!({ "type": "join", "name": me.name, "kind": me.kind }), now());
        review::write_item(store, &link.key, &j)?;
    }
    let it = review::sign_item(&me.key, item, now());
    review::write_item(store, &link.key, &it)
}

fn load(link: &Link) -> Result<(Box<dyn Store>, Vec<Value>), String> {
    let store = review::store_for(&link.location)?;
    let (items, bad) = review::read_items(store.as_ref(), &link.key)?;
    if bad > 0 {
        eprintln!("({bad} file(s) in the folder did not open or verify; ignored)");
    }
    Ok((store, items))
}

/// The full id of an item, from an id or a prefix of at least 6 characters.
fn resolve_id(items: &[Value], short: &str) -> Result<String, String> {
    if short.len() < 6 {
        return Err(format!("{short}: give at least 6 characters of the id"));
    }
    let hits: Vec<&str> = items.iter().filter_map(|i| i["id"].as_str()).filter(|id| id.starts_with(short)).collect();
    match hits.as_slice() {
        [one] => Ok(one.to_string()),
        [] => Err(format!("{short}: no such item in this document")),
        _ => Err(format!("{short}: more than one item starts with that; give more of the id")),
    }
}

/// A participant as people read it: name (role, kind). A name that another key in the document
/// also uses gets the key's start, so a look-alike can't pass for someone else.
fn name_of(state: &Value, key: &str) -> String {
    let ps = state["participants"].as_array().cloned().unwrap_or_default();
    ps.iter().find(|p| p["key"] == key).map(|p| {
        let n = p["name"].as_str().unwrap_or("");
        let shared = !n.is_empty() && ps.iter().filter(|q| q["name"].as_str() == Some(n)).count() > 1;
        let shown = if n.is_empty() { key.get(..8).unwrap_or(key).to_string() } else if shared { format!("{n} [{}]", key.get(..8).unwrap_or(key)) } else { n.to_string() };
        format!("{} ({}{})", shown, p["role"].as_str().unwrap_or(""), p["kind"].as_str().map(|k| format!(", {k}")).unwrap_or_default())
    }).unwrap_or_else(|| key.get(..8).unwrap_or(key).to_string())
}

fn show_text(state: &Value) -> String {
    let mut o = String::new();
    o += &format!("# {}\n", state["title"].as_str().unwrap_or("(untitled)"));
    if let Some(h) = state["head"].as_object() {
        o += &format!("revision {} by {}: {}\n", &h["id"].as_str().unwrap_or("")[..10], name_of(state, h["author"].as_str().unwrap_or("")), h["message"].as_str().unwrap_or(""));
    } else {
        o += "no revision yet\n";
    }
    for f in state["forks"].as_array().into_iter().flatten() {
        o += &format!("FORK: another newest revision {} by {} (\"{}\"); a person should pick or merge\n", &f["id"].as_str().unwrap_or("")[..10], name_of(state, f["author"].as_str().unwrap_or("")), f["message"].as_str().unwrap_or(""));
    }
    o += &format!("settings: author may decide = {}\n", state["settings"]["authorMayDecide"].as_bool().unwrap_or(false));
    o += "participants:\n";
    for p in state["participants"].as_array().into_iter().flatten() {
        o += &format!("  {} {}\n", &p["key"].as_str().unwrap_or("")[..16], name_of(state, p["key"].as_str().unwrap_or("")));
    }
    o += "\n---\n";
    o += state["markdown"].as_str().unwrap_or("");
    o += "\n---\n";
    let threads = state["threads"].as_array().cloned().unwrap_or_default();
    let open = threads.iter().filter(|t| t["status"] == "open").count();
    o += &format!("review: {} thread(s), {} open\n", threads.len(), open);
    for t in &threads {
        let id = &t["id"].as_str().unwrap_or("")[..10];
        let where_ = if t["inHead"].as_bool().unwrap_or(false) { "" } else { " [quote not in the newest revision]" };
        o += &format!("\n[{}] {} {} by {}{}\n", t["status"].as_str().unwrap_or(""), t["type"].as_str().unwrap_or(""), id, name_of(&state, t["author"].as_str().unwrap_or("")), where_);
        if t["type"] == "suggest" {
            o += &format!("  find:    {}\n  replace: {}\n  why:     {}\n", t["find"].as_str().unwrap_or(""), t["replace"].as_str().unwrap_or(""), t["why"].as_str().unwrap_or(""));
        } else {
            o += &format!("  on:      \"{}\"\n  comment: {}\n", t["quote"].as_str().unwrap_or(""), t["text"].as_str().unwrap_or(""));
        }
        for r in t["replies"].as_array().into_iter().flatten() {
            o += &format!("  reply {} by {}: {}\n", &r["id"].as_str().unwrap_or("")[..10], name_of(&state, r["author"].as_str().unwrap_or("")), r["text"].as_str().unwrap_or(""));
        }
        if let Some(d) = t["decision"].as_object() {
            o += &format!("  {} by {}{}{}\n", d["verdict"].as_str().unwrap_or(""), name_of(&state, d["by"].as_str().unwrap_or("")),
                d["reason"].as_str().filter(|r| !r.is_empty()).map(|r| format!(": {r}")).unwrap_or_default(),
                d["revision"].as_str().map(|r| format!(" (in revision {})", &r[..r.len().min(10)])).unwrap_or_default());
        }
    }
    let ign = state["ignored"].as_array().map(|a| a.len()).unwrap_or(0);
    if ign > 0 {
        o += &format!("\n({ign} item(s) ignored: not allowed for their author; see show --json)\n");
    }
    o
}

fn read_file_arg(path: &str) -> Result<String, String> {
    if path == "-" {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut s).map_err(|e| e.to_string())?;
        return Ok(s);
    }
    std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

fn line_diff(a: &str, b: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    // longest common subsequence, then walk it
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
    if o.is_empty() { "(no differences)\n".into() } else { o }
}

fn run() -> Result<(), String> {
    let mut all: Vec<String> = std::env::args().skip(1).collect();
    if all.is_empty() {
        println!("{HELP}");
        return Ok(());
    }
    let cmd = all.remove(0);
    let mut a = Args(all);
    match cmd.as_str() {
        "help" | "--help" | "-h" => println!("{HELP}"),
        "init" => {
            let name = a.need("--name")?;
            let kind = a.opt("--kind").unwrap_or_else(|| "agent".into());
            if kind != "agent" && kind != "person" {
                return Err("--kind is agent or person".into());
            }
            let p = home().join("identity.json");
            if p.exists() && !a.flag("--force") {
                return Err(format!("{} exists; --force replaces it (and its key)", p.display()));
            }
            std::fs::create_dir_all(home()).map_err(|e| e.to_string())?;
            let seed: [u8; 32] = rand::random();
            let body = json!({ "seed": hex::encode(seed), "name": name, "kind": kind }).to_string();
            #[cfg(unix)]
            {
                use std::io::Write;
                use std::os::unix::fs::OpenOptionsExt;
                let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&p).map_err(|e| e.to_string())?;
                f.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
            }
            #[cfg(not(unix))]
            std::fs::write(&p, body).map_err(|e| e.to_string())?;
            println!("{}", hex::encode(SigningKey::from_bytes(&seed).verifying_key().to_bytes()));
        }
        "whoami" => {
            let me = identity()?;
            println!("{} {} ({})", me_hex(&me), me.name, me.kind);
        }
        "new" => {
            let me = identity()?;
            let title = a.need("--title")?;
            let location = a.opt("--at").unwrap_or_else(|| format!("mesh:projects/fvdoc-{}", hex::encode(rand::random::<[u8; 6]>())));
            let mut roles = serde_json::Map::new();
            for (flag, role) in [("--author", "author"), ("--editor", "editor"), ("--reviewer", "reviewer")] {
                for k in a.many(flag) {
                    roles.insert(k, json!(role));
                }
            }
            let may = a.flag("--author-may-decide");
            let file = a.opt("--file");
            let message = a.opt("--message").unwrap_or_else(|| "first revision".into());
            let link = Link { location, key: rand::random() };
            let store = review::store_for(&link.location)?;
            if !store.list()?.is_empty() {
                return Err(format!("{} already holds files; pick another --at", link.location));
            }
            let doc = review::sign_item(&me.key, json!({ "type": "doc", "title": title, "ownerName": me.name, "ownerKind": me.kind,
                "roles": roles, "settings": { "authorMayDecide": may } }), now());
            review::write_item(store.as_ref(), &link.key, &doc)?;
            if let Some(f) = file {
                let md = read_file_arg(&f)?;
                post(store.as_ref(), &link, &me, &[], review::rev_item(None, &md, &message))?;
            }
            println!("{}", link.to_string_full());
        }
        "show" => {
            let link = Link::parse(&a.pos()?)?;
            let json_out = a.flag("--json");
            let (_, items) = load(&link)?;
            let st = review::fold(&items)?;
            if json_out {
                println!("{}", serde_json::to_string_pretty(&st).unwrap());
            } else {
                print!("{}", show_text(&st));
            }
        }
        "export" => {
            let link = Link::parse(&a.pos()?)?;
            let (_, items) = load(&link)?;
            match a.opt("--rev") {
                Some(r) => print!("{}", review::revision_markdown(&items, &resolve_id(&items, &r)?).ok_or("not a revision")?),
                None => print!("{}", review::fold(&items)?["markdown"].as_str().unwrap_or("")),
            }
        }
        "diff" => {
            let link = Link::parse(&a.pos()?)?;
            let (_, items) = load(&link)?;
            let from = review::revision_markdown(&items, &resolve_id(&items, &a.need("--from")?)?).ok_or("--from is not a revision")?;
            let to = match a.opt("--to") {
                Some(t) => review::revision_markdown(&items, &resolve_id(&items, &t)?).ok_or("--to is not a revision")?,
                None => review::fold(&items)?["markdown"].as_str().unwrap_or("").to_string(),
            };
            print!("{}", line_diff(&from, &to));
        }
        "revise" => {
            let me = identity()?;
            let link = Link::parse(&a.pos()?)?;
            let md = read_file_arg(&a.need("--file")?)?;
            let message = a.need("--message")?;
            let (store, items) = load(&link)?;
            let st = review::fold(&items)?;
            let parent = st["head"]["id"].as_str().map(str::to_string);
            let id = post(store.as_ref(), &link, &me, &items, review::rev_item(parent.as_deref(), &md, &message))?;
            println!("{id}");
        }
        "comment" | "suggest" => {
            let me = identity()?;
            let link = Link::parse(&a.pos()?)?;
            let (store, items) = load(&link)?;
            let st = review::fold(&items)?;
            let head = st["head"]["id"].clone();
            let md = st["markdown"].as_str().unwrap_or("");
            let item = if cmd == "comment" {
                let q = a.need("--quote")?;
                if review::find_quote(md, &q).is_none() {
                    return Err("the quote isn't in the newest revision exactly once; quote a few whole words from it".into());
                }
                json!({ "type": "comment", "anchor": { "quote": q, "rev": head }, "text": a.need("--text")? })
            } else {
                let f = a.need("--find")?;
                if md.matches(f.as_str()).count() != 1 {
                    return Err("--find must be text copied exactly from the newest revision, occurring once".into());
                }
                json!({ "type": "suggest", "anchor": { "rev": head }, "find": f, "replace": a.need("--replace")?, "why": a.need("--why")? })
            };
            println!("{}", post(store.as_ref(), &link, &me, &items, item)?);
        }
        "reply" => {
            let me = identity()?;
            let link = Link::parse(&a.pos()?)?;
            let (store, items) = load(&link)?;
            let to = resolve_id(&items, &a.need("--to")?)?;
            println!("{}", post(store.as_ref(), &link, &me, &items, json!({ "type": "reply", "to": to, "text": a.need("--text")? }))?);
        }
        "decide" => {
            let me = identity()?;
            let link = Link::parse(&a.pos()?)?;
            let (store, items) = load(&link)?;
            let to = resolve_id(&items, &a.need("--to")?)?;
            let verdict = ["accept", "decline", "resolve", "reopen"].iter().find(|v| a.flag(&format!("--{v}")))
                .map(|v| match *v { "accept" => "accepted", "decline" => "declined", "resolve" => "resolved", _ => "reopened" })
                .ok_or("one of --accept, --decline, --resolve, --reopen")?;
            let mut item = json!({ "type": "decide", "to": to, "verdict": verdict, "reason": a.opt("--reason").unwrap_or_default() });
            if let Some(r) = a.opt("--revision") {
                item["revision"] = json!(resolve_id(&items, &r)?);
            }
            let id = post(store.as_ref(), &link, &me, &items, item)?;
            let st = review::fold(&review::read_items(store.as_ref(), &link.key)?.0)?;
            if st["ignored"].as_array().is_some_and(|ig| ig.iter().any(|i| i["id"] == id)) {
                eprintln!("note: this decision does not count: your role may not decide in this document");
            }
            println!("{id}");
        }
        "apply" => {
            let me = identity()?;
            let link = Link::parse(&a.pos()?)?;
            let message = a.opt("--message");
            let (store, items) = load(&link)?;
            let st = review::fold(&items)?;
            let mut md = st["markdown"].as_str().unwrap_or("").to_string();
            let threads = st["threads"].as_array().cloned().unwrap_or_default();
            let mut applied = vec![];
            for short in a.need("--to")?.split(',') {
                let id = resolve_id(&items, short.trim())?;
                let t = threads.iter().find(|t| t["id"] == id.as_str()).ok_or(format!("{short}: not a suggestion"))?;
                if t["type"] != "suggest" {
                    return Err(format!("{short}: a comment, not a suggestion: edit the text and use revise"));
                }
                if t["status"] == "declined" {
                    return Err(format!("{short}: declined"));
                }
                md = review::apply_edit(&md, t["find"].as_str().unwrap_or(""), t["replace"].as_str().unwrap_or(""))
                    .ok_or(format!("{short}: its text isn't in the newest revision exactly once any more"))?;
                applied.push((id, t["status"] == "accepted"));
            }
            let msg = message.unwrap_or_else(|| format!("applied {} suggestion(s)", applied.len()));
            let rev = post(store.as_ref(), &link, &me, &items, review::rev_item(st["head"]["id"].as_str(), &md, &msg))?;
            let items2 = review::read_items(store.as_ref(), &link.key)?.0;
            for (id, already) in &applied {
                if !already {
                    post(store.as_ref(), &link, &me, &items2, json!({ "type": "decide", "to": id, "verdict": "accepted", "reason": "applied", "revision": rev }))?;
                }
            }
            let st2 = review::fold(&review::read_items(store.as_ref(), &link.key)?.0)?;
            if st2["ignored"].as_array().is_some_and(|ig| ig.iter().any(|i| i["id"] == rev.as_str())) {
                eprintln!("note: your role may not write revisions in this document; the revision is ignored");
            }
            let not_counted = st2["ignored"].as_array().map(|ig| ig.iter().filter(|i| i["type"] == "decide" && i["author"] == me_hex(&me)).count()).unwrap_or(0);
            if not_counted > 0 {
                eprintln!("note: the suggestions are applied in the revision, but your role may not mark them accepted; a person decides");
            }
            println!("{rev}");
        }
        "config" => {
            let me = identity()?;
            let link = Link::parse(&a.pos()?)?;
            let (store, items) = load(&link)?;
            let mut item = json!({ "type": "config" });
            let roles = a.many("--role");
            if !roles.is_empty() {
                let mut m = serde_json::Map::new();
                for r in roles {
                    let (k, v) = r.split_once('=').ok_or("--role KEY=ROLE")?;
                    if !v.is_empty() && !review::ROLES.contains(&v) {
                        return Err(format!("{v}: roles are owner, editor, author, reviewer (empty removes)"));
                    }
                    m.insert(k.to_string(), json!(v));
                }
                item["roles"] = Value::Object(m);
            }
            if let Some(v) = a.opt("--author-may-decide") {
                item["settings"] = json!({ "authorMayDecide": v == "on" || v == "true" || v == "yes" });
            }
            if item.as_object().unwrap().len() == 1 {
                return Err("nothing to change: --role KEY=ROLE or --author-may-decide on|off".into());
            }
            let id = post(store.as_ref(), &link, &me, &items, item)?;
            if review::fold(&items)?["owner"] != me_hex(&me).as_str() {
                eprintln!("note: only the document's owner can change its configuration; this has no effect");
            }
            println!("{id}");
        }
        other => return Err(format!("unknown command {other} (fvdoc help)")),
    }
    if !a.0.is_empty() {
        eprintln!("(ignored: {})", a.0.join(" "));
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("fvdoc: {e}");
        std::process::exit(1);
    }
}
