//! `~/.sourclient/state.json` - the shell is the ONLY process that holds or writes it. A change is written
//! to disk at once.
//!
//! The on-disk format existing installs already use, so an older launcher reads it unchanged.
//! Written as `state.json.tmp` then renamed over.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Patch {
    pub path: Vec<String>,
    pub value: Value,
    /// `Set`: `value` replaces whatever is at `path`. `UpsertAccount`: `value` is ONE account (the stored
    /// shape, tokens DPAPI-protected) that replaces the entry with its id in `accounts` - see `upsert_account`.
    pub op: Op,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Set,
    UpsertAccount,
    /// `value` is the account id to forget (accounts.rs `account.remove`); see `remove_account`.
    RemoveAccount,
    /// A sign-in's account (signflow.rs): any entry with its uuid goes, it is appended and made active.
    AddAccount,
}

struct Inner {
    file: PathBuf,
    current: Value,
}

pub struct StateHub {
    inner: Mutex<Inner>,
}

impl StateHub {
    /// `home` is the user's home folder; the file is `<home>\.sourclient\state.json`.
    pub fn open(home: &Path) -> StateHub {
        let file = home.join(".sourclient").join("state.json");
        // Created and migrated here (statestore.rs). Not in unit tests: they hand-build fragments of state
        // to test the patch rules on.
        let current = if !cfg!(test) {
            crate::statestore::load(&file, home)
        } else {
            std::fs::read_to_string(&file)
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or(Value::Null)
        };
        StateHub { inner: Mutex::new(Inner { file, current }) }
    }

    /// Read one value (`["settings", "firstRunStep"]`). `None` when absent.
    pub fn get(&self, path: &[&str]) -> Option<Value> {
        let inner = self.inner.lock().unwrap();
        let mut node = &inner.current;
        for key in path {
            node = node.get(*key)?;
        }
        Some(node.clone())
    }

    /// A Rust change: written to disk now (the callers are the "must have landed before the
    /// launcher closes" writes), and returned as the patch it was.
    pub fn set(&self, path: &[&str], value: Value) -> std::io::Result<Patch> {
        let mut inner = self.inner.lock().unwrap();
        if !inner.current.is_object() {
            // No state yet means it was never loaded/seeded; writing a fragment would leave a file that
            // resets to defaults. Refuse rather than corrupt.
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "state.json not loaded yet"));
        }
        let path: Vec<String> = path.iter().map(|s| s.to_string()).collect();
        set_path(&mut inner.current, &path, value.clone());
        let text = serde_json::to_string(&inner.current).map_err(std::io::Error::other)?;
        write_atomic(&inner.file, &text)?;
        Ok(Patch { path, value, op: Op::Set })
    }

    /// A refreshed account, persisted as soon as it is received (session.rs): refresh tokens
    /// ROTATE, so one lost between Microsoft's answer and the disk is a signed-out player.
    ///
    /// Narrow on purpose - one account, by id - because a whole-`accounts` patch applied over a newer save
    /// would drop an account just added, or bring back one just removed. So:
    /// the entry with this id is replaced and moved to the end; an id
    /// that is not there is NOT added (removed meanwhile - never resurrect it); and an entry whose token
    /// expires LATER than this one's is kept (a late or replayed patch never rolls a token back).
    /// Ok(None) = nothing to change.
    pub fn upsert_account(&self, account: Value) -> std::io::Result<Option<Patch>> {
        self.account_patch(Op::UpsertAccount, account)
    }

    /// Forget one account, tokens included. Narrow for the same reason as `upsert_account`: applied over a
    /// newer save, it removes this one id and keeps anything signed in meanwhile.
    /// Ok(None) = no such account.
    pub fn add_account(&self, account: Value) -> std::io::Result<Option<Patch>> {
        self.account_patch(Op::AddAccount, account)
    }

    pub fn remove_account(&self, id: &str) -> std::io::Result<Option<Patch>> {
        self.account_patch(Op::RemoveAccount, Value::from(id))
    }

    fn account_patch(&self, op: Op, value: Value) -> std::io::Result<Option<Patch>> {
        let mut inner = self.inner.lock().unwrap();
        if !inner.current.is_object() {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "state.json not loaded yet"));
        }
        let path = vec!["accounts".to_string()];
        let patch = Patch { path, value, op };
        if !apply(&mut inner.current, &patch) {
            return Ok(None);
        }
        let text = serde_json::to_string(&inner.current).map_err(std::io::Error::other)?;
        write_atomic(&inner.file, &text)?;
        Ok(Some(patch))
    }
}

/// One patch onto a state value; false when it changed nothing (an upsert for an absent id, or one older
/// than what is there).
fn apply(root: &mut Value, patch: &Patch) -> bool {
    match patch.op {
        Op::Set => {
            set_path(root, &patch.path, patch.value.clone());
            true
        }
        Op::UpsertAccount => upsert_account_in(root, &patch.value),
        Op::RemoveAccount => remove_account_in(root, patch.value.as_str().unwrap_or("")),
        Op::AddAccount => add_account_in(root, &patch.value),
    }
}

/// The sign-in's save: replace by UUID, not by id - signing in again as someone
/// already on the list updates that entry rather than adding a second row - then make it the active account.
fn add_account_in(root: &mut Value, account: &Value) -> bool {
    let id = account["id"].as_str().unwrap_or("");
    if id.is_empty() || !root.is_object() {
        return false;
    }
    if !root["accounts"].is_array() {
        root["accounts"] = Value::Array(Vec::new());
    }
    let uuid = account["uuid"].as_str().unwrap_or("");
    let list = root["accounts"].as_array_mut().unwrap();
    list.retain(|a| {
        let theirs = a["uuid"].as_str().unwrap_or("");
        theirs.trim().is_empty() || theirs != uuid
    });
    list.push(account.clone());
    root["activeAccountId"] = Value::from(id);
    true
}

/// `account.remove`: drop the entry, and hand the active slot on to the first account left (null
/// when none is - the sign-in gate takes over) rather than leave it pointing at nothing.
fn remove_account_in(root: &mut Value, id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    let Some(list) = root.get_mut("accounts").and_then(Value::as_array_mut) else {
        return false;
    };
    let before = list.len();
    list.retain(|a| a["id"].as_str() != Some(id));
    if list.len() == before {
        return false;
    }
    let next = list.first().map(|a| a["id"].clone()).unwrap_or(Value::Null);
    if root["activeAccountId"].as_str() == Some(id) {
        root["activeAccountId"] = next;
    }
    true
}

fn upsert_account_in(root: &mut Value, account: &Value) -> bool {
    let id = account["id"].as_str().unwrap_or("");
    let Some(list) = root.get_mut("accounts").and_then(Value::as_array_mut) else {
        return false;
    };
    if id.is_empty() {
        return false;
    }
    let Some(at) = list.iter().position(|a| a["id"].as_str() == Some(id)) else {
        return false;
    };
    let expiry = |a: &Value| a["accessTokenExpiresAt"].as_i64().unwrap_or(0);
    if expiry(&list[at]) > expiry(account) {
        return false;
    }
    list.remove(at);
    list.push(account.clone());
    true
}

fn set_path(root: &mut Value, path: &[String], value: Value) {
    set_from(root, path, 0, value);
}

fn set_from(node: &mut Value, path: &[String], i: usize, value: Value) {
    let Some(key) = path.get(i) else {
        *node = value;
        return;
    };
    // A list is stepped into by index (["profiles", "0", "lastPlayedAt"]). Treating it as a map here once
    // replaced the whole profile list with {"0": {...}}, and the next load reset the state to defaults.
    if let Value::Array(list) = node {
        match key.parse::<usize>().ok().filter(|n| *n < list.len()) {
            Some(item) => set_from(&mut list[item], path, i + 1, value),
            None => crate::slog!("[state] change at {} skipped: no item {key} in that list", path.join("/")),
        }
        return;
    }
    if !node.is_object() {
        *node = Value::Object(Default::default());
    }
    let child = node.as_object_mut().unwrap().entry(key.clone()).or_insert_with(|| Value::Object(Default::default()));
    if i == path.len() - 1 {
        *child = value;
    } else {
        set_from(child, path, i + 1, value);
    }
}

pub(crate) fn write_atomic(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = file.with_file_name("state.json.tmp");
    std::fs::write(&temp, text)?;
    // std::fs::rename is MoveFileExW(MOVEFILE_REPLACE_EXISTING) on Windows: an all-or-nothing swap.
    std::fs::rename(&temp, file)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_change_inside_a_list_steps_into_it_and_never_replaces_the_list() {
        let mut root = serde_json::json!({ "profiles": [{ "id": "a", "lastPlayedAt": 0 }, { "id": "b" }] });
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        super::set_path(&mut root, &path(&["profiles", "1", "lastPlayedAt"]), serde_json::json!(5));
        assert_eq!(root["profiles"][1]["lastPlayedAt"], 5);
        assert_eq!(root["profiles"][0]["id"], "a");
        super::set_path(&mut root, &path(&["profiles", "7", "lastPlayedAt"]), serde_json::json!(5));
        super::set_path(&mut root, &path(&["profiles", "x"]), serde_json::json!(5));
        assert_eq!(root["profiles"].as_array().unwrap().len(), 2, "a bad index changes nothing");
    }

    use super::*;
    use serde_json::json;

    fn hub(dir: &Path, initial: &str) -> StateHub {
        std::fs::create_dir_all(dir.join(".sourclient")).unwrap();
        std::fs::write(dir.join(".sourclient").join("state.json"), initial).unwrap();
        StateHub::open(dir)
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sc-rs-state-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn acct(id: &str, exp: i64) -> Value {
        json!({ "id": id, "displayName": id, "accessToken": format!("at-{id}-{exp}"), "accessTokenExpiresAt": exp })
    }

    #[test]
    fn a_refreshed_account_replaces_its_entry_and_moves_to_the_end() {
        let dir = scratch("upsert");
        let start = json!({ "activeAccountId": "a", "accounts": [acct("a", 1), acct("b", 1)] });
        let hub = hub(&dir, &start.to_string());
        let p = hub.upsert_account(acct("a", 5)).unwrap().unwrap();
        assert_eq!(p.op, Op::UpsertAccount);
        let on_disk: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(".sourclient/state.json")).unwrap()).unwrap();
        assert_eq!(on_disk["accounts"], json!([acct("b", 1), acct("a", 5)]));
        assert_eq!(on_disk["activeAccountId"], "a");
        // An absent id is never added; an older token never replaces a newer one.
        assert!(hub.upsert_account(acct("gone", 9)).unwrap().is_none());
        assert!(hub.upsert_account(acct("a", 4)).unwrap().is_none());
        assert_eq!(hub.get(&["accounts"]).unwrap().as_array().unwrap().len(), 2);
    }

    #[test]
    fn removing_an_account_hands_the_active_slot_on() {
        let dir = scratch("remove");
        let hub = hub(&dir, &json!({ "activeAccountId": "a", "accounts": [acct("a", 1), acct("b", 1)] }).to_string());
        let p = hub.remove_account("a").unwrap().unwrap();
        assert_eq!(p.op, Op::RemoveAccount);
        assert_eq!(hub.get(&["activeAccountId"]), Some(json!("b")));
        assert!(hub.remove_account("a").unwrap().is_none(), "already gone");
        hub.add_account(acct("c", 1)).unwrap().unwrap();
        hub.set(&["activeAccountId"], json!("b")).unwrap();
        let on_disk: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(".sourclient/state.json")).unwrap()).unwrap();
        assert_eq!(on_disk["accounts"], json!([acct("b", 1), acct("c", 1)]));
        assert_eq!(on_disk["activeAccountId"], "b");
        // The last one out leaves the slot null.
        hub.remove_account("b").unwrap().unwrap();
        hub.remove_account("c").unwrap().unwrap();
        assert_eq!(hub.get(&["activeAccountId"]), Some(Value::Null));
    }

    #[test]
    fn removing_someone_else_leaves_the_active_slot_alone() {
        let dir = scratch("remove-other");
        let hub = hub(&dir, &json!({ "activeAccountId": "b", "accounts": [acct("a", 1), acct("b", 1)] }).to_string());
        hub.remove_account("a").unwrap().unwrap();
        assert_eq!(hub.get(&["activeAccountId"]), Some(json!("b")));
    }

    #[test]
    fn key_order_survives_a_patch() {
        let dir = scratch("order");
        let h = hub(&dir, r#"{"settings":{"b":1,"a":2},"accounts":[]}"#);
        h.set(&["settings", "a"], json!(5)).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join(".sourclient/state.json")).unwrap(),
            r#"{"settings":{"b":1,"a":5},"accounts":[]}"#
        );
    }

    #[test]
    fn refuses_to_write_before_any_state_exists() {
        let dir = scratch("empty");
        let h = StateHub::open(&dir);
        assert!(h.set(&["settings", "a"], json!(1)).is_err());
        assert!(!dir.join(".sourclient/state.json").exists());
    }
}
