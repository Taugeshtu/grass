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
        resource_roots: Vec<PathBuf>,
        sheet_path: PathBuf,
    ) -> (CoreHandle, watch::Receiver<Arc<State>>) {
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
                        if !self.state.invocations.values().any(|inv| inv.content_hash == hash) {
                            new_invocations.push((hash, wire.clone(), m.payload.clone(), m.span));
                        }
                    }
                }
            }
        }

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
                if !self.state.referenced_resources.iter().any(|r| r.uri == uri) {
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
                            self.state.referenced_resources.push(ReferencedResource {
                                uri,
                                title: f.raw_path,
                                content: lines.join("\n"),
                                provenance: "disk".to_string(),
                            });
                        }
                    } else if let Ok(content) = std::fs::read_to_string(&path) {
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
                let inv_id = invocation_id;

                tokio::spawn(async move {
                    let args: processes::LookupArgs = if let Some(val) = input_args {
                        serde_json::from_value(val).unwrap_or(processes::LookupArgs {
                            target: ".".to_string(),
                            query: None,
                            radius: Some(5),
                        })
                    } else {
                        processes::LookupArgs {
                            target: directive.unwrap_or_else(|| ".".to_string()),
                            query: None,
                            radius: Some(5),
                        }
                    };

                    let res = processes::run_lookup(args, &workspace).await;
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
            }
            Ok(output) => {
                if target_process == "lookup" {
                    if let Some(inv) = self.state.invocations.get_mut(&invocation_id) {
                        inv.status = InvocationStatus::Settled;
                    }

                    let lookup_args = inv_cloned
                        .as_ref()
                        .and_then(|inv| inv.input_args.as_ref())
                        .and_then(|val| serde_json::from_value::<processes::LookupArgs>(val.clone()).ok());

                    let query = lookup_args.as_ref().and_then(|a| a.query.clone());
                    let target = lookup_args
                        .as_ref()
                        .map(|a| a.target.clone())
                        .or_else(|| inv_cloned.as_ref().and_then(|inv| inv.directive.clone()))
                        .unwrap_or_else(|| ".".to_string());

                    let text_to_append = if let Some(q) = query {
                        let radius = lookup_args.and_then(|a| a.radius).unwrap_or(5);
                        let body = if output.trim().is_empty() {
                            "[NOTHING FOUND]"
                        } else {
                            output.trim()
                        };
                        format!("search for {} with radius {}, results:\n{}\n", q, radius, body)
                    } else {
                        let path = self.state.workspace.join(&target);
                        let base_tag = format!("@{}", target.trim_end_matches('/'));
                        if self.state.sheet.contains(&base_tag) {
                            String::new()
                        } else if path.is_dir() {
                            if target.ends_with('/') {
                                format!("@{}", target)
                            } else {
                                format!("@{}/", target)
                            }
                        } else if let Ok(meta) = std::fs::metadata(&path) {
                            format!("@{} ({})", target, format_size(meta.len()))
                        } else {
                            format!("@{}", target)
                        }
                    };

                    if !text_to_append.is_empty() {
                        if !self.state.sheet.ends_with('\n') && !self.state.sheet.is_empty() {
                            self.state.sheet.push('\n');
                        }
                        self.state.sheet.push_str(&text_to_append);
                        if !self.state.sheet.ends_with('\n') {
                            self.state.sheet.push('\n');
                        }
                        let _ = std::fs::write(&self.state.sheet_path, &self.state.sheet);
                        self.extract_and_match_wires().await;
                    }
                } else if target_process == "patch" {
                    if let Some(inv) = self.state.invocations.get_mut(&invocation_id) {
                        inv.status = InvocationStatus::Settled;
                    }
                } else {
                    let trace = output;
                    let assertions = processes::extract_xml_tags(trace, "assertion");
                    let questions = processes::extract_xml_tags(trace, "question");
                    let calls = processes::extract_tool_calls(trace);

                    let mut sheet_appends = String::new();
                    for a in &assertions {
                        sheet_appends.push_str(&format!("!!qwen: {}\n", a));
                    }
                    for q in &questions {
                        sheet_appends.push_str(&format!("??qwen: {}\n", q));
                    }
                    if !sheet_appends.is_empty() {
                        if !self.state.sheet.ends_with('\n') && !self.state.sheet.is_empty() {
                            self.state.sheet.push('\n');
                        }
                        self.state.sheet.push_str(&sheet_appends);
                        let _ = std::fs::write(&self.state.sheet_path, &self.state.sheet);
                        self.extract_and_match_wires().await;
                    }

                    for call in &calls {
                        let hash = self.hash_content(&format!("{}{}", call.name, serde_json::to_string(&call.arguments).unwrap_or_default()));
                        let autorun = call.name == "lookup";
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

fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}


