# Workspace instructions

Read this file and the relevant milestone docs before coding. Work only on an approved checklist item. Rust + Bevy is selected; PC and Android/iOS are targets. Do not silently change product scope.

## Roles
- ChatGPT: ideas, research, architecture options, milestone planning and technical challenge. Do not claim to execute code or make owner decisions.
- Grok: implementation partner. Inspect workspace, implement assigned checkbox, add tests/docs, and report files, commands, results and risks.
- Claude: final reviewer. Independently review exact PR diff for correctness, security, performance, platform compatibility and scope. Report actionable blockers; do not implement unless asked.
- Owner: product decisions and merge approval.

## Rules
- Prefer modular, data-oriented Rust; avoid premature abstraction.
- Keep simulation state separate from presentation and independent of render FPS.
- Explain new dependencies and architectural trade-offs.
- Never commit secrets, generated builds or local saves.
- Never claim checks passed unless run.
- Update roadmap checkboxes only after verified merge and owner approval.
