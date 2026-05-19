//! Claude stream-json event parsing and live progress display.

use serde_json::Value;

use crate::colors;

// --- Public types ---

/// Tracks content blocks to print descriptive tool lines and thinking indicators.
pub struct ProgressState {
    tag: String,
    pass_color: (u8, u8, u8),
    quorum: bool,
    in_thinking: bool,
    current_tool: Option<(String, String)>,
}

// --- Public API ---

impl ProgressState {
    /// Create a new progress tracker for a single pass.
    pub fn new(prefix: Option<String>, quorum: bool) -> Self {
        let pass_idx: usize = prefix.as_deref().and_then(|p| p.parse().ok()).unwrap_or(1) - 1;
        let pass_color = colors::pass_color(pass_idx);
        let tag = prefix
            .map(|p| format!("{} ", colors::rgb(pass_color, &format!("[{p}]"))))
            .unwrap_or_default();
        Self {
            tag,
            pass_color,
            quorum,
            in_thinking: false,
            current_tool: None,
        }
    }

    /// Process a top-level stream-json event.
    pub fn handle_event(&mut self, event: &Value) {
        let event_type = event.get("type").and_then(Value::as_str).unwrap_or("");

        if event_type == "stream_event" {
            if let Some(inner) = event.get("event") {
                self.handle_inner(inner);
            }
        }

        if event_type == "result" && self.quorum {
            self.print_quorum_completion(event);
        }
    }

    /// Flush any in-progress thinking or tool state.
    pub fn flush(&mut self) {
        self.end_thinking();
        self.flush_tool();
    }
}

/// Extract turns and cost from a result event.
pub fn collect_result_meta(event: &Value, turns: &mut Option<u64>, cost: &mut Option<f64>) {
    if event.get("type").and_then(Value::as_str) == Some("result") {
        *turns = event.get("num_turns").and_then(Value::as_u64);
        *cost = event
            .get("cost_usd")
            .or_else(|| event.get("total_cost_usd"))
            .and_then(Value::as_f64);
    }
}

/// Accumulate assistant text output across stream events.
pub fn collect_text(event: &Value, buf: &mut String) {
    let event_type = event.get("type").and_then(Value::as_str).unwrap_or("");

    if event_type == "stream_event" {
        if let Some(inner) = event.get("event") {
            collect_text(inner, buf);
        }
        return;
    }

    if event_type == "content_block_delta" {
        if let Some(delta) = event.get("delta") {
            if delta.get("type").and_then(Value::as_str) == Some("text_delta") {
                if let Some(text) = delta.get("text").and_then(Value::as_str) {
                    buf.push_str(text);
                }
            }
        }
    }

    if event_type == "result" {
        if let Some(text) = event.get("result").and_then(Value::as_str) {
            if buf.is_empty() {
                buf.push_str(text);
            }
        }
    }
}

/// Extract error information from stream events.
pub fn extract_error(event: &Value) -> Option<String> {
    let event_type = event.get("type").and_then(Value::as_str)?;

    if event_type == "error" {
        let msg = event
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        return Some(msg.to_string());
    }

    if event_type == "result" {
        let is_error = event.get("is_error").and_then(Value::as_bool) == Some(true);
        let terminal = event
            .get("terminal_reason")
            .and_then(Value::as_str)
            .unwrap_or("");
        if is_error || (terminal != "completed" && terminal != "end_turn" && !terminal.is_empty()) {
            let result_text = event.get("result").and_then(Value::as_str).unwrap_or("");
            let reason = if !terminal.is_empty() && terminal != "completed" {
                terminal
            } else {
                "agent error"
            };
            return Some(if !result_text.is_empty() && result_text != reason {
                format!("{reason}: {result_text}")
            } else {
                reason.to_string()
            });
        }
    }

    None
}

// --- Private helpers: ProgressState internals ---

impl ProgressState {
    fn handle_inner(&mut self, event: &Value) {
        let event_type = event.get("type").and_then(Value::as_str).unwrap_or("");

        if event_type == "content_block_start" {
            self.handle_block_start(event);
        }

        if event_type == "content_block_delta" {
            self.handle_block_delta(event);
        }

        if event_type == "content_block_stop" {
            if self.in_thinking {
                eprintln!();
                self.in_thinking = false;
            }
            self.flush_tool();
        }
    }

    fn handle_block_start(&mut self, event: &Value) {
        let block = match event.get("content_block") {
            Some(b) => b,
            None => return,
        };
        let block_type = block.get("type").and_then(Value::as_str).unwrap_or("");

        if block_type == "tool_use" {
            self.end_thinking();
            let name = block.get("name").and_then(Value::as_str).unwrap_or("?");
            self.current_tool = Some((name.to_string(), String::new()));
        } else if block_type == "thinking" && !self.quorum {
            self.in_thinking = true;
            eprint!("  {}", colors::thinking("◌ "));
        }
    }

    fn handle_block_delta(&mut self, event: &Value) {
        let delta = match event.get("delta") {
            Some(d) => d,
            None => return,
        };
        let delta_type = delta.get("type").and_then(Value::as_str).unwrap_or("");

        if delta_type == "thinking_delta" && !self.quorum {
            eprint!("{}", colors::thinking("·"));
        } else if delta_type == "input_json_delta" {
            if let Some(fragment) = delta.get("partial_json").and_then(Value::as_str) {
                if let Some((_, ref mut json)) = self.current_tool {
                    json.push_str(fragment);
                }
            }
        }
    }

    fn flush_tool(&mut self) {
        if let Some((name, json)) = self.current_tool.take() {
            let detail = describe_tool(&name, &json);
            eprintln!(
                "  {}{} {}",
                self.tag,
                colors::rgb(self.pass_color, "◆"),
                colors::rgb(self.pass_color, &detail),
            );
        }
    }

    fn end_thinking(&mut self) {
        if self.in_thinking {
            eprintln!();
            self.in_thinking = false;
        }
    }

    fn print_quorum_completion(&mut self, event: &Value) {
        self.flush_tool();
        let cost = event.get("total_cost_usd").and_then(Value::as_f64);
        let turns = event.get("num_turns").and_then(Value::as_u64);
        let mut parts = Vec::new();
        if let Some(t) = turns {
            parts.push(format!("{t}t"));
        }
        if let Some(c) = cost {
            parts.push(format!("${c:.3}"));
        }
        eprintln!(
            "  {} {}{}",
            colors::ok("✓"),
            self.tag,
            colors::dim(&parts.join(" · "))
        );
    }
}

// --- Private helpers: tool description ---

/// Build a human-readable description from a tool name and its accumulated JSON input.
fn describe_tool(name: &str, json: &str) -> String {
    let input: Value = serde_json::from_str(json).unwrap_or_default();

    match name {
        "Read" => {
            let path = input
                .get("file_path")
                .and_then(Value::as_str)
                .unwrap_or("?");
            format!("Read {}", shorten_path(path))
        }
        "Edit" | "Write" => {
            let path = input
                .get("file_path")
                .and_then(Value::as_str)
                .unwrap_or("?");
            format!("{name} {}", shorten_path(path))
        }
        "Grep" => {
            let pattern = input.get("pattern").and_then(Value::as_str).unwrap_or("?");
            match input.get("path").and_then(Value::as_str) {
                Some(p) => format!("Grep \"{pattern}\" in {}", shorten_path(p)),
                None => format!("Grep \"{pattern}\""),
            }
        }
        "Glob" => {
            let pattern = input.get("pattern").and_then(Value::as_str).unwrap_or("?");
            format!("Glob {pattern}")
        }
        "Bash" => {
            let cmd = input
                .get("command")
                .and_then(Value::as_str)
                .or_else(|| input.get("description").and_then(Value::as_str))
                .unwrap_or("?");
            let truncated = if cmd.len() > 60 { &cmd[..57] } else { cmd };
            format!(
                "Bash {truncated}{}",
                if cmd.len() > 60 { "..." } else { "" }
            )
        }
        "Agent" | "Task" => {
            let desc = input
                .get("description")
                .and_then(Value::as_str)
                .or_else(|| {
                    input
                        .get("prompt")
                        .and_then(Value::as_str)
                        .map(|p| if p.len() > 50 { &p[..47] } else { p })
                })
                .unwrap_or("sub-agent");
            format!("Agent: {desc}")
        }
        _ => name.to_string(),
    }
}

/// Keep the last 3 path components for display.
fn shorten_path(path: &str) -> &str {
    let parts: Vec<&str> = path.rsplitn(4, '/').collect();
    if parts.len() >= 4 {
        let skip = path.len() - parts[..3].iter().map(|p| p.len() + 1).sum::<usize>() + 1;
        &path[skip..]
    } else {
        path
    }
}
