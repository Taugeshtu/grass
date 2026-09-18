# bash process wireframe (stub)

bash_process:
- archetype: "bash"
- safety: dangerous (policy engine requires explicit tau approval)
- status: IN_DESIGN (cooking on Tower)

deepseek_design_task:
- task_file: "work/bash_tool_design.md"
- remote_host: "tower" (100.64.0.3)
- active_tmux_session: "dsv4f-bash-design" # NOTE: kill after completion!
- live_response_log: "tower:~/10_PROJECTS/MacroAI/work/bash_tool_design_response.md"

core_concerns_under_review:
- execution model (one-shot subshell vs persistent session)
- interactive prompt detection (preventing hangs on [y/n]/sudo)
- process tree termination (SIGTERM -> SIGKILL on process group)
- context pressure (head/tail truncation of large stdout)
