# ui wireframe (barebones v1 hud)

ui:
- role: renders 30 FPS snapshot from state_rx into terminal
- padding:
  - horizontal: 2 chars (left & right)
  - vertical: 1 line (top & bottom)

layout: # vertical split
1. header:
   - content: "@ " + state.workspace
   - height: 1 line

2. llm_trace_panel:
   - role: scrollable view of most recent LLM trace
   - word_wrap: true (Ratatui Paragraph with Wrap { trim: false } on word boundaries)
   - content: latest process_instance.trace text
   - height: flexible (fills ~60-70% space)

3. invocations_panel:
   - role: scrollable list of active and pending invocations (excludes settled)
   - filter: invocation.status != Settled
   - items: format as "[status] target_process: directive"
   - navigation: Up/Down arrow keys scroll view (passive for now)
   - height: flexible (fills ~25-30% space)

4. helper_bar:
   - content: "[Enter] Run   [Ctrl+C] Interrupt   [q] Quit"
   - height: 1 line

local_ui_state:
- trace_scroll: usize
- invocations_scroll: usize
