# Token-Efficient Coding Rules

- Read only files directly relevant to the task.
- Use rg and git diff to locate relevant code.
- Avoid full repository scans unless necessary.
- Avoid reading node_modules, dist, build, target, .git, caches and binary model files unless required.
- Read specific line ranges in large files.
- Reuse previously collected context.
- Avoid redundant tool calls and analysis.
- Prefer minimal, targeted patches.
- Do not modify unrelated code.
- Keep terminal output concise.
- Run targeted tests first.
- Expand validation when necessary.
- Do not install unnecessary dependencies.
- Avoid lengthy plans for simple tasks.
- Keep final responses concise.
- Report changed files, tests and issues.
- Preserve correctness and security.
