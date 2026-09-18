# llm process wireframe

llm_process:
- archetype: "llm"
- role: text generation, semantic emission, and invocation request generator
- config:
  - endpoint: string # e.g. "http://localhost:8080/v1/completions"
  - context_assembler: string # template recipe with insertion holes
  - stop_tokens[]: string # e.g. ["<|im_end|>", "\n\n@grass"]
  - temperature: f32

runtime_inputs:
- state: State # snapshot of current session state
- config: Config # access to system prompts and tool schemas
- interrupt_rx: tokio::sync::watch::Receiver<bool> # abort signal (from user action)

execution_loop:
- phase 1 (compile):
    call context_assembler::compile(template, state, config)
    yields raw prompt: string
- phase 2 (stream via tokio::select!):
    POST to endpoint with {"prompt": prompt, "stream": true, "stop": stop_tokens}
    acquire HTTP SSE chunk stream
    loop:
      tokio::select!:
        - interrupt_rx fires:
            drop HTTP stream (triggers EPIPE on server to halt GPU slot)
            set process_instance.status = Interrupted
            break
        - stream yields token:
            append token to state.process_instances[id].trace
        - stream terminates (EOF or stop token):
            set process_instance.status = Completed
            break

post_generation (handled by Core when status == Completed):
- semantic extraction:
    extract <|inferred|>, <|hypothesis|>, answers from instance.trace
    patch/append directly into state.sheet
    mark state.sheet dirty for disk persistence
- invocation extraction:
    scan instance.trace for `<tool_call>{"name": ..., "arguments": ...}</tool_call>` blocks
    parse JSON payload: {"name": string, "arguments": map}
    mint invocation and insert into state.invocations (origin: process)
    v1 execution: lookups auto-run into state.referenced_resources; mutating tools wait for tau approval; next LLM turn triggered via TUI
