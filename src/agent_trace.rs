//! Assistant output recovery from Claude stream events.

use serde_json::Value;

/// Every useful assistant output observed in one Claude stream.
#[derive(Debug, Default)]
pub struct AssistantTrace {
    structured_output: Option<String>,
    result: Option<String>,
    messages: Vec<String>,
    written_files: Vec<String>,
    current_text: Option<String>,
    current_tool: Option<(String, String)>,
}

impl AssistantTrace {
    /// Process one top-level Claude stream event.
    pub fn handle_event(&mut self, event: &Value) {
        let event_type = event.get("type").and_then(Value::as_str).unwrap_or("");
        match event_type {
            "stream_event" => {
                if let Some(inner) = event.get("event") {
                    self.handle_event(inner);
                }
            }
            "assistant" => self.capture_assistant_message(event),
            "content_block_start" => self.start_block(event),
            "content_block_delta" => self.extend_block(event),
            "content_block_stop" | "message_stop" => self.finish_blocks(),
            "result" => self.capture_result(event),
            _ => {}
        }
    }

    /// Return outputs in parse order, with the strongest contract first.
    pub fn candidates(&self) -> Vec<String> {
        let mut candidates = Vec::new();
        push_unique(&mut candidates, self.structured_output.as_deref());
        push_unique(&mut candidates, self.result.as_deref());
        for message in self.messages.iter().rev() {
            push_unique(&mut candidates, Some(message));
        }
        for content in self.written_files.iter().rev() {
            push_unique(&mut candidates, Some(content));
        }
        candidates
    }

    /// Save any partial content left when the stream closes unexpectedly.
    pub fn flush(&mut self) {
        self.finish_blocks();
    }

    fn capture_result(&mut self, event: &Value) {
        if let Some(output) = event.get("structured_output") {
            self.structured_output = value_text(output);
        }
        if let Some(result) = event.get("result").and_then(Value::as_str) {
            self.result = Some(result.to_string());
        }
    }

    fn capture_assistant_message(&mut self, event: &Value) {
        let Some(content) = event
            .get("message")
            .and_then(|message| message.get("content"))
        else {
            return;
        };
        for block in content.as_array().into_iter().flatten() {
            match block.get("type").and_then(Value::as_str) {
                Some("text") => self.capture_message(block.get("text").and_then(Value::as_str)),
                Some("tool_use") => self.capture_tool_block(block),
                _ => {}
            }
        }
    }

    fn start_block(&mut self, event: &Value) {
        let Some(block) = event.get("content_block") else {
            return;
        };
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                self.current_text = Some(
                    block
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                );
            }
            Some("tool_use") => {
                let name = block.get("name").and_then(Value::as_str).unwrap_or("");
                let input = block
                    .get("input")
                    .filter(|value| {
                        !value.is_null()
                            && value.as_object().is_none_or(|object| !object.is_empty())
                    })
                    .map(Value::to_string)
                    .unwrap_or_default();
                self.current_tool = Some((name.to_string(), input));
            }
            _ => {}
        }
    }

    fn extend_block(&mut self, event: &Value) {
        let Some(delta) = event.get("delta") else {
            return;
        };
        match delta.get("type").and_then(Value::as_str) {
            Some("text_delta") => {
                if let Some(text) = delta.get("text").and_then(Value::as_str) {
                    self.current_text
                        .get_or_insert_with(String::new)
                        .push_str(text);
                }
            }
            Some("input_json_delta") => {
                if let Some(fragment) = delta.get("partial_json").and_then(Value::as_str)
                    && let Some((_, input)) = &mut self.current_tool
                {
                    input.push_str(fragment);
                }
            }
            _ => {}
        }
    }

    fn finish_blocks(&mut self) {
        if let Some(text) = self.current_text.take() {
            self.capture_message(Some(&text));
        }
        if let Some((name, input)) = self.current_tool.take() {
            self.capture_tool_input(&name, &input);
        }
    }

    fn capture_message(&mut self, text: Option<&str>) {
        if let Some(text) = text.filter(|text| !text.trim().is_empty()) {
            self.messages.push(text.to_string());
        }
    }

    fn capture_tool_block(&mut self, block: &Value) {
        if block.get("name").and_then(Value::as_str) != Some("Write") {
            return;
        }
        if let Some(content) = block
            .get("input")
            .and_then(|input| input.get("content"))
            .and_then(Value::as_str)
        {
            self.written_files.push(content.to_string());
        }
    }

    fn capture_tool_input(&mut self, name: &str, input: &str) {
        if name != "Write" {
            return;
        }
        if let Ok(value) = serde_json::from_str::<Value>(input)
            && let Some(content) = value.get("content").and_then(Value::as_str)
        {
            self.written_files.push(content.to_string());
        }
    }
}

fn value_text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => serde_json::to_string(other).ok(),
    }
}

fn push_unique(values: &mut Vec<String>, candidate: Option<&str>) {
    let Some(candidate) = candidate.filter(|text| !text.trim().is_empty()) else {
        return;
    };
    if !values.iter().any(|value| value == candidate) {
        values.push(candidate.to_string());
    }
}

#[cfg(test)]
#[path = "../tests/unit/agent_trace_tests.rs"]
mod tests;
