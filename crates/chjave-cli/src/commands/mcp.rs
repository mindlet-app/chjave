//! `chjave mcp`: Chjave as an MCP server, so that an assistant can work on
//! the store: find an entry, create one, change its fields, move it, copy
//! its password, sync.
//!
//! The Model Context Protocol is JSON-RPC 2.0, one message per line, on the
//! standard input and output (modelcontextprotocol.io, "stdio" transport).
//! The client starts `chjave mcp` and talks to it; nothing listens on the
//! network. The standard output carries the protocol and nothing else.
//!
//! The rule of this server: **a secret never goes to the assistant.**
//! Passwords and 2FA secrets are decrypted here, on the Mac, used here, and
//! never written in a reply. To use one, the assistant copies it to the
//! clipboard, where it is concealed and cleared as `chjave show -c` does. A
//! new password is generated here and only its length and strength are told.
//! Notes are returned only when asked for by name (`include_notes`), since
//! people keep recovery codes in them.
//!
//! Decrypting goes through `gpg-agent`, as everywhere in Chjave: when the
//! key is locked, its own dialog asks the person for the passphrase.

use std::io::{self, BufRead, Write};

use chjave_core::clock::now;
use chjave_core::dev::{Day, Expiry, is_variable_name};
use chjave_core::generate::{Recipe, generate};
use chjave_core::otp::Totp;
use chjave_core::search::search;
use chjave_core::secret::Secret;
use chjave_core::store::Entry;
use serde_json::{Map, Value, json};
use zeroize::Zeroizing;

use super::show;
use super::space::state;
use super::sync::{send_after_change, sync_all};
use crate::clipboard;
use crate::context::{Ctx, change_usage, load_usage};
use crate::errors::explain;
use crate::exit::{Exit, Failure, Outcome};

/// The protocol versions this server speaks, newest first. The client's
/// is taken when it is one of them, else the newest.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// What the assistant reads once, when it connects.
const INSTRUCTIONS: &str = "Chjave manages a `pass` password store: one GnuPG-encrypted file per entry, \
named like a path (`mindlet/github`), synced with Git. Secret values never leave this server: \
to use a password or a 2FA code, copy it to the clipboard with copy_to_clipboard; to give an \
entry a new password, use update_entry with new_password. Entry names, usernames, addresses, \
variable names and expiry dates are not secret. Notes may be: read them (include_notes) only \
when the person asks. Ask the person before deleting an entry.";

pub fn run(ctx: &Ctx) -> Outcome {
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(message) => handle(ctx, &message),
            Err(_) => Some(error_reply(Value::Null, -32700, "Parse error")),
        };
        if let Some(reply) = reply {
            let mut out = io::stdout().lock();
            // The client went away: nobody is left to answer.
            if writeln!(out, "{reply}").and_then(|()| out.flush()).is_err() {
                break;
            }
        }
    }
    Ok(Exit::Ok)
}

/// The reply to one message. None for a notification, which has no id.
fn handle(ctx: &Ctx, message: &Value) -> Option<Value> {
    let id = message.get("id").cloned();
    let method = message.get("method").and_then(Value::as_str).unwrap_or("");
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let id = id?;
    let result = match method {
        "initialize" => initialize(&params),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
            match call(ctx, name, &arguments) {
                Some(outcome) => tool_result(outcome),
                None => return Some(error_reply(id, -32602, &format!("Unknown tool: {name}"))),
            }
        }
        _ => {
            return Some(error_reply(
                id,
                -32601,
                &format!("Method not found: {method}"),
            ));
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn initialize(params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = asked
        .filter(|asked| VERSIONS.contains(asked))
        .unwrap_or(VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "chjave", "title": "Chjave", "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS,
    })
}

fn error_reply(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// A tool's answer: its data as JSON text and as structured content, or
/// the sentence that says what went wrong.
fn tool_result(outcome: Result<Value, String>) -> Value {
    match outcome {
        Ok(value) => json!({
            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&value).unwrap_or_default() }],
            "structuredContent": value,
            "isError": false,
        }),
        Err(text) => json!({
            "content": [{ "type": "text", "text": text }],
            "isError": true,
        }),
    }
}

// MARK: - The tools

fn tools() -> Value {
    let path = json!({ "type": "string", "description": "The entry, as a path in the store: mindlet/github" });
    json!([
        {
            "name": "list_entries",
            "title": "List entries",
            "description": "List the entries of the store, most used first. Nothing is decrypted. \
                With query, a fuzzy search on the names; with folder, only that folder.",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string", "description": "A few letters of the name" },
                "folder": { "type": "string", "description": "Only this folder: mindlet/dev" },
                "limit": { "type": "integer", "minimum": 1, "description": "At most this many (default 100)" },
            } },
            "annotations": { "readOnlyHint": true, "openWorldHint": false },
        },
        {
            "name": "get_entry",
            "title": "Read an entry",
            "description": "Decrypt an entry and give its username, address, variable, expiry, and \
                whether it has a password and a 2FA code. Never the password or the 2FA secret. \
                files are the names of the files kept with it; their content cannot be read here. \
                The notes only with include_notes, when the person asks: they may hold secrets.",
            "inputSchema": { "type": "object", "required": ["path"], "properties": {
                "path": path,
                "include_notes": { "type": "boolean", "description": "Also give the notes (default false)" },
            } },
            "annotations": { "readOnlyHint": true, "openWorldHint": false },
        },
        {
            "name": "create_entry",
            "title": "Create an entry",
            "description": "Create an entry with a password generated on this Mac (never returned). \
                The change is committed in the store and sent to its remote.",
            "inputSchema": { "type": "object", "required": ["path"], "properties": {
                "path": path,
                "username": { "type": "string" },
                "url": { "type": "string" },
                "notes": { "type": "string" },
                "env": { "type": "string", "description": "The variable a program reads it from: STRIPE_SECRET_KEY" },
                "expires": { "type": "string", "description": "The day it stops working: 2027-03-01" },
                "password_length": { "type": "integer", "minimum": 8, "maximum": 128, "description": "Default 24" },
                "symbols": { "type": "boolean", "description": "Symbols in the password (default true)" },
            } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false },
        },
        {
            "name": "update_entry",
            "title": "Change an entry",
            "description": "Change the fields of an entry. Each field given replaces the old one; an \
                empty string removes it. append_notes adds lines under the notes without reading \
                them back. new_password generates a new password here (never returned). The \
                change is committed and sent.",
            "inputSchema": { "type": "object", "required": ["path"], "properties": {
                "path": path,
                "username": { "type": "string" },
                "url": { "type": "string" },
                "env": { "type": "string" },
                "expires": { "type": "string" },
                "append_notes": { "type": "string", "description": "Lines to add at the end of the notes" },
                "new_password": { "type": "boolean", "description": "Replace the password with a new one" },
                "password_length": { "type": "integer", "minimum": 8, "maximum": 128, "description": "For new_password, default 24" },
            } },
            "annotations": { "readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": false },
        },
        {
            "name": "move_entry",
            "title": "Rename or move an entry",
            "description": "Give an entry another name or folder, as `pass mv`. Committed and sent.",
            "inputSchema": { "type": "object", "required": ["from", "to"], "properties": {
                "from": path,
                "to": { "type": "string", "description": "The new path: perso/github" },
            } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
        },
        {
            "name": "delete_entry",
            "title": "Delete an entry",
            "description": "Delete an entry. It stays in the Git history of the store. Ask the person first.",
            "inputSchema": { "type": "object", "required": ["path"], "properties": { "path": path } },
            "annotations": { "readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": false },
        },
        {
            "name": "copy_to_clipboard",
            "title": "Copy to the clipboard",
            "description": "Copy the password, the current 2FA code, the username or the address of \
                an entry to the clipboard of this Mac, hidden from clipboard managers and cleared \
                after 45 seconds. The value is not returned.",
            "inputSchema": { "type": "object", "required": ["path"], "properties": {
                "path": path,
                "field": { "type": "string", "enum": ["password", "otp", "username", "url"], "description": "Default password" },
            } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
        },
        {
            "name": "dev_secrets",
            "title": "Secrets for developers",
            "description": "The entries with a variable or an expiry, soonest to expire first, with \
                the days left. From what Chjave remembers; nothing is decrypted.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": { "readOnlyHint": true, "openWorldHint": false },
        },
        {
            "name": "status",
            "title": "State of the store",
            "description": "Where the store is, how many entries, its shared folders (spaces), and the sync of each with its remote.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": { "readOnlyHint": true, "openWorldHint": false },
        },
        {
            "name": "sync",
            "title": "Sync",
            "description": "Receive the changes of the remote, then send the ones made here.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": true },
        },
    ])
}

/// Runs a tool. None when there is no tool of that name.
fn call(ctx: &Ctx, name: &str, args: &Value) -> Option<Result<Value, String>> {
    let verb = match name {
        "get_entry" | "copy_to_clipboard" => "show",
        "create_entry" => "add",
        "sync" => "sync",
        _ => "status",
    };
    let outcome = match name {
        "list_entries" => list_entries(ctx, args),
        "get_entry" => get_entry(ctx, args),
        "create_entry" => create_entry(ctx, args),
        "update_entry" => update_entry(ctx, args),
        "move_entry" => move_entry(ctx, args),
        "delete_entry" => delete_entry(ctx, args),
        "copy_to_clipboard" => copy_to_clipboard(ctx, args),
        "dev_secrets" => dev_secrets(),
        "status" => status(ctx),
        "sync" => sync(ctx),
        _ => return None,
    };
    Some(outcome.map_err(|failure| {
        match failure {
            Problem::Said(text) => text,
            Problem::Failed(failure) => explain(ctx, verb, &failure)
                .iter()
                // The terminal's ✗ means nothing here.
                .map(|line| {
                    line.plain()
                        .trim_start_matches(['✗', ' '])
                        .trim_end()
                        .to_string()
                })
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }))
}

/// Why a tool did not do its job: a sentence of ours, or a failure of the
/// core, said as the command line says it.
enum Problem {
    Said(String),
    Failed(Failure),
}

impl<E: Into<Failure>> From<E> for Problem {
    fn from(error: E) -> Self {
        Problem::Failed(error.into())
    }
}

type Answer = Result<Value, Problem>;

fn list_entries(ctx: &Ctx, args: &Value) -> Answer {
    let store = ctx.store()?;
    let usage = load_usage();
    let mut entries = store.entries()?;
    if let Some(folder) = text(args, "folder") {
        let folder = folder.trim_matches('/').to_string();
        entries.retain(|entry| {
            entry.folder == folder || entry.folder.starts_with(&format!("{folder}/"))
        });
    }
    let entries: Vec<Entry> = match text(args, "query").filter(|query| !query.trim().is_empty()) {
        Some(query) => search(&entries, &query)
            .into_iter()
            .map(|hit| hit.entry)
            .collect(),
        None => {
            usage.sort(&mut entries, now());
            entries
        }
    };
    let total = entries.len();
    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(100) as usize;
    let list: Vec<Value> = entries
        .iter()
        .take(limit)
        .map(|entry| {
            let mut item = Map::new();
            item.insert("path".into(), json!(entry.path));
            if let Some(record) = usage.record(&entry.path) {
                if let Some(has_otp) = record.has_otp {
                    item.insert("has_otp".into(), json!(has_otp));
                }
                if let Some(env) = &record.env {
                    item.insert("env".into(), json!(env));
                }
                if let Some(expires) = &record.expires {
                    item.insert("expires".into(), json!(expires));
                }
                if record.last_used > 0 {
                    item.insert("last_used".into(), json!(record.last_used));
                }
            }
            Value::Object(item)
        })
        .collect();
    Ok(json!({ "total": total, "entries": list }))
}

fn get_entry(ctx: &Ctx, args: &Value) -> Answer {
    let path = required(args, "path")?;
    let store = ctx.store()?;
    let secret = store.read(&path)?;
    ctx.remember(&path, &secret, false);
    let mut answer = json!({
        "path": path,
        "username": secret.username,
        "url": secret.url,
        "env": secret.env,
        "expires": secret.expires,
        "has_password": !secret.password.is_empty(),
        "has_otp": secret.otp_uri.is_some(),
        "notes_lines": secret.notes.lines().count(),
        // What is in a file never goes through here.
        "files": show::file_names(&store, &path),
    });
    if args.get("include_notes").and_then(Value::as_bool) == Some(true) {
        answer["notes"] = json!(secret.notes);
    }
    Ok(answer)
}

fn create_entry(ctx: &Ctx, args: &Value) -> Answer {
    let path = required(args, "path")?;
    let (env, expires) = dev_fields(args)?;
    let generated = generate(&recipe(args));
    let secret = Secret {
        password: generated.password.clone(),
        username: nonempty(text(args, "username")),
        url: nonempty(text(args, "url")),
        otp_uri: None,
        env: env.flatten(),
        expires: expires.flatten(),
        notes: text(args, "notes").unwrap_or_default(),
    };
    let store = ctx.store()?;
    store.add(&path, &secret)?;
    ctx.remember(&path, &secret, false);
    let sent = send_after_change(ctx, &store).sent;
    Ok(json!({
        "path": path,
        "created": true,
        "password_length": generated.password.chars().count(),
        "password_strength_bits": generated.entropy_bits.round(),
        "sent": sent,
    }))
}

fn update_entry(ctx: &Ctx, args: &Value) -> Answer {
    let path = required(args, "path")?;
    let (env, expires) = dev_fields(args)?;
    let store = ctx.store()?;
    let old = store.read(&path)?;
    let mut new = old.clone();
    if let Some(username) = text(args, "username") {
        new.username = nonempty(Some(username));
    }
    if let Some(url) = text(args, "url") {
        new.url = nonempty(Some(url));
    }
    if let Some(env) = env {
        new.env = env;
    }
    if let Some(expires) = expires {
        new.expires = expires;
    }
    if let Some(lines) = text(args, "append_notes").filter(|lines| !lines.trim().is_empty()) {
        if !new.notes.is_empty() && !new.notes.ends_with('\n') {
            new.notes.push('\n');
        }
        new.notes.push_str(lines.trim_end_matches('\n'));
    }
    if args.get("new_password").and_then(Value::as_bool) == Some(true) {
        new.password = generate(&recipe(args)).password;
    }
    let changed = new.changed_fields(&old);
    if changed.is_empty() {
        return Ok(json!({ "path": path, "changed": [], "sent": false }));
    }
    store.update(&path, &new, &changed)?;
    ctx.remember(&path, &new, false);
    let sent = send_after_change(ctx, &store).sent;
    Ok(json!({ "path": path, "changed": changed, "sent": sent }))
}

fn move_entry(ctx: &Ctx, args: &Value) -> Answer {
    let from = required(args, "from")?;
    let to = required(args, "to")?;
    let store = ctx.store()?;
    store.rename(&from, &to)?;
    change_usage(|usage| usage.rename(&from, &to));
    let sent = send_after_change(ctx, &store).sent;
    Ok(json!({ "from": from, "to": to, "sent": sent }))
}

fn delete_entry(ctx: &Ctx, args: &Value) -> Answer {
    let path = required(args, "path")?;
    let store = ctx.store()?;
    store.remove(&path)?;
    change_usage(|usage| usage.forget(&path));
    let sent = send_after_change(ctx, &store).sent;
    Ok(json!({ "path": path, "deleted": true, "sent": sent }))
}

fn copy_to_clipboard(ctx: &Ctx, args: &Value) -> Answer {
    let path = required(args, "path")?;
    let field = text(args, "field").unwrap_or_else(|| "password".into());
    let store = ctx.store()?;
    let secret = store.read(&path)?;
    let value = Zeroizing::new(match field.as_str() {
        "password" if !secret.password.is_empty() => secret.password.clone(),
        "otp" => match &secret.otp_uri {
            Some(uri) => Totp::from_uri(uri)?.code_at(now()).code,
            None => return Err(Problem::Failed(Failure::NoOtp { path })),
        },
        "username" => secret.username.clone().unwrap_or_default(),
        "url" => secret.url.clone().unwrap_or_default(),
        "password" => String::new(),
        other => return Err(Problem::Said(format!("Unknown field: {other}"))),
    });
    if value.is_empty() {
        return Err(Problem::Said(format!("{path} has no {field}.")));
    }
    let seconds = clipboard::copy_secret(&value).map_err(|error| {
        Problem::Failed(Failure::with_detail(
            ctx.m.clipboard_failed(),
            error.to_string(),
        ))
    })?;
    ctx.remember(&path, &secret, true);
    Ok(json!({ "path": path, "field": field, "copied": true, "cleared_after_seconds": seconds }))
}

fn dev_secrets() -> Answer {
    let usage = load_usage();
    let today = Day::from_unix(now());
    let mut list: Vec<(i64, Value)> = usage
        .dev_secrets()
        .map(|(path, record)| {
            let expiry = record.expires.as_deref().and_then(|expires| Expiry::of(expires, today));
            let (state, days_left) = match expiry {
                Some(Expiry::Expired { days }) => ("expired", -days),
                Some(Expiry::Soon { days }) => ("soon", days),
                Some(Expiry::Later { days }) => ("later", days),
                None => ("no_expiry", i64::MAX),
            };
            let mut item = json!({ "path": path, "env": record.env, "expires": record.expires, "state": state });
            if days_left != i64::MAX {
                item["days_left"] = json!(days_left);
            }
            (days_left, item)
        })
        .collect();
    list.sort_by_key(|(days_left, _)| *days_left);
    Ok(json!({ "secrets": list.into_iter().map(|(_, item)| item).collect::<Vec<_>>() }))
}

fn status(ctx: &Ctx) -> Answer {
    let store = ctx.store()?;
    let entries = store.entries()?.len();
    let mut answer = json!({ "store": store.root().display().to_string(), "entries": entries });
    if let Ok(status) = store
        .repository()
        .and_then(|repository| repository.status())
    {
        answer["sync"] = json!({
            "remote": status.remote_url,
            "branch": status.branch,
            "ahead": status.ahead,
            "behind": status.behind,
            "uncommitted": status.uncommitted,
            "last_sync": status.last_sync,
        });
    }
    // Shared folders, each with a repository of its own.
    let spaces: Vec<Value> = state::all(&store)
        .unwrap_or_default()
        .iter()
        .skip(1)
        .map(|space| {
            json!({
                "folder": space.folder,
                "entries": space.entries,
                "remote": space.sync.remote_url,
                "ahead": space.sync.ahead,
                "behind": space.sync.behind,
                "last_sync": space.sync.last_sync,
            })
        })
        .collect();
    if !spaces.is_empty() {
        answer["spaces"] = json!(spaces);
    }
    Ok(answer)
}

fn sync(ctx: &Ctx) -> Answer {
    let store = ctx.store()?;
    let report = sync_all(&store)?;
    Ok(json!({ "received": report.received.len(), "sent": report.sent.len() }))
}

// MARK: - Arguments

fn text(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(Value::as_str).map(str::to_string)
}

fn required(args: &Value, key: &str) -> Result<String, Problem> {
    text(args, key)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| Problem::Said(format!("{key} is required.")))
}

/// An empty or blank value removes the field.
fn nonempty(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// `env` and `expires` as given: None when absent, Some(None) to remove.
#[allow(clippy::type_complexity)]
fn dev_fields(args: &Value) -> Result<(Option<Option<String>>, Option<Option<String>>), Problem> {
    let env = text(args, "env").map(|env| nonempty(Some(env.to_uppercase())));
    if let Some(Some(name)) = &env
        && !is_variable_name(name)
    {
        return Err(Problem::Said(format!(
            "{name} is not a variable name: letters, digits and _."
        )));
    }
    let expires = text(args, "expires").map(|day| nonempty(Some(day)));
    if let Some(Some(day)) = &expires
        && Day::parse(day).is_none()
    {
        return Err(Problem::Said(format!(
            "{day} is not a day: write it 2027-03-01."
        )));
    }
    Ok((env, expires))
}

fn recipe(args: &Value) -> Recipe {
    let length = args
        .get("password_length")
        .and_then(Value::as_u64)
        .map_or(24, |length| length.clamp(8, 128) as u32);
    Recipe::Random {
        length,
        digits: true,
        symbols: args.get("symbols").and_then(Value::as_bool) != Some(false),
        avoid_lookalikes: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_the_version_the_client_asks_when_it_knows_it() {
        assert_eq!(
            initialize(&json!({ "protocolVersion": "2025-06-18" }))["protocolVersion"],
            "2025-06-18"
        );
        assert_eq!(
            initialize(&json!({ "protocolVersion": "1999-01-01" }))["protocolVersion"],
            VERSIONS[0]
        );
    }

    #[test]
    fn every_tool_has_a_schema_and_says_if_it_only_reads() {
        for tool in tools().as_array().unwrap() {
            assert_eq!(tool["inputSchema"]["type"], "object", "{}", tool["name"]);
            assert!(
                tool["annotations"]["readOnlyHint"].is_boolean(),
                "{}",
                tool["name"]
            );
            assert!(!tool["description"].as_str().unwrap().is_empty());
        }
    }

    #[test]
    fn dev_fields_are_checked_and_an_empty_one_removes() {
        let Ok((env, expires)) = dev_fields(&json!({ "env": "stripe_key", "expires": "" })) else {
            panic!("refused a good variable");
        };
        assert_eq!(env, Some(Some("STRIPE_KEY".into())));
        assert_eq!(expires, Some(None));
        assert!(dev_fields(&json!({ "env": "1 bad" })).is_err());
        assert!(dev_fields(&json!({ "expires": "demain" })).is_err());
    }
}
