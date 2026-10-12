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

#[test]
fn test_stash_replacement() {
    let unique = format!("grass_test_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    let temp_dir = std::env::temp_dir().join(unique);
    let grass_dir = temp_dir.join(".grass");
    std::fs::create_dir_all(&grass_dir).unwrap();
    let stash_path = grass_dir.join("stash.md");
    std::fs::write(&stash_path, "stash notes from cycle 1").unwrap();

    let state = State::new(
        temp_dir.clone(),
        vec![temp_dir.clone()],
        temp_dir.join("session.ass"),
    );
    let config = Config::load_from_file(Config::default_config_path()).expect("Failed to load config");

    let template = "Header\n{stash}\nFooter";
    let compiled = ContextAssembler::compile(template, &state, &config, None, &[]);
    assert_eq!(compiled, "Header\nstash notes from cycle 1\nFooter");

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_patch_wire_and_receipt_cycle() {
    let unique = format!("grass_test_cycle_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    let temp_dir = std::env::temp_dir().join(unique);
    let workspace = temp_dir.clone();
    let grass_dir = workspace.join(".grass");
    let patches_dir = grass_dir.join("patches");
    std::fs::create_dir_all(&patches_dir).unwrap();

    let target_file = workspace.join("foo.rs");
    std::fs::write(&target_file, "fn foo() {\n    old();\n}\n").unwrap();

    let patch_args = grass::processes::PatchArgs {
        target_file: "foo.rs".to_string(),
        target_content: "    old();".to_string(),
        replacement_content: "    new();".to_string(),
    };
    std::fs::write(patches_dir.join("p001.patch"), serde_json::to_string_pretty(&patch_args).unwrap()).unwrap();

    let sheet_path = workspace.join("session.ass");
    let initial_sheet = "@foo.rs\n??patch @p001.patch: (+1 | -1) @foo.rs\n";
    std::fs::write(&sheet_path, initial_sheet).unwrap();

    let config = Config::load_from_file(Config::default_config_path()).expect("Failed to load config");
    let (core_handle, state_rx) = grass::core::Core::spawn(
        config,
        workspace.clone(),
        vec![workspace.clone()],
        sheet_path.clone(),
    );

    core_handle.sheet_changed(initial_sheet.to_string()).await.unwrap();

    // Give core a tick to process
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    // Verify ??patch created a Pending invocation with autorun=false
    {
        let st = state_rx.borrow();
        let patch_inv = st.invocations.values().find(|i| i.target_process == "patch");
        assert!(patch_inv.is_some());
        assert_eq!(patch_inv.unwrap().autorun, false);
        assert_eq!(patch_inv.unwrap().status, grass::core::InvocationStatus::Pending);
    }

    // Now tau approves: changes ??patch to !!patch
    let approved_sheet = "@foo.rs\n!!patch @p001.patch: (+1 | -1) @foo.rs\n";
    core_handle.sheet_changed(approved_sheet.to_string()).await.unwrap();

    // Wait for patch to execute and settle
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    // Verify file on disk was patched
    let patched_content = std::fs::read_to_string(&target_file).unwrap();
    assert_eq!(patched_content, "fn foo() {\n    new();\n}\n");

    // Verify sheet mutated to //patch receipt
    let final_sheet = std::fs::read_to_string(&sheet_path).unwrap();
    assert!(final_sheet.contains("//patch p001.patch: (+1 | -1) @foo.rs"), "Final sheet was: {}", final_sheet);

    // Verify referenced_resources has the fresh content
    {
        let st = state_rx.borrow();
        let foo_res = st.referenced_resources.iter().find(|r| r.title == "foo.rs");
        assert!(foo_res.is_some());
        assert_eq!(foo_res.unwrap().content, "fn foo() {\n    new();\n}\n");
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}
