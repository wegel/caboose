use serde_json::json;

use super::AssistantTrace;

#[test]
fn prefers_structured_output_over_result_text() {
    let mut trace = AssistantTrace::default();
    trace.handle_event(&json!({
        "type": "result",
        "result": "I checked the response.",
        "structured_output": {"findings": [], "assessment": "clean"}
    }));

    assert_eq!(
        trace.candidates(),
        vec![
            r#"{"assessment":"clean","findings":[]}"#,
            "I checked the response."
        ]
    );
}

#[test]
fn keeps_earlier_assistant_messages_when_result_is_empty() {
    let mut trace = AssistantTrace::default();
    trace.handle_event(&json!({
        "type": "assistant",
        "message": {"content": [{"type": "text", "text": "{\"findings\":[]}"}]}
    }));
    trace.handle_event(&json!({"type": "result", "result": ""}));

    assert_eq!(trace.candidates(), vec![r#"{"findings":[]}"#]);
}

#[test]
fn recovers_content_from_a_streamed_write_tool() {
    let mut trace = AssistantTrace::default();
    for event in [
        json!({
            "type": "stream_event",
            "event": {
                "type": "content_block_start",
                "content_block": {"type": "tool_use", "name": "Write", "input": {}}
            }
        }),
        json!({
            "type": "stream_event",
            "event": {
                "type": "content_block_delta",
                "delta": {
                    "type": "input_json_delta",
                    "partial_json": "{\"file_path\":\"plan.md\",\"content\":\"{\\\"findings\\\":[]}\"}"
                }
            }
        }),
        json!({
            "type": "stream_event",
            "event": {"type": "content_block_stop"}
        }),
    ] {
        trace.handle_event(&event);
    }

    assert_eq!(trace.candidates(), vec![r#"{"findings":[]}"#]);
}

#[test]
fn deduplicates_partial_and_complete_assistant_messages() {
    let mut trace = AssistantTrace::default();
    trace.handle_event(&json!({
        "type": "stream_event",
        "event": {
            "type": "content_block_start",
            "content_block": {"type": "text", "text": "same"}
        }
    }));
    trace.handle_event(&json!({
        "type": "stream_event",
        "event": {"type": "content_block_stop"}
    }));
    trace.handle_event(&json!({
        "type": "assistant",
        "message": {"content": [{"type": "text", "text": "same"}]}
    }));

    assert_eq!(trace.candidates(), vec!["same"]);
}
