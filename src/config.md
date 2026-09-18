# config wireframe

config:
- system_prompts_dir: path # folder holding prompt templates
- extractors[]: # configurable prefix/terminator scanners
  - name: string # e.g. "coder_tags", "hypotheses", "questions"
  - prefix: string # exact marker token, e.g. "@coder", "@oracle", "!!", "??"
  - terminators[]: string # boundary tokens, e.g. ["\n\n", "\n#"]
- wires[]: # routes matching extracted tags to processes
  - trigger: string # exact tag marker, e.g. "@coder"
    shaper: string # template recipe from system_prompts_dir
    process: string # target process handle
    autorun: bool # true = launch on sheet save; false = hold in TUI for tau
- processes[]:
  - name: string # unique handle (e.g. "coder", "bash_tool")
  - description: string # what it does; callers read this to know when to use it
  - parameters: schema # input shape expected from caller
  - can_call[]: string # names of processes this one is allowed to invoke
  - kind:
    - llm:
        model: string
        context_assembler: string # template recipe with insertion holes
    - lookup: {} # wraps Bondage tool_lookup logic
    - patch: {} # wraps Bondage tool_write search-and-replace
    - bash:
        command: optional<string> # preset command template or dynamic execution
