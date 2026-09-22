# Dumb Bot Problem: Re-reading Already Present Folder

## Context & Prompt

Sheet:
```
So the project is about:

@architecture/

@coder need you to go look into arch folder and read inside
```

In `{resources}`, the model was already provided with the directory listing:
```
### architecture/ (file:///architecture/)
Provenance: disk
```
belief.md
belief_network.md
gap_hunter.md
objective_reaching.md
system_graph.md
```
```

Directive:
```
need you to go look into arch folder and read inside
```

## Expected
Bot notices `architecture/` directory listing is already present in `Referenced Resources`, selects files to inspect (e.g. `architecture/belief.md`), and emits tool calls to read individual files.

## Got
Bot reflexively attempts to re-list/read the folder:
```xml
<think>
The user wants me to look into the architecture folder and read the files inside. Let me start by listing the directory contents and then reading the files.
</think>

<tool_call>
{"tool": "lookup", "target": "architecture/"}
</parameter>
</tool_call>
```
