use crate::config::Config;
use crate::core::state::State;

pub struct ContextAssembler;

impl ContextAssembler {
    pub fn compile(
        template: &str,
        state: &State,
        config: &Config,
        active_directive: Option<&str>,
        can_call: &[String],
    ) -> String {
        let mut result = template.to_string();

        // 1. Basic scalar replacements
        if result.contains("{sheet}") {
            result = result.replace("{sheet}", &state.sheet);
        }

        if result.contains("{stash}") {
            let stash_path = state.workspace.join(".grass").join("stash.md");
            let stash = std::fs::read_to_string(stash_path).unwrap_or_default();
            result = result.replace("{stash}", &stash);
        }

        if result.contains("{directive}") {
            result = result.replace("{directive}", active_directive.unwrap_or(""));
        }

        if result.contains("{active_trigger}") {
            result = result.replace("{active_trigger}", active_directive.unwrap_or(""));
        }

        if result.contains("{workspace}") {
            result = result.replace("{workspace}", &state.workspace.to_string_lossy());
        }

        if result.contains("{resource_roots}") {
            let roots = state
                .resource_roots
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            result = result.replace("{resource_roots}", &roots);
        }

        // 2. Resources rendering
        if result.contains("{resources}") {
            let mut rendered = String::new();
            for r in &state.referenced_resources {
                rendered.push_str(&format!(
                    "### [[{}]]\nProvenance: {}\n```\n{}\n```\n\n",
                    r.title, r.provenance, r.content
                ));
            }
            result = result.replace("{resources}", &rendered);
        }

        if result.contains("{resources:index}") {
            let mut index = String::new();
            for r in &state.referenced_resources {
                index.push_str(&format!("- [[{}]] [{}]\n", r.title, r.provenance));
            }
            result = result.replace("{resources:index}", &index);
        }

        // 3. Tools schema generation for processes in can_call
        if result.contains("{tools}") {
            let mut tools_text = String::new();
            for proc_name in can_call {
                if let Some(proc) = config.processes.iter().find(|p| &p.name == proc_name) {
                    tools_text.push_str(&format!("Tool: {}\nDescription: {}\n", proc.name, proc.description));

                    if let Some(props) = proc.parameters.get("properties").and_then(|p| p.as_object()) {
                        let required = proc.parameters.get("required")
                            .and_then(|r| r.as_array())
                            .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>())
                            .unwrap_or_default();

                        tools_text.push_str("Arguments:\n");
                        for (arg_name, arg_val) in props {
                            let arg_type = arg_val.get("type").and_then(|t| t.as_str()).unwrap_or("string");
                            let req_str = if required.contains(&arg_name.as_str()) { "required" } else { "optional" };
                            let desc = arg_val.get("description").and_then(|d| d.as_str()).unwrap_or("");
                            tools_text.push_str(&format!("  - {} ({}, {}): {}\n", arg_name, arg_type, req_str, desc));
                        }
                    }

                    if let Some(ref ex) = proc.example {
                        tools_text.push_str(&format!("Example:\n  <tool_call>\n  {}\n  </tool_call>\n", ex));
                    }
                    tools_text.push('\n');
                }
            }
            result = result.replace("{tools}", &tools_text);
        }

        // 4. Snippet injections: {snippet:<name>}
        while let Some(start) = result.find("{snippet:") {
            if let Some(end) = result[start..].find('}') {
                let token = &result[start..start + end + 1];
                let name = &token[9..token.len() - 1];

                let candidates = [
                    config.snippets_dir.join(name),
                    config.snippets_dir.join(format!("{}.snippet", name)),
                    config.snippets_dir.join(format!("{}.md", name)),
                    config.snippets_dir.join(format!("{}.prompt", name)),
                ];

                let content = candidates
                    .iter()
                    .find(|p| p.exists())
                    .and_then(|p| std::fs::read_to_string(p).ok())
                    .unwrap_or_else(|| format!("<!-- Missing snippet: {:?} -->", config.snippets_dir.join(name)));

                result = result.replace(token, &content);
            } else {
                break;
            }
        }

        // 5. Extracted tags: {extracted:<name>}
        while let Some(start) = result.find("{extracted:") {
            if let Some(end) = result[start..].find('}') {
                let token = &result[start..start + end + 1];
                let ext_name = &token[11..token.len() - 1];
                let matching = state
                    .extractions
                    .iter()
                    .filter(|e| e.extractor == ext_name)
                    .map(|e| e.payload.as_str())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                result = result.replace(token, &matching);
            } else {
                break;
            }
        }

        result
    }
}
