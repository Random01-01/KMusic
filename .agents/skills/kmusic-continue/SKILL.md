---
name: kmusic-continue
description: Triggered whenever the user asks to continue, resume, or advance KMusic development (e.g., "continua", "próxima fase", "retoma o KMusic"). Automatically loads ROADMAP/git/gh state, enforces all KMusic security invariants, pulls in relevant companion skills, monitors GitHub Actions CI, and updates ROADMAP.md.
---

# KMusic Session Auto-Bootstrap (`kmusic-continue`)

Use this skill immediately on short prompts like `"continua"`, `"próxima fase"`, or `"retoma"` so the user never has to paste a long handoff prompt.

## 1. Parallel Bootstrap (First Turn)

Run these together in your very first turn:
1. `read_file` on `ROADMAP.md` (source of truth for completed phases, last green commit/runs, and next `[ ]` milestone).
2. `run_command`: `git status -s; git log -n 3 --oneline; & "C:\Program Files\GitHub CLI\gh.exe" auth status`

Pick the next unchecked `[ ]` item in `ROADMAP.md` unless the user specifies otherwise.

## 2. Companion Skills (Load Only What You Touch)

Read `.agents/skills/<name>/SKILL.md` before editing files in that domain:
- `src-tauri/src/*.rs` -> `rust-pro`, `backend-security-coder`
- `src-tauri/assets/bridge.js`, `frontend/` -> `frontend-security-coder`
- New features, capabilities, or network/auth surfaces -> `threat-modeling-expert`, `security-auditor`
- `Cargo.toml`, `Cargo.lock`, `.github/workflows/` -> `security-scanning-security-dependencies`, `security-scanning-security-hardening`, `sast-configuration`

If a needed companion skill is missing locally, run:
`powershell -ExecutionPolicy Bypass -File .\scripts\sync-skills.ps1`

## 3. Non-Negotiable Security Invariants

- **Official Web Client Only:** Load only `https://music.youtube.com/` in WebView2. Never use InnerTube, PoToken/BotGuard bypasses, or `libmpv`.
- **Zero Credential Extraction:** Never read, copy, or store Google cookies/tokens.
- **Strict IPC Guards:** Every `#[tauri::command]` must verify `webview.label()` and `webview.url()` (`https://music.youtube.com/` for `"main"`, `tauri://localhost` or `http(s)://tauri.localhost` for `"themes"`).
- **CSS-Only Themes:** Pure CSS in `themes/*.css` + `quick.css` (`512 KiB` max, reject `..`/`/`/`\`); never inject arbitrary JS from themes.
- **No Auto-Updater:** Never add `tauri-plugin-updater`. Releases use `.github/workflows/windows-build.yml` with `SHA256SUMS.txt`.
- **Opt-In Integrations:** Integrations (`discord_rpc_enabled`, `global_media_shortcuts_enabled`, `adaptive_colors_enabled`, `autostart`, scrobblers, etc.) must default to `false`.

## 4. Windows Environment & Verification

- **Shell:** PowerShell 5.1 (`;` not `&&`).
- **No local Rust toolchain:** Write code conforming to `rustfmt.toml` (`max_width = 100`, `use_small_heuristics = "Max"`) and `src-tauri/Cargo.toml` MSRV (`rust-version = "1.80"`, e.g. avoid `Option::is_none_or`).
- **Local JS check:** `node --check src-tauri/assets/bridge.js` and `node --check frontend/themes.js` whenever modified.
- **CI monitoring:** After pushing, check `& "C:\Program Files\GitHub CLI\gh.exe" run list --limit 5` and watch with `& "C:\Program Files\GitHub CLI\gh.exe" run watch <run-id> --exit-status` for `Checks` (`Format check`, `Unit tests`, `Clippy`) and `Security audit` (when `Cargo.toml`/`Cargo.lock` changes). Fix any failures until 100% green.

## 5. Mandatory Session Closeout

Before finishing:
1. Ensure code changes are committed, pushed, and CI is 100% green.
2. Update `ROADMAP.md`: mark the finished item `[x]`, document the green commit SHA and CI run IDs (`Checks` and `Security audit` if run), and name the next `[ ]` phase clearly.
3. Commit and push `ROADMAP.md`, and verify the resulting `Checks` run passes.
