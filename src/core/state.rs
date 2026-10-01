use std::collections::HashMap;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct State {
    pub workspace: PathBuf,
    pub resource_roots: Vec<PathBuf>,
    pub sheet_path: PathBuf,
    pub sheet: String,
    pub extractions: Vec<Extraction>,
    pub referenced_resources: Vec<ReferencedResource>,
    pub invocations: HashMap<u64, Invocation>,
}

impl State {
    pub fn new(workspace: PathBuf, resource_roots: Vec<PathBuf>, sheet_path: PathBuf) -> Self {
        Self {
            workspace,
            resource_roots,
            sheet_path,
            sheet: String::new(),
            extractions: Vec::new(),
            referenced_resources: Vec::new(),
            invocations: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Extraction {
    pub extractor: String,
    pub span: (usize, usize),
    pub payload: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReferencedResource {
    pub uri: String,
    pub title: String,
    pub content: String,
    pub provenance: String, // "disk", "sensory", "user", "inferred"
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum InvocationOrigin {
    Sheet,
    Process,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum InvocationStatus {
    Pending,
    Running,
    Settled,
    Rejected,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invocation {
    pub id: u64,
    pub content_hash: u64,
    pub origin: InvocationOrigin,
    pub target_process: String,
    pub shaper: Option<String>,
    pub autorun: bool,
    pub status: InvocationStatus,
    pub directive: Option<String>,
    pub input_args: Option<serde_json::Value>,
    pub sheet_span: Option<(usize, usize)>,
    pub trace: String,
    #[serde(default)]
    pub step_count: u32,
}
