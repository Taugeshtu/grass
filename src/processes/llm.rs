use eventsource_stream::Eventsource;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedToolCall {
    pub name: String,
    pub arguments: Value,
}

fn is_slice_empty(s: &&[String]) -> bool {
    s.is_empty()
}

#[derive(Serialize)]
struct CompletionRequest<'a> {
    model: &'a str,
    prompt: &'a str,
    stream: bool,
    #[serde(skip_serializing_if = "is_slice_empty")]
    stop: &'a [String],
    temperature: f32,
}

#[derive(Deserialize)]
struct CompletionChunk {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    text: String,
}

pub async fn run_llm_stream(
    endpoint: &str,
    model: &str,
    prompt: &str,
    stop_tokens: &[String],
    temperature: f32,
    mut interrupt_rx: tokio::sync::watch::Receiver<bool>,
    chunk_tx: tokio::sync::mpsc::Sender<String>,
) -> Result<String, String> {
    let client = reqwest::Client::new();
    let body = CompletionRequest {
        model,
        prompt,
        stream: true,
        stop: stop_tokens,
        temperature,
    };

    let response = client
        .post(endpoint)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("HTTP request error: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("LLM endpoint returned status: {}", response.status()));
    }

    let mut event_stream = response.bytes_stream().eventsource();
    let mut accumulated = String::new();

    loop {
        tokio::select! {
            _ = interrupt_rx.changed() => {
                if *interrupt_rx.borrow() {
                    return Err("Process interrupted by user".to_string());
                }
            }
            item = event_stream.next() => {
                match item {
                    Some(Ok(event)) => {
                        if event.data == "[DONE]" {
                            break;
                        }
                        if let Ok(parsed) = serde_json::from_str::<CompletionChunk>(&event.data) {
                            for choice in parsed.choices {
                                if !choice.text.is_empty() {
                                    accumulated.push_str(&choice.text);
                                    let _ = chunk_tx.send(choice.text).await;
                                }
                            }
                        }
                    }
                    Some(Err(e)) => {
                        return Err(format!("SSE stream error: {}", e));
                    }
                    None => break,
                }
            }
        }
    }

    Ok(accumulated)
}

fn parse_tool_call_block(block: &str) -> Option<ExtractedToolCall> {
    let trimmed = block.trim();

    // 1. Try extracting JSON between first '{' and last '}'
    if let Some(start) = trimmed.find('{') {
        if let Some(end) = trimmed.rfind('}') {
            if end > start {
                let json_slice = &trimmed[start..=end];
                if let Ok(val) = serde_json::from_str::<Value>(json_slice) {
                    let name = val
                        .get("name")
                        .or_else(|| val.get("tool"))
                        .or_else(|| val.get("function"))
                        .and_then(|n| n.as_str());

                    if let Some(name) = name {
                        let args = if let Some(args) = val.get("arguments") {
                            args.clone()
                        } else if let Some(obj) = val.as_object() {
                            let mut filtered = obj.clone();
                            filtered.remove("name");
                            filtered.remove("tool");
                            filtered.remove("function");
                            Value::Object(filtered)
                        } else {
                            Value::Null
                        };

                        return Some(ExtractedToolCall {
                            name: name.to_string(),
                            arguments: args,
                        });
                    }
                }
            }
        }
    }

    if let Some(fn_start) = trimmed.find("<function=") {
        let after_fn = &trimmed[fn_start + 10..];
        let fn_end = after_fn.find('>')?;
        let name = after_fn[..fn_end].trim().trim_matches('"').to_string();
        let body = &after_fn[fn_end + 1..];

        let mut args_map = serde_json::Map::new();
        let mut p_search = 0;
        while let Some(p_start) = body[p_search..].find("<parameter=") {
            let abs_p_start = p_search + p_start + 11;
            let after_p = &body[abs_p_start..];
            if let Some(p_name_end) = after_p.find('>') {
                let p_name = after_p[..p_name_end].trim().trim_matches('"').to_string();
                let p_val_start = abs_p_start + p_name_end + 1;
                if let Some(p_val_end) = body[p_val_start..].find("</parameter>") {
                    let p_val = body[p_val_start..p_val_start + p_val_end].trim();
                    let json_val = serde_json::from_str::<Value>(p_val)
                        .unwrap_or_else(|_| Value::String(p_val.to_string()));
                    args_map.insert(p_name, json_val);
                    p_search = p_val_start + p_val_end + 12;
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        return Some(ExtractedToolCall {
            name,
            arguments: Value::Object(args_map),
        });
    }

    None
}

pub fn strip_thinking(trace: &str) -> String {
    let mut result = String::with_capacity(trace.len());
    let mut search_idx = 0;
    while let Some(start) = trace[search_idx..].find("<think>") {
        let abs_start = search_idx + start;
        result.push_str(&trace[search_idx..abs_start]);
        if let Some(end) = trace[abs_start..].find("</think>") {
            search_idx = abs_start + end + "</think>".len();
        } else {
            return result;
        }
    }
    result.push_str(&trace[search_idx..]);
    result
}

pub fn extract_tool_calls(trace: &str) -> Vec<ExtractedToolCall> {
    let cleaned = strip_thinking(trace);
    let trace = &cleaned;
    let mut calls = Vec::new();
    let start_tag = "<tool_call>";
    let end_tag = "</tool_call>";

    let mut search_idx = 0;
    while let Some(start) = trace[search_idx..].find(start_tag) {
        let abs_start = search_idx + start + start_tag.len();
        if let Some(end) = trace[abs_start..].find(end_tag) {
            if let Some(call) = parse_tool_call_block(&trace[abs_start..abs_start + end]) {
                calls.push(call);
            }
            search_idx = abs_start + end + end_tag.len();
        } else {
            break;
        }
    }

    calls
}

pub fn extract_xml_tags(trace: &str, tag_name: &str) -> Vec<String> {
    let cleaned = strip_thinking(trace);
    let start_tag = format!("<{}>", tag_name);
    let end_tag = format!("</{}>", tag_name);
    let mut items = Vec::new();
    let mut search_idx = 0;

    while let Some(start) = cleaned[search_idx..].find(&start_tag) {
        let abs_start = search_idx + start + start_tag.len();
        if let Some(end) = cleaned[abs_start..].find(&end_tag) {
            let item = cleaned[abs_start..abs_start + end].trim().to_string();
            if !item.is_empty() {
                items.push(item);
            }
            search_idx = abs_start + end + end_tag.len();
        } else {
            break;
        }
    }

    items
}

pub fn extract_code_blocks(trace: &str) -> Vec<String> {
    let cleaned = strip_thinking(trace);
    let mut blocks = Vec::new();
    let mut last_end = 0;

    while let Some(start_rel) = cleaned[last_end..].find("```") {
        let open_idx = last_end + start_rel;
        let content_start = open_idx + 3;

        let (close_idx, end_idx, unclosed) = match cleaned[content_start..].find("```") {
            Some(rel) => (content_start + rel, content_start + rel + 3, false),
            None => (cleaned.len(), cleaned.len(), true),
        };

        let preamble = cleaned[last_end..open_idx].trim_end();
        let p1 = preamble.rfind("\n\n").map(|i| i + 2);
        let p2 = preamble.rfind("---").map(|i| i + 3);
        let start = p1.max(p2).unwrap_or(0);
        let para = preamble[start..].trim();

        let raw_block = cleaned[open_idx..close_idx].trim_end();
        let block_str = if unclosed {
            format!("{}\n```", raw_block)
        } else {
            cleaned[open_idx..end_idx].trim().to_string()
        };

        let result = if para.is_empty() {
            format!("{}\n", block_str)
        } else {
            format!("{}\n{}\n", para, block_str)
        };

        blocks.push(result);
        last_end = end_idx;
        if unclosed {
            break;
        }
    }

    blocks
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_tool_calls() {
        let json_text = r#"
<tool_call>
{"name": "lookup", "arguments": {"target": "src/main.rs"}}
</tool_call>
"#;
        let calls = extract_tool_calls(json_text);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].name, "lookup");
        assert_eq!(calls[0].arguments["target"], "src/main.rs");

        let xml_text = r#"
<tool_call>
<function=lookup>
<parameter=target>
architecture/
</parameter>
</function>
</tool_call>
"#;
        let xml_calls = extract_tool_calls(xml_text);
        assert_eq!(xml_calls.len(), 1);
        assert_eq!(xml_calls[0].name, "lookup");
        assert_eq!(xml_calls[0].arguments["target"], "architecture/");

        let flat_text = r#"
<tool_call>
{"tool": "lookup", "target": "architecture/belief.md"}
</tool_call>
"#;
        let flat_calls = extract_tool_calls(flat_text);
        assert_eq!(flat_calls.len(), 1);
        assert_eq!(flat_calls[0].name, "lookup");
        assert_eq!(flat_calls[0].arguments["target"], "architecture/belief.md");

        let trailing_xml_text = r#"
<tool_call>
{"tool": "lookup", "target": "architecture"}
</parameter>
</function>
</tool_call>
"#;
        let trailing_calls = extract_tool_calls(trailing_xml_text);
        assert_eq!(trailing_calls.len(), 1);
        assert_eq!(trailing_calls[0].name, "lookup");
        assert_eq!(trailing_calls[0].arguments["target"], "architecture");
    }

    #[test]
    fn test_extract_tool_calls_ignores_think() {
        let text = r#"
<think>
Should I call lookup?
<tool_call>
{"tool": "lookup", "target": "hidden.md"}
</tool_call>
</think>
Actually, call this:
<tool_call>
{"tool": "lookup", "target": "real.md"}
</tool_call>
"#;
        let calls = extract_tool_calls(text);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].arguments["target"], "real.md");
    }

    #[test]
    fn test_extract_xml_tags() {
        let text = r#"
<think>
<assertion>fake assertion</assertion>
</think>
I noticed something important:
<assertion>The database uses SQLite</assertion>
And I have a question:
<question>Where is the config file located?</question>
"#;
        let assertions = extract_xml_tags(text, "assertion");
        assert_eq!(assertions.len(), 1);
        assert_eq!(assertions[0], "The database uses SQLite");

        let questions = extract_xml_tags(text, "question");
        assert_eq!(questions.len(), 1);
        assert_eq!(questions[0], "Where is the config file located?");
    }
}


