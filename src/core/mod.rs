pub mod state;
pub mod context_assembler;

use std::collections::{HashSet, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{mpsc, watch};

pub use state::*;
pub use context_assembler::ContextAssembler;
use crate::config::{Config, ProcessKind};
use crate::extractors;
use crate::processes;

#[derive(Debug)]
pub enum CoreCommand {
    SheetChanged { content: String },
    TriggerProcess { process_name: String, directive: Option<String> },
    ApproveInvocation { invocation_id: u64 },
    RejectInvocation { invocation_id: u64 },
    InterruptActive,
    SetWorkspace { path: PathBuf },
}

#[derive(Clone)]
pub struct CoreHandle {
    cmd_tx: mpsc::Sender<CoreCommand>,
}

impl CoreHandle {
    pub async fn sheet_changed(&self, content: String) -> Result<(), String> {
        self.cmd_tx
            .send(CoreCommand::SheetChanged { content })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn trigger_process(&self, process_name: String, directive: Option<String>) -> Result<(), String> {
        self.cmd_tx
            .send(CoreCommand::TriggerProcess { process_name, directive })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn approve_invocation(&self, invocation_id: u64) -> Result<(), String> {
        self.cmd_tx
            .send(CoreCommand::ApproveInvocation { invocation_id })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn reject_invocation(&self, invocation_id: u64) -> Result<(), String> {
        self.cmd_tx
            .send(CoreCommand::RejectInvocation { invocation_id })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn interrupt_active(&self) -> Result<(), String> {
        self.cmd_tx
            .send(CoreCommand::InterruptActive)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn set_workspace(&self, path: PathBuf) -> Result<(), String> {
        self.cmd_tx
            .send(CoreCommand::SetWorkspace { path })
            .await
            .map_err(|e| e.to_string())
    }
}

pub struct Core {
    state: State,
    config: Config,
    cmd_rx: mpsc::Receiver<CoreCommand>,
    state_tx: watch::Sender<Arc<State>>,
    chunk_rx: mpsc::Receiver<(u64, String)>,
    chunk_tx: mpsc::Sender<(u64, String)>,
    done_rx: mpsc::Receiver<(u64, Result<String, String>)>,
    done_tx: mpsc::Sender<(u64, Result<String, String>)>,
    active_interrupt_tx: Option<watch::Sender<bool>>,
    active_invocation_id: Option<u64>,
    next_id: u64,
}

impl Core {
    pub fn spawn(
        config: Config,
        workspace: PathBuf,
        mut resource_roots: Vec<PathBuf>,
        sheet_path: PathBuf,
    ) -> (CoreHandle, watch::Receiver<Arc<State>>) {
        let patches_dir = workspace.join(".grass").join("patches");
        let _ = std::fs::create_dir_all(&patches_dir);
        if !resource_roots.contains(&patches_dir) {
            resource_roots.push(patches_dir);
        }

        let (cmd_tx, cmd_rx) = mpsc::channel(64);
        let initial_state = Arc::new(State::new(workspace, resource_roots, sheet_path));
        let (state_tx, state_rx) = watch::channel(initial_state.clone());
        let (chunk_tx, chunk_rx) = mpsc::channel(128);
        let (done_tx, done_rx) = mpsc::channel(32);

        let mut core = Core {
            state: (*initial_state).clone(),
            config,
            cmd_rx,
            state_tx,
            chunk_rx,
            chunk_tx,
            done_rx,
            done_tx,
            active_interrupt_tx: None,
            active_invocation_id: None,
            next_id: 1,
        };

        tokio::spawn(async move {
            core.run().await;
        });

        (CoreHandle { cmd_tx }, state_rx)
    }

    pub async fn run(&mut self) {
        loop {
            tokio::select! {
                Some(cmd) = self.cmd_rx.recv() => {
                    self.handle_command(cmd).await;
                }
                Some((invocation_id, chunk)) = self.chunk_rx.recv() => {
                    if let Some(inv) = self.state.invocations.get_mut(&invocation_id) {
                        inv.trace.push_str(&chunk);
                        self.publish_state();
                    }
                }
                Some((invocation_id, result)) = self.done_rx.recv() => {
                    self.handle_invocation_completed(invocation_id, result).await;
                }
                else => break,
            }
        }
    }

    fn publish_state(&self) {
        let _ = self.state_tx.send_replace(Arc::new(self.state.clone()));
    }

    async fn handle_command(&mut self, cmd: CoreCommand) {
        match cmd {
            CoreCommand::SheetChanged { content } => {
                self.state.sheet = content;
                self.extract_and_match_wires().await;
                self.dispatch_pending().await;
                self.publish_state();
            }
            CoreCommand::TriggerProcess { process_name, directive } => {
                let hash = self.hash_content(&format!("{}:{:?}", process_name, directive));
                let id = self.next_id();
                self.state.invocations.insert(
                    id,
                    Invocation {
                        id,
                        content_hash: hash,
                        origin: InvocationOrigin::Sheet,
                        target_process: process_name,
                        shaper: None,
                        autorun: true,
                        status: InvocationStatus::Pending,
                        directive,
                        input_args: None,
                        sheet_span: None,
                        trace: String::new(),
                        step_count: 0,
                    },
                );
                self.dispatch_pending().await;
                self.publish_state();
            }
            CoreCommand::ApproveInvocation { invocation_id } => {
                if let Some(inv) = self.state.invocations.get_mut(&invocation_id) {
                    if inv.status == InvocationStatus::Pending {
                        inv.autorun = true;
                    }
                }
                self.dispatch_pending().await;
                self.publish_state();
            }
            CoreCommand::RejectInvocation { invocation_id } => {
                if let Some(inv) = self.state.invocations.get_mut(&invocation_id) {
                    inv.status = InvocationStatus::Rejected;
                }
                self.dispatch_pending().await;
                self.publish_state();
            }
            CoreCommand::InterruptActive => {
                if let Some(ref tx) = self.active_interrupt_tx {
                    let _ = tx.send(true);
                }
                if let Some(inv_id) = self.active_invocation_id {
                    if let Some(inv) = self.state.invocations.get_mut(&inv_id) {
                        inv.status = InvocationStatus::Interrupted;
                    }
                }
                self.active_interrupt_tx = None;
                self.active_invocation_id = None;
                self.publish_state();
            }
            CoreCommand::SetWorkspace { path } => {
                self.state.workspace = path;
                self.publish_state();
            }
        }
    }

    async fn extract_and_match_wires(&mut self) {
        self.state.extractions.clear();

        // 1. Tag extraction
        let mut new_invocations = Vec::new();
        let mut active_sheet_hashes = HashSet::new();

        for ext in &self.config.extractors {
            let matches = extractors::scan_tags(&self.state.sheet, &ext.prefix, &ext.terminators);
            for m in matches {
                self.state.extractions.push(Extraction {
                    extractor: ext.name.clone(),
                    span: m.span,
                    payload: m.payload.clone(),
                });

                // Match against wires
                for wire in &self.config.wires {
                    if wire.trigger == m.prefix {
                        let hash = self.hash_content(&format!("{}{}", m.prefix, m.payload));
                        active_sheet_hashes.insert(hash);
                        if !self.state.invocations.values().any(|inv| inv.content_hash == hash) {
                            new_invocations.push((hash, wire.clone(), m.payload.clone(), m.span));
                        }
                    }
                }
            }
        }

        self.state.invocations.retain(|_, inv| {
            if inv.origin == InvocationOrigin::Sheet && inv.status == InvocationStatus::Pending {
                active_sheet_hashes.contains(&inv.content_hash)
            } else {
                true
            }
        });

        for (hash, wire, payload, span) in new_invocations {
            let id = self.next_id();
            self.state.invocations.insert(
                id,
                Invocation {
                    id,
                    content_hash: hash,
                    origin: InvocationOrigin::Sheet,
                    target_process: wire.process.clone(),
                    shaper: Some(wire.shaper.clone()),
                    autorun: wire.autorun,
                    status: InvocationStatus::Pending,
                    directive: Some(payload),
                    input_args: None,
                    sheet_span: Some(span),
                    trace: String::new(),
                    step_count: 0,
                },
            );
        }

        // 2. File extraction
        let known_tags: Vec<&str> = self.config.extractors.iter().map(|e| e.prefix.as_str()).collect();
        let file_refs = extractors::scan_file_references(&self.state.sheet, &known_tags);
        let valid_uris: HashSet<String> = file_refs
            .iter()
            .map(|f| if f.raw_path.ends_with('/') { format!("dir://{}", f.raw_path) } else { format!("file://{}", f.raw_path) })
            .collect();
        self.state.referenced_resources.retain(|r| {
            if r.provenance == "disk" {
                valid_uris.contains(&r.uri)
            } else {
                true
            }
        });

        for f in file_refs {
            let path = self
                .state
                .resource_roots
                .iter()
                .map(|root| root.join(&f.raw_path))
                .find(|p| p.exists());

            if let Some(path) = path {
                let uri = if path.is_dir() { format!("dir://{}", f.raw_path) } else { format!("file://{}", f.raw_path) };
                let content = if path.is_dir() {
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
                        Some(lines.join("\n"))
                    } else {
                        None
                    }
                } else {
                    std::fs::read_to_string(&path).ok()
                };

                if let Some(content) = content {
                    if let Some(existing) = self.state.referenced_resources.iter_mut().find(|r| r.uri == uri) {
                        existing.content = content;
                    } else {
                        self.state.referenced_resources.push(ReferencedResource {
                            uri,
                            title: f.raw_path,
                            content,
                            provenance: "disk".to_string(),
                        });
                    }
                }
            }
        }
    }

    fn process_priority(&self, process_name: &str) -> u8 {
        if let Some(bp) = self.config.processes.iter().find(|p| p.name == process_name) {
            match bp.kind {
                ProcessKind::Lookup => 0,
                ProcessKind::Patch | ProcessKind::Bash { .. } => 1,
                ProcessKind::Llm { .. } => 2,
            }
        } else {
            match process_name {
                "lookup" => 0,
                "patch" | "bash" => 1,
                _ => 2,
            }
        }
    }

    async fn dispatch_pending(&mut self) {
        if self.active_invocation_id.is_some() {
            return;
        }

        let mut pending: Vec<(u8, u64, bool)> = self
            .state
            .invocations
            .values()
            .filter(|inv| inv.status == InvocationStatus::Pending)
            .map(|inv| {
                let prio = self.process_priority(&inv.target_process);
                (prio, inv.id, inv.autorun)
            })
            .collect();

        pending.sort_by_key(|&(prio, id, _)| (prio, id));

        for (_prio, id, autorun) in pending {
            if autorun {
                self.launch_invocation(id).await;
                break;
            } else {
                // Top priority pending invocation cannot auto-run (e.g. patch requiring manual approval).
                // Gate higher-cost invocations behind it.
                break;
            }
        }
    }

    async fn launch_invocation(&mut self, invocation_id: u64) {
        let (target_process, shaper, directive, input_args) = {
            let Some(inv) = self.state.invocations.get_mut(&invocation_id) else { return; };
            inv.status = InvocationStatus::Running;
            inv.step_count += 1;
            (
                inv.target_process.clone(),
                inv.shaper.clone(),
                inv.directive.clone(),
                inv.input_args.clone(),
            )
        };

        let Some(proc_bp) = self.config.processes.iter().find(|p| p.name == target_process).cloned() else {
            if let Some(inv) = self.state.invocations.get_mut(&invocation_id) {
                inv.status = InvocationStatus::Failed;
            }
            return;
        };

        self.active_invocation_id = Some(invocation_id);

        match proc_bp.kind {
            ProcessKind::Llm { endpoint, model, stop_tokens, temperature } => {
                let template = shaper.as_deref().unwrap_or("{sheet}");

                let prompt = ContextAssembler::compile(
                    template,
                    &self.state,
                    &self.config,
                    directive.as_deref(),
                    &proc_bp.can_call,
                );

                let (interrupt_tx, interrupt_rx) = watch::channel(false);
                self.active_interrupt_tx = Some(interrupt_tx);

                let chunk_tx = self.chunk_tx.clone();
                let done_tx = self.done_tx.clone();
                let inv_id = invocation_id;

                tokio::spawn(async move {
                    let (tok_tx, mut tok_rx) = mpsc::channel(64);
                    let fwd_inv_id = inv_id;
                    let fwd_chunk_tx = chunk_tx;

                    tokio::spawn(async move {
                        while let Some(chunk) = tok_rx.recv().await {
                            let _ = fwd_chunk_tx.send((fwd_inv_id, chunk)).await;
                        }
                    });

                    let res = processes::run_llm_stream(
                        &endpoint,
                        &model,
                        &prompt,
                        &stop_tokens,
                        temperature,
                        interrupt_rx,
                        tok_tx,
                    ).await;

                    let _ = done_tx.send((inv_id, res)).await;
                });
            }
            ProcessKind::Lookup => {
                let done_tx = self.done_tx.clone();
                let workspace = self.state.workspace.clone();
                let resource_roots = self.state.resource_roots.clone();
                let inv_id = invocation_id;

                tokio::spawn(async move {
                    let (directive_str, args_override) = if let Some(val) = input_args {
                        let parsed: Option<processes::LookupArgs> = serde_json::from_value(val).ok();
                        let dir = parsed.as_ref().map(|a| a.target.clone()).unwrap_or_default();
                        (dir, parsed)
                    } else {
                        (directive.unwrap_or_default(), None)
                    };

                    let outcome = processes::run_lookup(
                        &directive_str,
                        args_override,
                        &workspace,
                        &resource_roots,
                    ).await;

                    let is_success = outcome.is_success();
                    let replacement = outcome.to_sheet_replacement();
                    let res = if is_success { Ok(replacement) } else { Err(replacement) };
                    let _ = done_tx.send((inv_id, res)).await;
                });
            }
            ProcessKind::Patch => {
                let done_tx = self.done_tx.clone();
                let workspace = self.state.workspace.clone();
                let inv_id = invocation_id;

                tokio::spawn(async move {
                    if let Some(val) = input_args {
                        if let Ok(args) = serde_json::from_value::<processes::PatchArgs>(val) {
                            let res = processes::run_patch(args, &workspace).await;
                            let _ = done_tx.send((inv_id, res)).await;
                            return;
                        }
                    } else if let Some(ref dir) = directive {
                        let patch_file = dir
                            .split_whitespace()
                            .find(|t| t.starts_with('@') && t.trim_end_matches(':').ends_with(".patch"))
                            .map(|t| t.trim_start_matches('@').trim_end_matches(':'));

                        if let Some(name) = patch_file {
                            let patch_path = workspace.join(".grass").join("patches").join(name);
                            if let Ok(content) = std::fs::read_to_string(&patch_path) {
                                if let Ok(args) = serde_json::from_str::<processes::PatchArgs>(&content) {
                                    let res = processes::run_patch(args, &workspace).await;
                                    let _ = done_tx.send((inv_id, res)).await;
                                    return;
                                }
                            }
                        }
                    }
                    let _ = done_tx.send((inv_id, Err("Invalid arguments for patch".to_string()))).await;
                });
            }
            ProcessKind::Bash { .. } => {
                let done_tx = self.done_tx.clone();
                let inv_id = invocation_id;
                tokio::spawn(async move {
                    let _ = done_tx.send((inv_id, Err("Bash process not yet implemented".to_string()))).await;
                });
            }
        }
    }

    async fn handle_invocation_completed(&mut self, invocation_id: u64, result: Result<String, String>) {
        let inv_cloned = self.state.invocations.get(&invocation_id).cloned();
        let target_process = inv_cloned.as_ref().map(|i| i.target_process.clone()).unwrap_or_default();

        match &result {
            Err(err) => {
                if let Some(inv) = self.state.invocations.get_mut(&invocation_id) {
                    inv.status = InvocationStatus::Failed;
                    inv.trace.push_str(&format!("\n\n[ERROR: {}]\n", err));
                }

                if target_process == "lookup" {
                    let replaced = if let Some(ref dir) = inv_cloned.as_ref().and_then(|i| i.directive.as_ref()) {
                        let needle = format!("@lookup {}", dir);
                        if let Some(pos) = self.state.sheet.find(&needle) {
                            let line_end = self.state.sheet[pos..].find('\n').map(|p| pos + p).unwrap_or(self.state.sheet.len());
                            self.state.sheet.replace_range(pos..line_end, err);
                            true
                        } else {
                            false
                        }
                    } else if let Some((start, end)) = inv_cloned.as_ref().and_then(|i| i.sheet_span) {
                        if start <= end && end <= self.state.sheet.len() && self.state.sheet[start..].starts_with("@lookup") {
                            self.state.sheet.replace_range(start..end, err);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };

                    if !replaced {
                        if !self.state.sheet.ends_with('\n') && !self.state.sheet.is_empty() {
                            self.state.sheet.push('\n');
                        }
                        self.state.sheet.push_str(err);
                        if !self.state.sheet.ends_with('\n') {
                            self.state.sheet.push('\n');
                        }
                    }
                    let _ = std::fs::write(&self.state.sheet_path, &self.state.sheet);
                    self.extract_and_match_wires().await;
                } else if target_process == "patch" {
                    let replaced = if let Some(ref dir) = inv_cloned.as_ref().and_then(|i| i.directive.as_ref()) {
                        let needle = format!("!!patch {}", dir);
                        if let Some(pos) = self.state.sheet.find(&needle) {
                            let line_end = self.state.sheet[pos..].find('\n').map(|p| pos + p).unwrap_or(self.state.sheet.len());
                            let patch_name = dir
                                .split_whitespace()
                                .find(|t| t.contains(".patch"))
                                .map(|t| t.trim_start_matches('@').trim_end_matches(':'))
                                .unwrap_or("patch");
                            let fail_line = format!("//patch_failed {}: {}", patch_name, err);
                            self.state.sheet.replace_range(pos..line_end, &fail_line);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };

                    if replaced {
                        let _ = std::fs::write(&self.state.sheet_path, &self.state.sheet);
                        self.extract_and_match_wires().await;
                    }
                }
            }
            Ok(output) => {
                if target_process == "lookup" {
                    if let Some(inv) = self.state.invocations.get_mut(&invocation_id) {
                        inv.status = InvocationStatus::Settled;
                    }

                    let replaced = if let Some(ref dir) = inv_cloned.as_ref().and_then(|i| i.directive.as_ref()) {
                        let needle = format!("@lookup {}", dir);
                        if let Some(pos) = self.state.sheet.find(&needle) {
                            let line_end = self.state.sheet[pos..].find('\n').map(|p| pos + p).unwrap_or(self.state.sheet.len());
                            self.state.sheet.replace_range(pos..line_end, output);
                            true
                        } else {
                            false
                        }
                    } else if let Some((start, end)) = inv_cloned.as_ref().and_then(|i| i.sheet_span) {
                        if start <= end && end <= self.state.sheet.len() && self.state.sheet[start..].starts_with("@lookup") {
                            self.state.sheet.replace_range(start..end, output);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };

                    if !replaced {
                        if !self.state.sheet.ends_with('\n') && !self.state.sheet.is_empty() {
                            self.state.sheet.push('\n');
                        }
                        self.state.sheet.push_str(output);
                        if !self.state.sheet.ends_with('\n') {
                            self.state.sheet.push('\n');
                        }
                    }
                    let _ = std::fs::write(&self.state.sheet_path, &self.state.sheet);
                    self.extract_and_match_wires().await;
                } else if target_process == "patch" {
                    if let Some(inv) = self.state.invocations.get_mut(&invocation_id) {
                        inv.status = InvocationStatus::Settled;
                    }

                    let replaced = if let Some(ref dir) = inv_cloned.as_ref().and_then(|i| i.directive.as_ref()) {
                        let needle = format!("!!patch {}", dir);
                        if let Some(pos) = self.state.sheet.find(&needle) {
                            let line_end = self.state.sheet[pos..].find('\n').map(|p| pos + p).unwrap_or(self.state.sheet.len());
                            let receipt_tokens: Vec<String> = dir
                                .split_whitespace()
                                .map(|token| {
                                    if token.contains(".patch") {
                                        token.trim_start_matches('@').to_string()
                                    } else {
                                        token.to_string()
                                    }
                                })
                                .collect();
                            let receipt = format!("//patch {}", receipt_tokens.join(" "));
                            self.state.sheet.replace_range(pos..line_end, &receipt);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };

                    if replaced {
                        let _ = std::fs::write(&self.state.sheet_path, &self.state.sheet);
                    }
                    self.extract_and_match_wires().await;
                } else {
                    let trace = output;
                    let assertions = processes::extract_xml_tags(trace, "assertion");
                    let questions = processes::extract_xml_tags(trace, "question");
                    let code_blocks = processes::extract_code_blocks(trace);
                    let calls = processes::extract_tool_calls(trace);
                    let stashes = processes::extract_xml_tags(trace, "stash");

                    let stash_path = self.state.workspace.join(".grass").join("stash.md");
                    if let Some(s) = stashes.last() {
                        let _ = std::fs::write(&stash_path, s);
                    } else {
                        let _ = std::fs::write(&stash_path, "");
                    }

                    let mut sheet_appends = String::new();
                    for a in &assertions {
                        sheet_appends.push_str(&format!("!!qwen: {}\n", a));
                    }
                    for q in &questions {
                        sheet_appends.push_str(&format!("??qwen: {}\n", q));
                    }
                    for cb in &code_blocks {
                        sheet_appends.push_str(&format!("{}\n", cb));
                    }
                    for call in &calls {
                        if call.name == "lookup" {
                            let line = if let Ok(args) = serde_json::from_value::<processes::LookupArgs>(call.arguments.clone()) {
                                if let Some(ref q) = args.query {
                                    if let Some(r) = args.radius {
                                        format!("@lookup \"{}\" radius={} {}\n", q, r, args.target)
                                    } else {
                                        format!("@lookup \"{}\" {}\n", q, args.target)
                                    }
                                } else {
                                    format!("@lookup {}\n", args.target)
                                }
                            } else {
                                format!("@lookup {}\n", call.arguments)
                            };
                            sheet_appends.push_str(&line);
                        } else if call.name == "patch" {
                            if let Ok(args) = serde_json::from_value::<processes::PatchArgs>(call.arguments.clone()) {
                                let patches_dir = self.state.workspace.join(".grass").join("patches");
                                let _ = std::fs::create_dir_all(&patches_dir);

                                if let Some(dupe_name) = find_duplicate_patch(&patches_dir, &args) {
                                    sheet_appends.push_str(&format!("//patch_dupe {}\n", dupe_name));
                                } else {
                                    let patch_name = next_patch_name(&patches_dir);
                                    let patch_path = patches_dir.join(&patch_name);
                                    if let Ok(json_str) = serde_json::to_string_pretty(&args) {
                                        let _ = std::fs::write(&patch_path, json_str);
                                    }
                                    let (added, removed) = compute_line_hash_diff(&args.target_content, &args.replacement_content);
                                    sheet_appends.push_str(&format!(
                                        "??patch @{}: (+{} | -{}) @{}\n",
                                        patch_name, added, removed, args.target_file
                                    ));
                                }
                            }
                        } else {
                            let hash = self.hash_content(&format!("{}{}", call.name, serde_json::to_string(&call.arguments).unwrap_or_default()));
                            let autorun = false;
                            if !self.state.invocations.values().any(|inv| inv.content_hash == hash) {
                                let id = self.next_id();
                                self.state.invocations.insert(
                                    id,
                                    Invocation {
                                        id,
                                        content_hash: hash,
                                        origin: InvocationOrigin::Process,
                                        target_process: call.name.clone(),
                                        shaper: None,
                                        autorun,
                                        status: InvocationStatus::Pending,
                                        directive: None,
                                        input_args: Some(call.arguments.clone()),
                                        sheet_span: None,
                                        trace: String::new(),
                                        step_count: 0,
                                    },
                                );
                            }
                        }
                    }

                    if !sheet_appends.is_empty() {
                        if !self.state.sheet.ends_with('\n') && !self.state.sheet.is_empty() {
                            self.state.sheet.push('\n');
                        }
                        self.state.sheet.push_str(&sheet_appends);
                        let _ = std::fs::write(&self.state.sheet_path, &self.state.sheet);
                        self.extract_and_match_wires().await;
                    }

                    let is_done = calls.is_empty() || !questions.is_empty();

                    if is_done {
                        if let Some(inv) = self.state.invocations.get_mut(&invocation_id) {
                            inv.status = InvocationStatus::Settled;
                            if inv.origin == InvocationOrigin::Sheet {
                                if let Some((start, _)) = inv.sheet_span {
                                    let prefix = format!("@{}", inv.target_process);
                                    let done_prefix = format!("{}_done", prefix);
                                    if self.state.sheet[start..].starts_with(&prefix) {
                                        self.state.sheet.replace_range(start..start + prefix.len(), &done_prefix);
                                        let _ = std::fs::write(&self.state.sheet_path, &self.state.sheet);
                                    }
                                }
                            }
                        }
                    } else {
                        let limit = self
                            .config
                            .processes
                            .iter()
                            .find(|p| p.name == target_process)
                            .and_then(|p| p.autorun_limit)
                            .unwrap_or(10);

                        if let Some(inv) = self.state.invocations.get_mut(&invocation_id) {
                            if inv.step_count >= limit {
                                inv.status = InvocationStatus::Settled;
                                if inv.origin == InvocationOrigin::Sheet {
                                    if let Some((start, _)) = inv.sheet_span {
                                        let prefix = format!("@{}", inv.target_process);
                                        let limited_prefix = format!("{}_depth_limited", prefix);
                                        if self.state.sheet[start..].starts_with(&prefix) {
                                            self.state.sheet.replace_range(start..start + prefix.len(), &limited_prefix);
                                            let _ = std::fs::write(&self.state.sheet_path, &self.state.sheet);
                                        }
                                    }
                                }
                            } else {
                                inv.status = InvocationStatus::Pending;
                            }
                        }
                    }
                }
            }
        }

        self.active_interrupt_tx = None;
        self.active_invocation_id = None;
        self.dispatch_pending().await;
        self.publish_state();
    }

    fn hash_content(&self, input: &str) -> u64 {
        let mut hasher = DefaultHasher::new();
        input.hash(&mut hasher);
        hasher.finish()
    }

    fn next_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

fn compute_line_hash_diff(source: &str, replacement: &str) -> (usize, usize) {
    let hash_line = |line: &str| {
        let mut h = DefaultHasher::new();
        line.hash(&mut h);
        h.finish()
    };

    let source_set: HashSet<u64> = source.lines().map(hash_line).collect();
    let repl_set: HashSet<u64> = replacement.lines().map(hash_line).collect();

    let intersection = source_set.intersection(&repl_set).count();
    let added = repl_set.len().saturating_sub(intersection);
    let removed = source_set.len().saturating_sub(intersection);
    (added, removed)
}

fn next_patch_name(patches_dir: &std::path::Path) -> String {
    let mut max_id = 0;
    if let Ok(entries) = std::fs::read_dir(patches_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('p') && name.ends_with(".patch") {
                let num_part = &name[1..name.len() - 6];
                if let Ok(n) = num_part.parse::<u32>() {
                    max_id = max_id.max(n);
                }
            }
        }
    }
    format!("p{:03}.patch", max_id + 1)
}

fn find_duplicate_patch(patches_dir: &std::path::Path, args: &processes::PatchArgs) -> Option<String> {
    if let Ok(entries) = std::fs::read_dir(patches_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("patch") {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    if let Ok(existing) = serde_json::from_str::<processes::PatchArgs>(&content) {
                        if existing == *args {
                            return Some(entry.file_name().to_string_lossy().to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_line_hash_diff() {
        let source = "fn hello() {\n    world();\n}";
        let repl = "fn hello() {\n    new_world();\n    more();\n}";
        let (added, removed) = compute_line_hash_diff(source, repl);
        assert_eq!(added, 2);
        assert_eq!(removed, 1);
    }

    #[test]
    fn test_next_patch_name_and_dupe() {
        let unique = format!("grass_test_patch_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let temp_dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&temp_dir).unwrap();

        assert_eq!(next_patch_name(&temp_dir), "p001.patch");

        let patch_args = processes::PatchArgs {
            target_file: "src/main.rs".to_string(),
            target_content: "foo".to_string(),
            replacement_content: "bar".to_string(),
        };

        let p1 = temp_dir.join("p001.patch");
        std::fs::write(&p1, serde_json::to_string_pretty(&patch_args).unwrap()).unwrap();

        assert_eq!(next_patch_name(&temp_dir), "p002.patch");
        assert_eq!(find_duplicate_patch(&temp_dir, &patch_args), Some("p001.patch".to_string()));

        let different_args = processes::PatchArgs {
            target_file: "src/main.rs".to_string(),
            target_content: "other".to_string(),
            replacement_content: "bar".to_string(),
        };
        assert_eq!(find_duplicate_patch(&temp_dir, &different_args), None);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}


