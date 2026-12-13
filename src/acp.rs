use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AcpAgentProfile {
    pub id: String,
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub builtin: bool,
}

impl AcpAgentProfile {
    pub fn default_presets() -> Vec<Self> {
        vec![
            Self {
                id: "gemini-acp".to_string(),
                name: "Gemini CLI (ACP)".to_string(),
                command: "gemini".to_string(),
                args: vec!["--experimental-acp".to_string()],
                builtin: true,
            },
            Self {
                id: "claude-acp".to_string(),
                name: "Claude Code (ACP)".to_string(),
                command: "npx".to_string(),
                args: vec!["-y".to_string(), "@zed-industries/claude-code-acp".to_string()],
                builtin: true,
            },
            Self {
                id: "vibe-acp".to_string(),
                name: "Mistral Vibe (ACP)".to_string(),
                command: "vibe".to_string(),
                args: vec!["--acp".to_string()],
                builtin: true,
            },
            Self {
                id: "codex-acp".to_string(),
                name: "Codex CLI (ACP)".to_string(),
                command: "npx".to_string(),
                args: vec!["-y".to_string(), "@zed-industries/codex-acp".to_string()],
                builtin: true,
            },
        ]
    }
}

fn config_file_path() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"));

    base.map(|b| b.join("diskk").join("agents.json"))
}

pub fn load_agent_profiles() -> Vec<AcpAgentProfile> {
    if let Some(path) = config_file_path() {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(list) = serde_json::from_str::<Vec<AcpAgentProfile>>(&raw) {
                if !list.is_empty() {
                    return list;
                }
            }
        }
    }
    AcpAgentProfile::default_presets()
}

pub fn save_agent_profiles(profiles: &[AcpAgentProfile]) {
    if let Some(path) = config_file_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json_str) = serde_json::to_string_pretty(profiles) {
            let _ = std::fs::write(&path, json_str);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcpSelectOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcpConfigPicker {
    pub config_id: String,
    /// True if using legacy `session/set_model`, false if using standard `session/set_config_option`.
    pub is_legacy_model: bool,
    pub current_value: String,
    pub options: Vec<AcpSelectOption>,
}

impl AcpConfigPicker {
    pub fn current_label(&self) -> &str {
        self.options
            .iter()
            .find(|o| o.value == self.current_value)
            .map(|o| o.label.as_str())
            .unwrap_or_else(|| {
                if self.current_value.is_empty() {
                    "Default"
                } else {
                    self.current_value.as_str()
                }
            })
    }
}

#[derive(Debug, Clone)]
pub enum AcpEvent {
    Status(String),
    #[allow(dead_code)]
    Connected { session_id: String },
    ConfigUpdated {
        model: Option<AcpConfigPicker>,
        thinking: Option<AcpConfigPicker>,
    },
    ThoughtChunk(String),
    TextChunk(String),
    TurnFinished,
    Error(String),
    Disconnected,
}

pub struct AcpConnection {
    child: Mutex<Option<Child>>,
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    events: Arc<Mutex<Vec<AcpEvent>>>,
    session_id: Arc<Mutex<Option<String>>>,
    next_id: AtomicU64,
    active_prompt_id: Arc<AtomicU64>,
    alive: Arc<AtomicBool>,
}

impl AcpConnection {
    /// Spawns an ACP agent process over stdio and runs the JSON-RPC 2.0 `initialize` + `session/new` handshake.
    pub fn spawn(profile: &AcpAgentProfile, cwd: PathBuf) -> Result<Arc<Self>, String> {
        let mut cmd = Command::new(&profile.command);
        cmd.args(&profile.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(first_err) => {
                // On Windows, npm/global CLIs (gemini, npx, vibe) are often `.cmd` shims
                // that CreateProcess won't resolve directly without `cmd /C`.
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                    let mut fallback = Command::new("cmd");
                    fallback
                        .arg("/C")
                        .arg(&profile.command)
                        .args(&profile.args)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .creation_flags(CREATE_NO_WINDOW);
                    fallback.spawn().map_err(|_| {
                        format!(
                            "Failed to launch '{}' ({}): {}. Make sure it is installed and in PATH.",
                            profile.name, profile.command, first_err
                        )
                    })?
                }
                #[cfg(not(windows))]
                {
                    return Err(format!(
                        "Failed to launch '{}' ({}): {}. Make sure it is installed and in PATH.",
                        profile.name, profile.command, first_err
                    ));
                }
            }
        };

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Failed to open agent stdin".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Failed to open agent stdout".to_string())?;
        let stderr = child.stderr.take();

        let conn = Arc::new(Self {
            child: Mutex::new(Some(child)),
            stdin: Arc::new(Mutex::new(Some(stdin))),
            events: Arc::new(Mutex::new(Vec::new())),
            session_id: Arc::new(Mutex::new(None)),
            next_id: AtomicU64::new(1),
            active_prompt_id: Arc::new(AtomicU64::new(0)),
            alive: Arc::new(AtomicBool::new(true)),
        });

        conn.push_event(AcpEvent::Status(format!(
            "Connecting to {}…",
            profile.name
        )));

        // Background stderr drain so the agent never blocks on stderr pipe buffer
        if let Some(err_stream) = stderr {
            let events_err = Arc::clone(&conn.events);
            let alive_err = Arc::clone(&conn.alive);
            std::thread::spawn(move || {
                let reader = BufReader::new(err_stream);
                for line in reader.lines().map_while(Result::ok) {
                    if !alive_err.load(Ordering::Relaxed) {
                        break;
                    }
                    let trimmed = line.trim();
                    if trimmed.contains("Error") || trimmed.contains("error:") {
                        if let Ok(mut evs) = events_err.lock() {
                            evs.push(AcpEvent::Status(trimmed.chars().take(120).collect()));
                        }
                    }
                }
            });
        }

        // Background stdout NDJSON reader thread
        let conn_reader = Arc::clone(&conn);
        let cwd_str = cwd.to_string_lossy().into_owned();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            let mut new_sess_id: u64 = 0;

            // Step 1: Send ACP `initialize`
            let init_id = match conn_reader.send_request(
                "initialize",
                json!({
                    "protocolVersion": 1,
                    "clientInfo": {
                        "name": "Diskk",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "clientCapabilities": {
                        "fs": {
                            "readTextFile": false,
                            "writeTextFile": false
                        },
                        "terminal": false
                    }
                }),
            ) {
                Ok(id) => id,
                Err(_) => {
                    conn_reader
                        .push_event(AcpEvent::Error("Failed to send ACP initialize".to_string()));
                    conn_reader.alive.store(false, Ordering::Release);
                    return;
                }
            };

            for line in reader.lines() {
                if !conn_reader.alive.load(Ordering::Acquire) {
                    break;
                }
                let Ok(raw) = line else {
                    break;
                };
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    continue;
                }

                let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };

                // 1. Handle incoming JSON-RPC notifications (e.g. `session/update`)
                if let Some(method) = msg.get("method").and_then(Value::as_str) {
                    if method == "session/update" {
                        if let Some(params) = msg.get("params") {
                            let update = params.get("update").unwrap_or(params);
                            let kind = update
                                .get("sessionUpdate")
                                .or_else(|| update.get("type"))
                                .and_then(Value::as_str)
                                .unwrap_or("");
                            if kind == "config_option_update" {
                                let (model, thinking) = parse_session_configs(update);
                                if model.is_some() || thinking.is_some() {
                                    conn_reader.push_event(AcpEvent::ConfigUpdated {
                                        model,
                                        thinking,
                                    });
                                }
                            } else if kind == "agent_thought_chunk" {
                                if let Some(txt) = extract_raw_content_text(update) {
                                    if !txt.is_empty() {
                                        conn_reader.push_event(AcpEvent::ThoughtChunk(txt));
                                    }
                                }
                            } else if let Some(chunk) = extract_update_text(params) {
                                if !chunk.is_empty() {
                                    conn_reader.push_event(AcpEvent::TextChunk(chunk));
                                }
                            }
                        }
                    } else if method == "session/request_permission" {
                        // Safely deny destructive tool requests from disk-analysis chat so agent never hangs
                        if let Some(req_id) = msg.get("id") {
                            let _ = conn_reader.write_json(&json!({
                                "jsonrpc": "2.0",
                                "id": req_id,
                                "result": {
                                    "outcome": { "outcome": "cancelled" }
                                }
                            }));
                        }
                    } else if let Some(req_id) = msg.get("id") {
                        // Unknown server->client RPC: reply with method not found so agent doesn't stall
                        let _ = conn_reader.write_json(&json!({
                            "jsonrpc": "2.0",
                            "id": req_id,
                            "error": { "code": -32601, "message": "Method not supported by Diskk client" }
                        }));
                    }
                    continue;
                }

                // 2. Handle JSON-RPC responses matched by `id`
                let resp_id = msg.get("id").and_then(Value::as_u64).unwrap_or(0);
                if let Some(err) = msg.get("error") {
                    let full_err = format_acp_error(err);
                    conn_reader.push_event(AcpEvent::Error(full_err));
                    if resp_id == conn_reader.active_prompt_id.load(Ordering::Acquire) {
                        conn_reader.push_event(AcpEvent::TurnFinished);
                    }
                    continue;
                }

                if resp_id == init_id {
                    // Step 2: Create session via `session/new`
                    match conn_reader.send_request(
                        "session/new",
                        json!({
                            "cwd": cwd_str,
                            "mcpServers": []
                        }),
                    ) {
                        Ok(id) => new_sess_id = id,
                        Err(e) => conn_reader.push_event(AcpEvent::Error(e)),
                    }
                } else if resp_id == new_sess_id {
                    let result = msg.get("result");
                    let sid = result
                        .and_then(|r| r.get("sessionId"))
                        .and_then(Value::as_str)
                        .unwrap_or("default")
                        .to_string();
                    if let Ok(mut g) = conn_reader.session_id.lock() {
                        *g = Some(sid.clone());
                    }
                    if let Some(res) = result {
                        let (model, thinking) = parse_session_configs(res);
                        if model.is_some() || thinking.is_some() {
                            conn_reader.push_event(AcpEvent::ConfigUpdated { model, thinking });
                        }
                    }
                    conn_reader.push_event(AcpEvent::Connected { session_id: sid });
                } else if resp_id != 0
                    && resp_id == conn_reader.active_prompt_id.load(Ordering::Acquire)
                {
                    if let Some(res) = msg.get("result") {
                        if let Some(txt) = extract_raw_content_text(res) {
                            if !txt.is_empty() {
                                conn_reader.push_event(AcpEvent::TextChunk(txt));
                            }
                        }
                        if let Some(reason) = res.get("stopReason").and_then(Value::as_str) {
                            if reason != "end_turn" {
                                conn_reader.push_event(AcpEvent::Error(format!(
                                    "Agent finished without answer (stopReason: {})",
                                    reason
                                )));
                            }
                        }
                    }
                    conn_reader.push_event(AcpEvent::TurnFinished);
                } else if let Some(res) = msg.get("result") {
                    // `session/set_config_option` and `session/set_model` responses return
                    // refreshed `configOptions` (e.g. updated models & per-model thinking levels).
                    let (model, thinking) = parse_session_configs(res);
                    if model.is_some() || thinking.is_some() {
                        conn_reader.push_event(AcpEvent::ConfigUpdated { model, thinking });
                    }
                }
            }

            conn_reader.alive.store(false, Ordering::Release);
            conn_reader.push_event(AcpEvent::Disconnected);
        });

        Ok(conn)
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    pub fn is_ready(&self) -> bool {
        self.is_alive()
            && self
                .session_id
                .lock()
                .map(|g| g.is_some())
                .unwrap_or(false)
    }

    pub fn set_config_value(
        &self,
        config_id: &str,
        value: &str,
        is_legacy_model: bool,
    ) -> Result<(), String> {
        let sid = self
            .session_id
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .ok_or_else(|| "Agent session is not initialized yet".to_string())?;

        if is_legacy_model {
            let _ = self.send_request(
                "session/set_model",
                json!({
                    "sessionId": sid,
                    "modelId": value
                }),
            )?;
        } else {
            let _ = self.send_request(
                "session/set_config_option",
                json!({
                    "sessionId": sid,
                    "configId": config_id,
                    "value": value
                }),
            )?;
        }
        Ok(())
    }

    pub fn send_prompt(&self, text: &str) -> Result<(), String> {
        let sid = self
            .session_id
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .ok_or_else(|| "Agent session is not initialized yet".to_string())?;

        // Reserve request ID and publish active_prompt_id BEFORE writing to stdin to avoid races
        let req_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.active_prompt_id.store(req_id, Ordering::Release);

        let payload = json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "method": "session/prompt",
            "params": {
                "sessionId": sid,
                "prompt": [
                    {
                        "type": "text",
                        "text": text
                    }
                ]
            }
        });
        self.write_json(&payload)
    }

    pub fn drain_events(&self) -> Vec<AcpEvent> {
        self.events
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default()
    }

    pub fn disconnect(&self) {
        self.alive.store(false, Ordering::Release);
        if let Ok(mut s) = self.stdin.lock() {
            *s = None;
        }
        if let Ok(mut c) = self.child.lock() {
            if let Some(mut child) = c.take() {
                // On Windows, `cmd /C npx ...` spawns child Node/agent processes that
                // `child.kill()` alone would leave orphaned in RAM. Kill the entire process tree.
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                    let pid = child.id().to_string();
                    let _ = Command::new("taskkill")
                        .args(["/F", "/T", "/PID", &pid])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .creation_flags(CREATE_NO_WINDOW)
                        .status();
                }
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    fn send_request(&self, method: &str, params: Value) -> Result<u64, String> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        self.write_json(&payload)?;
        Ok(id)
    }

    fn write_json(&self, val: &Value) -> Result<(), String> {
        let mut line = serde_json::to_string(val).map_err(|e| e.to_string())?;
        line.push('\n');
        let mut guard = self
            .stdin
            .lock()
            .map_err(|_| "Agent stdin lock poisoned".to_string())?;
        let Some(stdin) = guard.as_mut() else {
            return Err("Agent stdin is closed".to_string());
        };
        stdin
            .write_all(line.as_bytes())
            .and_then(|_| stdin.flush())
            .map_err(|e| format!("Failed writing to agent: {}", e))
    }

    fn push_event(&self, ev: AcpEvent) {
        if let Ok(mut g) = self.events.lock() {
            g.push(ev);
        }
    }
}

impl Drop for AcpConnection {
    fn drop(&mut self) {
        self.disconnect();
    }
}

/// Parses modern ACP `configOptions` AND legacy `models` from `session/new` or `config_option_update`.
fn parse_session_configs(obj: &Value) -> (Option<AcpConfigPicker>, Option<AcpConfigPicker>) {
    let mut model_picker: Option<AcpConfigPicker> = None;
    let mut thinking_picker: Option<AcpConfigPicker> = None;

    if let Some(arr) = obj.get("configOptions").and_then(Value::as_array) {
        for opt in arr {
            let id = opt.get("id").and_then(Value::as_str).unwrap_or("");
            let category = opt.get("category").and_then(Value::as_str).unwrap_or("");
            let current = opt
                .get("currentValue")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();

            let mut choices = Vec::new();
            if let Some(raw_opts) = opt.get("options").and_then(Value::as_array) {
                for item in raw_opts {
                    if let Some(group_opts) = item.get("options").and_then(Value::as_array) {
                        for sub in group_opts {
                            if let Some(val) = sub
                                .get("value")
                                .or_else(|| sub.get("modelId"))
                                .or_else(|| sub.get("id"))
                                .and_then(Value::as_str)
                            {
                                let lbl = sub
                                    .get("name")
                                    .or_else(|| sub.get("label"))
                                    .and_then(Value::as_str)
                                    .unwrap_or(val)
                                    .to_string();
                                choices.push(AcpSelectOption {
                                    value: val.to_string(),
                                    label: lbl,
                                });
                            }
                        }
                    } else if let Some(val) = item
                        .get("value")
                        .or_else(|| item.get("modelId"))
                        .or_else(|| item.get("id"))
                        .and_then(Value::as_str)
                    {
                        let lbl = item
                            .get("name")
                            .or_else(|| item.get("label"))
                            .and_then(Value::as_str)
                            .unwrap_or(val)
                            .to_string();
                        choices.push(AcpSelectOption {
                            value: val.to_string(),
                            label: lbl,
                        });
                    }
                }
            }

            if choices.is_empty() {
                continue;
            }

            let id_lower = id.to_ascii_lowercase();
            let cat_lower = category.to_ascii_lowercase();
            if cat_lower == "model" || id_lower == "model" {
                model_picker = Some(AcpConfigPicker {
                    config_id: id.to_string(),
                    is_legacy_model: false,
                    current_value: current,
                    options: choices,
                });
            } else if cat_lower == "thought_level"
                || id_lower.contains("thought")
                || id_lower.contains("reason")
                || id_lower.contains("effort")
                || id_lower.contains("think")
            {
                thinking_picker = Some(AcpConfigPicker {
                    config_id: id.to_string(),
                    is_legacy_model: false,
                    current_value: current,
                    options: choices,
                });
            }
        }
    }

    // Legacy ACP `models: { currentModelId, availableModels: [{ modelId, name }] }`
    if model_picker.is_none() {
        if let Some(models) = obj.get("models") {
            let current = models
                .get("currentModelId")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let mut choices = Vec::new();
            if let Some(avail) = models.get("availableModels").and_then(Value::as_array) {
                for m in avail {
                    if let Some(mid) = m.get("modelId").and_then(Value::as_str) {
                        let name = m
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or(mid)
                            .to_string();
                        choices.push(AcpSelectOption {
                            value: mid.to_string(),
                            label: name,
                        });
                    }
                }
            }
            if !choices.is_empty() {
                model_picker = Some(AcpConfigPicker {
                    config_id: "model".to_string(),
                    is_legacy_model: true,
                    current_value: current,
                    options: choices,
                });
            }
        }
    }

    (model_picker, thinking_picker)
}

/// Formats a JSON-RPC `error` object into a clean human-readable message,
/// unwrapping nested JSON API errors (e.g. OpenAI / Anthropic `{"error":{"message":"..."}}`).
fn format_acp_error(err: &Value) -> String {
    let base_msg = err
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("ACP error");

    let raw_detail = err.get("data").and_then(|d| {
        d.as_str().map(|s| s.to_string()).or_else(|| {
            d.get("details")
                .or_else(|| d.get("message"))
                .or_else(|| d.get("error").and_then(|e| e.get("message")))
                .or_else(|| d.get("error"))
                .and_then(Value::as_str)
                .map(|s| s.to_string())
        })
    });

    let clean_detail = raw_detail.map(|s| {
        let trimmed = s.trim();
        if trimmed.starts_with('{') {
            if let Ok(parsed) = serde_json::from_str::<Value>(trimmed) {
                if let Some(inner) = parsed
                    .get("error")
                    .and_then(|e| e.get("message"))
                    .or_else(|| parsed.get("message"))
                    .and_then(Value::as_str)
                {
                    return inner.to_string();
                }
            }
        }
        s
    });

    match clean_detail {
        Some(d) if !d.is_empty() && d != base_msg => {
            if base_msg.eq_ignore_ascii_case("Internal error") {
                d
            } else {
                format!("{}: {}", base_msg, d)
            }
        }
        _ => base_msg.to_string(),
    }
}

fn extract_raw_content_text(update: &Value) -> Option<String> {
    if let Some(content) = update.get("content") {
        if let Some(txt) = content.as_str() {
            return Some(txt.to_string());
        }
        if let Some(txt) = content.get("text").and_then(Value::as_str) {
            return Some(txt.to_string());
        }
        if let Some(arr) = content.as_array() {
            let mut combined = String::new();
            for item in arr {
                if let Some(txt) = item.get("text").and_then(Value::as_str) {
                    combined.push_str(txt);
                }
            }
            if !combined.is_empty() {
                return Some(combined);
            }
        }
    }
    if let Some(msg) = update.get("message") {
        if let Some(txt) = extract_raw_content_text(msg) {
            return Some(txt);
        }
    }
    update
        .get("text")
        .or_else(|| update.get("delta"))
        .and_then(Value::as_str)
        .map(|s| s.to_string())
}

/// Extracts streamed assistant text from various ACP `session/update` payload shapes.
fn extract_update_text(params: &Value) -> Option<String> {
    let update = params.get("update").unwrap_or(params);
    let kind = update
        .get("sessionUpdate")
        .or_else(|| update.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("");

    if kind == "agent_thought_chunk" {
        return None;
    }

    extract_raw_content_text(update)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_acp_message_chunk() {
        let payload = json!({
            "sessionId": "s1",
            "update": {
                "sessionUpdate": "agent_message_chunk",
                "content": { "type": "text", "text": "You can safely clear C:\\Temp." }
            }
        });
        assert_eq!(
            extract_update_text(&payload).as_deref(),
            Some("You can safely clear C:\\Temp.")
        );
    }

    #[test]
    fn test_format_acp_error_unwraps_nested_json() {
        let err = json!({
            "code": -32603,
            "message": "Internal error",
            "data": "{\"type\":\"error\",\"status\":400,\"error\":{\"type\":\"invalid_request_error\",\"message\":\"The 'gpt-6.1-terra' model is not supported when using Codex with a ChatGPT account.\"}}"
        });
        assert_eq!(
            format_acp_error(&err),
            "The 'gpt-6.1-terra' model is not supported when using Codex with a ChatGPT account."
        );
    }
}
