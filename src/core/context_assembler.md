# context assembler wireframe

context_assembler:
- role: pure transform (compiles State and Config into prompt string)
- input:
  - template: string # recipe from process config with insertion holes
  - state: State # read-only snapshot of current session state
  - config: Config # access to system prompts library and tool schemas
  - active_trigger_name: optional<string> # tag that invoked this process
- output:
  - compiled_prompt: string # fully hydrated prompt for LLM

insertion_holes:
- {sheet}: full text of state.sheet
- {active_trigger}: directive text of the triggering tag
- {workspace}: path to state.workspace
- {resource_roots}: formatted list of state.resource_roots
- {resources}: rendered block of all state.referenced_resources (title, uri, provenance, body)
- {resources:index}: manifest of open resources without bodies
- {tools}: auto-rendered schemas for processes in caller's can_call[]
- {prompt:<filename>}: content of file from config.system_prompts_dir
- {extracted:<name>}: extractions from state.extractions filtered by extractor name

logic:
- scan template for '{...}' tokens
- replace each token with corresponding slice from State or Config
- deterministic and side-effect free: leaves State untouched
