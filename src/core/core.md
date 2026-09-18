# core actor wireframe

core:
- role: central conductor actor (owns State, drives reactor loop)
- concurrency:
  - actor task: listens on command_rx (tokio::sync::mpsc)
  - state broadcast: state_tx (tokio::sync::watch::Sender<Arc<State>>) for UI
  - reads: Config (read-only reference)

reactor_loop:
- on_sheet_changed(content):
  - update state.sheet
  - run extractors on state.sheet -> get tags (prefix, span, payload)
  - match tags against config.wires[]
  - for each match:
      mint id = hash(prefix + payload)
      if id not in state.invocations:
        insert invocation (status: Pending, autorun, shaper, sheet_span)
  - sweep state.invocations for (status == Pending && autorun == true) -> launch
  - publish_state()

- launch_invocation(invocation_id):
  - set invocation.status = Running
  - compile prompt via context_assembler (template = invocation.shaper)
  - spawn target process runner with prompt and interrupt channel
  - publish_state()

- on_process_completed(instance_id, result):
  - set associated invocation.status = Settled
  - if invocation.origin == sheet:
      rewrite tag on state.sheet at sheet_span (e.g. "@coder" -> "@coder_done")
      persist state.sheet to disk
  - enqueue child tool requests (lookup, patch, bash) into state.invocations
  - auto-launch safe child tools (lookup); hold gated ones (patch, bash)
  - publish_state()

- on_surface_command(cmd):
  - approve/reject invocation, trigger_process, interrupt, cancel, set_workspace
  - execute mutation, then publish_state()
