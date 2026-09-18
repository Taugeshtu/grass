# state wireframe

state:
- workspace: path # primary working directory for tools and bash execution
- resource_roots[]: path # allowed directories to pull/write resources
- sheet: string # raw session text (.ass notebook)
- extractions[]: # flat list of all tags scraped from sheet
  - extractor: string # name of extractor that matched
  - span: [start, end] # byte offsets in sheet
  - payload: string # tag text content
- referenced_resources[]: # external resources pulled into working memory
  - uri: string # e.g. "file:///src/lib.rs#L20-L50"
  - title: string # label for UI and model, e.g. "src/lib.rs (lines 20-50)"
  - content: string # text body
  - provenance: string # origin: "disk", "sensory", "user", "inferred"
- process_instances: map<instance_id, process_instance> # flat table of all runs
- invocations: map<invocation_id, invocation> # tracks active and pending actions

invocation:
- id: string # hash(trigger + payload) or tool call id
- origin: [sheet, process] # summoned by sheet tag or LLM tool call
- target_process: string # process to run
- shaper: optional<string> # template recipe to compile prompt (from wire)
- autorun: bool # inherited from wire, or toggled by tau in TUI
- status: [pending, running, settled, rejected, failed]
- directive: optional<string> # raw payload from sheet tag
- input_args: optional<map> # args if tool call
- sheet_span: optional<[start, end]> # byte range on sheet (to rewrite tag to @_done on settle)

process_instance:
- instance_id: string
- process_name: string # links back to blueprint in config
- status: [idle, running, waiting, settled, failed]
- trace[]: # streamed tokens, outputs, step events
