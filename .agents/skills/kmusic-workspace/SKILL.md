---
name: kmusic-workspace
description: Entry-point skill for all KMusic sessions. Loads ROADMAP.md context, enforces KMusic's security invariants (official music.youtube.com in WebView2, no InnerTube, no cookie extraction, CSS-only Vencord-style themes, no auto-updater), and pulls in companion Rust/security skills from the workspace.
---

# KMusic Workspace Guide

Always read this skill first when starting a new conversation in `C:\Users\viros\Downloads\KMusic`.

## 1. Session Bootstrap Checklist

1. **Read `ROADMAP.md`** at the repository root to understand the current phase, completed milestones, and next planned features.
2. **Respect the local toolchain constraints:**
   - Local environment is Windows + PowerShell 5.1 + Git + Python 3 + Node.js + authenticated `gh` CLI (`C:\Program Files\GitHub CLI\gh.exe`).
   - `rustc`, `cargo`, `pnpm`, and MSVC Build Tools are **not** installed locally.
   - All Rust formatting (`cargo fmt --all --check` with `rustfmt.toml`: `max_width = 100`, `use_small_heuristics = "Max"`), tests (`cargo test --all`), `clippy`, `cargo audit`, and Windows `.exe` builds run on **GitHub Actions** (`.github/workflows/`), monitored locally via `gh`.
3. **Check companion skills in `.agents/skills/`:**
   - If any of the companion skills listed below are missing locally (e.g., on a fresh clone), run `powershell -ExecutionPolicy Bypass -File .\scripts\sync-skills.ps1` in PowerShell to pull them from `C:\Users\viros\Downloads\Limusic\.agents\skills` and keep them excluded in `.git/info/exclude`.

## 2. Non-Negotiable Architecture & Security Invariants

- **Official Web Client Only:** Load only `https://music.youtube.com/` inside Tauri's WebView2. Never re-introduce InnerTube API clients, PoToken/BotGuard bypasses, or `libmpv` decoding.
- **Zero Credential Extraction:** Never read, copy, export, or store Google cookies or account tokens in SQLite or custom files. Let WebView2 manage its isolated session directly.
- **Strict IPC Origin Guard:** Every `#[tauri::command]` exposed to the WebView (`kmusic_*`) must verify `webview.url()` host is strictly `music.youtube.com`.
- **Vencord-Style CSS-Only Themes:** Themes in `themes/*.css` and `quick.css` must remain pure CSS (size-bounded, non-recursive filename checks rejecting `..` or path separators). Never inject arbitrary JS from theme files or remote URLs.
- **No Auto-Updater:** Never add `tauri-plugin-updater`. Builds happen via `workflow_dispatch` in `.github/workflows/windows-build.yml` with `SHA256SUMS.txt`.
- **Opt-In Integrations:** Discord Rich Presence (`discord_rpc_enabled`) and any future integrations (scrobblers, global hotkeys, autostart) must default to `false`.

## 3. Companion Skills to Pull In When Relevant

Read the corresponding `SKILL.md` in `.agents/skills/<name>/SKILL.md` whenever your task touches that domain:

- **Rust & Tauri backend (`src-tauri/src/`):** `rust-pro`
- **JS bridge & CSS injection (`src-tauri/assets/bridge.js`, WebView boundaries):** `frontend-security-coder`
- **Tauri IPC commands, file/path guards, Discord IPC:** `backend-security-coder`
- **Threat modeling, new feature security review, capabilities:** `threat-modeling-expert` & `security-auditor`
- **Dependency, lockfile, and CI workflow changes:** `security-scanning-security-dependencies`, `security-scanning-security-hardening`, `sast-configuration`
- **Tokens/credentials handling (e.g., future opt-in scrobblers):** `secrets-management` & `auth-implementation-patterns`
