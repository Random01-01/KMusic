#!/usr/bin/env python3
"""Static security & architecture invariant checks for KMusic."""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

FORBIDDEN_CARGO_TERMS = ("tauri-plugin-updater", "libmpv", "innertube")
FORBIDDEN_CAPABILITY_PREFIXES = ("updater:", "shell:", "fs:", "http:")
FORBIDDEN_JS_PATTERNS = (
    ".innerHTML",
    ".outerHTML",
    "insertAdjacentHTML",
    "document.write",
    "eval(",
    "new Function",
)
OPT_IN_DEFAULTS = (
    "discord_rpc_enabled",
    "global_media_shortcuts_enabled",
    "adaptive_colors_enabled",
    "autostart_enabled",
    "lastfm_scrobbling_enabled",
    "listenbrainz_scrobbling_enabled",
    "theme_profiles_enabled",
)
PINNED_SHA_RE = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_./-]+@[0-9a-f]{40}$")


def read_text(rel: str) -> str:
    return (ROOT / rel).read_text(encoding="utf-8")


def check_no_updater_or_forbidden_crates(errors: list[str]) -> None:
    cargo_toml = read_text("src-tauri/Cargo.toml").lower()
    for term in FORBIDDEN_CARGO_TERMS:
        if term in cargo_toml:
            errors.append(f"src-tauri/Cargo.toml contains forbidden dependency term '{term}'")

    tauri_conf = json.loads(read_text("src-tauri/tauri.conf.json"))
    create_updater = tauri_conf.get("bundle", {}).get("createUpdaterArtifacts")
    if create_updater is not False:
        errors.append(
            "src-tauri/tauri.conf.json must set bundle.createUpdaterArtifacts = false"
        )


def check_capabilities(errors: list[str]) -> None:
    default_cap = json.loads(read_text("src-tauri/capabilities/default.json"))
    if default_cap.get("windows") != ["main"]:
        errors.append("capabilities/default.json must scope windows strictly to [\"main\"]")
    remote_urls = default_cap.get("remote", {}).get("urls")
    if remote_urls != ["https://music.youtube.com/*"]:
        errors.append(
            "capabilities/default.json must set remote.urls strictly to [\"https://music.youtube.com/*\"]"
        )
    for perm in default_cap.get("permissions", []):
        if isinstance(perm, str) and perm.startswith(FORBIDDEN_CAPABILITY_PREFIXES):
            errors.append(f"capabilities/default.json contains disallowed permission '{perm}'")

    themes_cap = json.loads(read_text("src-tauri/capabilities/themes.json"))
    if themes_cap.get("windows") != ["themes"]:
        errors.append("capabilities/themes.json must scope windows strictly to [\"themes\"]")
    if "remote" in themes_cap:
        errors.append("capabilities/themes.json must not define a 'remote' block")
    for perm in themes_cap.get("permissions", []):
        if isinstance(perm, str) and perm.startswith(FORBIDDEN_CAPABILITY_PREFIXES):
            errors.append(f"capabilities/themes.json contains disallowed permission '{perm}'")


def collect_ipc_commands(errors: list[str]) -> tuple[list[str], list[str]]:
    src_dir = ROOT / "src-tauri" / "src"
    cmd_marker = "#[tauri::command]"
    ytm_commands: list[str] = []
    themes_commands: list[str] = []

    for rs_path in sorted(src_dir.glob("*.rs")):
        text = rs_path.read_text(encoding="utf-8")
        pos = 0
        while True:
            idx = text.find(cmd_marker, pos)
            if idx == -1:
                break
            fn_match = re.search(r"\bfn\s+([A-Za-z0-9_]+)\s*\(", text[idx:])
            if not fn_match:
                errors.append(f"{rs_path.name}: #[tauri::command] not followed by fn")
                break
            fn_name = fn_match.group(1)
            body_start = text.find("{", idx + fn_match.end())
            if body_start == -1:
                errors.append(f"{rs_path.name}: could not find body for {fn_name}")
                break

            depth = 0
            in_string = False
            escape = False
            body_end = None
            for i in range(body_start, len(text)):
                ch = text[i]
                if escape:
                    escape = False
                    continue
                if in_string:
                    if ch == "\\":
                        escape = True
                    elif ch == '"':
                        in_string = False
                    continue
                if ch == '"':
                    in_string = True
                elif ch == "{":
                    depth += 1
                elif ch == "}":
                    depth -= 1
                    if depth == 0:
                        body_end = i
                        break

            if body_end is None:
                errors.append(f"{rs_path.name}: unterminated body for {fn_name}")
                break

            body = text[body_start : body_end + 1]
            has_ytm = "is_ytm_origin(&webview)" in body
            has_themes = "is_themes_window(&webview)" in body
            if not has_ytm and not has_themes:
                errors.append(
                    f"{rs_path.name}: #[tauri::command] '{fn_name}' missing origin guard "
                    "(is_ytm_origin(&webview) or is_themes_window(&webview))"
                )
            if has_ytm:
                ytm_commands.append(fn_name)
            if has_themes:
                themes_commands.append(fn_name)
            pos = body_end + 1

    if not ytm_commands and not themes_commands:
        errors.append("Expected at least one #[tauri::command] in src-tauri/src/*.rs")

    return ytm_commands, themes_commands


def check_app_manifest_acl_alignment(
    errors: list[str], ytm_commands: list[str], themes_commands: list[str]
) -> None:
    build_rs = read_text("src-tauri/build.rs")
    manifest_cmds = set(re.findall(r'"([A-Za-z0-9_]+)"', build_rs))
    if "AppManifest::new()" not in build_rs:
        errors.append("src-tauri/build.rs must configure AppManifest::new().commands(&[...])")

    default_cap = json.loads(read_text("src-tauri/capabilities/default.json"))
    themes_cap = json.loads(read_text("src-tauri/capabilities/themes.json"))
    default_perms = {p for p in default_cap.get("permissions", []) if isinstance(p, str)}
    themes_perms = {p for p in themes_cap.get("permissions", []) if isinstance(p, str)}

    for cmd in ytm_commands:
        if cmd not in manifest_cmds:
            errors.append(f"src-tauri/build.rs AppManifest missing command '{cmd}'")
        perm = f"allow-{cmd.replace('_', '-')}"
        if perm not in default_perms:
            errors.append(f"capabilities/default.json missing permission '{perm}'")
        if perm in themes_perms:
            errors.append(f"capabilities/themes.json must not include main command '{perm}'")

    for cmd in themes_commands:
        if cmd not in manifest_cmds:
            errors.append(f"src-tauri/build.rs AppManifest missing command '{cmd}'")
        perm = f"allow-{cmd.replace('_', '-')}"
        if perm not in themes_perms:
            errors.append(f"capabilities/themes.json missing permission '{perm}'")
        if perm in default_perms:
            errors.append(f"capabilities/default.json must not include themes command '{perm}'")


def check_frontend_xss_and_csp(errors: list[str]) -> None:
    themes_html = read_text("frontend/themes.html")
    csp_match = re.search(
        r'<meta\s+[^>]*http-equiv=["\']Content-Security-Policy["\'][^>]*'
        r'(?:content="([^"]+)"|content=\'([^\']+)\')',
        themes_html,
        re.IGNORECASE | re.DOTALL,
    )
    if not csp_match:
        errors.append("frontend/themes.html missing Content-Security-Policy meta tag")
    else:
        csp = csp_match.group(1) or csp_match.group(2) or ""
        if "default-src 'none'" not in csp or "script-src 'self'" not in csp:
            errors.append(
                "frontend/themes.html CSP must include \"default-src 'none'\" and \"script-src 'self'\""
            )
        if "unsafe-inline" in csp or "unsafe-eval" in csp:
            errors.append("frontend/themes.html CSP must not allow unsafe-inline or unsafe-eval")

    for js_rel in ("frontend/themes.js", "src-tauri/assets/bridge.js"):
        js_text = read_text(js_rel)
        for pattern in FORBIDDEN_JS_PATTERNS:
            if pattern in js_text:
                errors.append(f"{js_rel} contains forbidden unsafe sink/pattern '{pattern}'")


def check_opt_in_defaults(errors: list[str]) -> None:
    cfg_rs = read_text("src-tauri/src/config.rs")
    default_idx = cfg_rs.find("impl Default for AppConfig")
    if default_idx == -1:
        errors.append("src-tauri/src/config.rs missing 'impl Default for AppConfig'")
        return
    default_block = cfg_rs[default_idx : default_idx + 1200]
    for field in OPT_IN_DEFAULTS:
        if not re.search(rf"\b{re.escape(field)}\s*:\s*false\b", default_block):
            errors.append(
                f"src-tauri/src/config.rs AppConfig::default() must set {field}: false"
            )


def check_workflow_sha_pinning(errors: list[str]) -> None:
    wf_dir = ROOT / ".github" / "workflows"
    for wf_path in sorted(wf_dir.glob("*.yml")):
        for lineno, line in enumerate(wf_path.read_text(encoding="utf-8").splitlines(), 1):
            stripped = line.strip()
            if stripped.startswith("#"):
                continue
            match = re.match(r"^(?:-\s+)?uses:\s*([^\s#]+)", stripped)
            if not match:
                continue
            ref = match.group(1).strip("'\"")
            if not PINNED_SHA_RE.match(ref):
                errors.append(
                    f"{wf_path.relative_to(ROOT)}:{lineno}: action '{ref}' is not pinned to a 40-hex commit SHA"
                )


def main() -> int:
    errors: list[str] = []
    check_no_updater_or_forbidden_crates(errors)
    check_capabilities(errors)
    ytm_commands, themes_commands = collect_ipc_commands(errors)
    check_app_manifest_acl_alignment(errors, ytm_commands, themes_commands)
    check_frontend_xss_and_csp(errors)
    check_opt_in_defaults(errors)
    check_workflow_sha_pinning(errors)

    if errors:
        print("KMusic security invariant check FAILED:", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print("All KMusic security invariant checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
