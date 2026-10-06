use std::path::PathBuf;
use grass::config::Config;
use grass::core::state::{ReferencedResource, State};
use grass::core::ContextAssembler;
use grass::extractors;

#[test]
fn test_cook_assembled_prompt_in_testbed() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let testbed_dir = manifest_dir.join("testbed");
    let sheet_path = testbed_dir.join("session.ass");
    let sheet_content = std::fs::read_to_string(&sheet_path).expect("Failed to read testbed/session.ass");

    let config_path = Config::default_config_path();
    let config = if config_path.exists() {
        Config::load_from_file(&config_path).expect("Failed to load user config")
    } else {
        panic!("Config file at {:?} not found", config_path);
    };

    let mut state = State::new(
        testbed_dir.clone(),
        vec![testbed_dir.clone()],
        sheet_path,
    );
    state.sheet = sheet_content;

    // Scan file references and populate referenced_resources
    let known_tags: Vec<&str> = config.extractors.iter().map(|e| e.prefix.as_str()).collect();
    let file_refs = extractors::scan_file_references(&state.sheet, &known_tags);

    for f in file_refs {
        let path = testbed_dir.join(&f.raw_path);
        if path.exists() {
            if path.is_dir() {
                if let Ok(entries) = std::fs::read_dir(&path) {
                    let mut lines = Vec::new();
                    for entry in entries.flatten() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.starts_with('.') || name == "target" || name == "node_modules" {
                            continue;
                        }
                        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                        lines.push(if is_dir { format!("{}/", name) } else { name });
                    }
                    lines.sort();
                    state.referenced_resources.push(ReferencedResource {
                        uri: format!("dir://{}", f.raw_path),
                        title: f.raw_path,
                        content: lines.join("\n"),
                        provenance: "disk".to_string(),
                    });
                }
            } else if let Ok(content) = std::fs::read_to_string(&path) {
                state.referenced_resources.push(ReferencedResource {
                    uri: format!("file://{}", f.raw_path),
                    title: f.raw_path,
                    content,
                    provenance: "disk".to_string(),
                });
            }
        }
    }

    let wire = config
        .wires
        .iter()
        .find(|w| w.trigger == "@coder")
        .expect("Wire for @coder not found");

    let proc_bp = config
        .processes
        .iter()
        .find(|p| p.name == wire.process)
        .expect("Process blueprint for wire not found");

    let directive = "investigate subfolder and summarize what is needed";
    let assembled = ContextAssembler::compile(
        &wire.shaper,
        &state,
        &config,
        Some(directive),
        &proc_bp.can_call,
    );

    let output_dir = testbed_dir.join("output");
    let _ = std::fs::create_dir_all(&output_dir);
    let output_file = output_dir.join("assembled_prompt.txt");
    std::fs::write(&output_file, &assembled).expect("Failed to write assembled prompt output");

    // Validations
    assert!(assembled.contains("Collaboration Scratchpad:"), "Prompt must contain Collaboration Scratchpad");
    assert!(assembled.contains("### [[subfolder/]]"), "Prompt must format directory as wikilink");
    assert!(assembled.contains("### [[subfolder/spec.md]]"), "Prompt must format file as wikilink");
    assert!(assembled.contains("Operating Procedure:"), "Prompt must include Operating Procedure");
    assert!(assembled.contains("Exploration Protocol:"), "Prompt must include Exploration Protocol");
    assert!(assembled.contains("Turn & Tool Protocol:"), "Prompt must include Turn & Tool Protocol");
}

#[tokio::test]
async fn test_lookup_wire_outcomes() {
    use grass::processes::lookup::run_lookup;

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let testbed_dir = manifest_dir.join("testbed");

    // 1. Success file
    let outcome = run_lookup("subfolder/spec.md", None, &testbed_dir, &[]).await;
    assert!(outcome.is_success());
    let rep = outcome.to_sheet_replacement();
    assert!(rep.starts_with("@subfolder/spec.md ("));

    // 2. Fail file
    let fail_outcome = run_lookup("subfolder/nonexistent.md", None, &testbed_dir, &[]).await;
    assert!(!fail_outcome.is_success());
    let fail_rep = fail_outcome.to_sheet_replacement();
    assert_eq!(
        fail_rep,
        "@lookup_fail subfolder/nonexistent.md\nfile not found in workspace or resource roots"
    );

    // 3. Malformed syntax
    let bad_outcome = run_lookup("\"unclosed quote", None, &testbed_dir, &[]).await;
    assert!(!bad_outcome.is_success());
    let bad_rep = bad_outcome.to_sheet_replacement();
    assert!(bad_rep.starts_with("@lookup_fail \"unclosed quote\nmalformed arguments:"));
}

#[test]
fn test_multi_lookup_tag_scan() {
    let mut sheet = "@lookup /home/tau/10_PROJECTS/nixOS/layout.md\n@lookup /home/tau/10_PROJECTS/nixOS/nixOS_config/modules/\n".to_string();
    let matches = grass::extractors::scan_tags(&sheet, "@lookup", &["\n".to_string()]);
    assert_eq!(matches.len(), 2);

    for m in &matches {
        let needle = format!("@lookup {}", m.payload);
        if let Some(pos) = sheet.find(&needle) {
            let line_end = sheet[pos..].find('\n').map(|p| pos + p).unwrap_or(sheet.len());
            let replacement = if m.payload.ends_with('/') {
                format!("@{}", m.payload)
            } else {
                format!("@{} (9.3 KB)", m.payload)
            };
            sheet.replace_range(pos..line_end, &replacement);
        }
    }

    assert_eq!(
        sheet,
        "@/home/tau/10_PROJECTS/nixOS/layout.md (9.3 KB)\n@/home/tau/10_PROJECTS/nixOS/nixOS_config/modules/\n"
    );
}
