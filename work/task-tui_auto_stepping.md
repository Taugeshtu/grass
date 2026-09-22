# Task: TUI Auto-Stepping

- [[ui]], [[tui]], [[stepping]], [[workflow]]

## Goal
Allow the user to advance incremental work from the TUI with a single keystroke, without having to manually edit and re-save the sheet each step.

## Current Problem
The model takes "one small step at a time" to heart (which is good for focus). However, continuing along the same trajectory forces the user to switch to the editor, make a dummy edit or alter tags, and re-save `session.ass` for every incremental turn.

## Requirements
1. **TUI Hotkey (e.g. `Enter` or dedicated step key)**:
   - Re-triggers the active/last process on the current directive/sheet state.
   - Launches next incremental step directly from the TUI.
