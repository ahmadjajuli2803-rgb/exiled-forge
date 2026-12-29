#!/usr/bin/env python3
"""Black-box validator for Exiled Forge offline compliance, bincode pin, lints, and crates."""

from __future__ import annotations

import argparse
import json
import re
import sys
import tomllib
from pathlib import Path
from typing import Any

DEFAULT_ROOT = Path(__file__).resolve().parents[2]

STRICT_NETWORK_CRATES = {
    "reqwest",
    "ureq",
    "hyper",
    "tokio",
    "surf",
    "isahc",
    "tungstenite",
    "curl",
}
TELEMETRY_AND_NET_CRATES = {
    "sentry",
    "opentelemetry",
    "renet",
    "lightyear",
}
BANNED_TOML_CRATES = STRICT_NETWORK_CRATES | TELEMETRY_AND_NET_CRATES | {"web-sys"}
BANNED_LOCK_CRATES = STRICT_NETWORK_CRATES | TELEMETRY_AND_NET_CRATES | {"rustls", "native-tls"}
BANNED_BEVY_FEATURES = {"http", "https"}
BEVY_ECOSYSTEM_CRATES = {"bevy", "bevy-winit", "bevy-render", "bevy-asset"}

BANNED_SOURCE_PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    ("std_net_tcp_stream", re.compile(r"\bstd\s*::\s*net\s*::\s*TcpStream\b")),
    ("std_net_tcp_listener", re.compile(r"\bstd\s*::\s*net\s*::\s*TcpListener\b")),
    ("std_net_udp_socket", re.compile(r"\bstd\s*::\s*net\s*::\s*UdpSocket\b")),
    (
        "std_net_grouped_import",
        re.compile(r"\bstd\s*::\s*net\s*::\s*\{[^}]*\b(TcpStream|TcpListener|UdpSocket)\b"),
    ),
    ("tcp_stream_connect", re.compile(r"\bTcpStream\s*::\s*connect\b")),
    ("udp_socket_bind", re.compile(r"\bUdpSocket\s*::\s*bind\b")),
    ("tcp_listener_bind", re.compile(r"\bTcpListener\s*::\s*bind\b")),
    (
        "banned_crate_use",
        re.compile(
            r"\buse\s+(?:reqwest|ureq|hyper|tokio|surf|isahc|tungstenite|curl|sentry|opentelemetry|renet|lightyear)\b"
        ),
    ),
    ("remote_http_url", re.compile(r'"https?://[^"]+"')),
]

UNSAFE_ALLOW_RE = re.compile(r"#!?\[\s*(?:allow|expect)\s*\([^]]*\bunsafe_code\b")


def normalize_crate(name: str) -> str:
    return name.strip().lower().replace("_", "-")


def strip_rust_comments(text: str) -> str:
    """Strip Rust // and nested /* */ comments while preserving string literals and line breaks."""
    out: list[str] = []
    n = len(text)
    i = 0
    while i < n:
        ch = text[i]
        # Line comment
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            i += 2
            while i < n and text[i] != "\n":
                out.append(" ")
                i += 1
            continue
        # Nested block comment
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            depth = 1
            out.append("  ")
            i += 2
            while i < n and depth > 0:
                if text[i] == "/" and i + 1 < n and text[i + 1] == "*":
                    depth += 1
                    out.append("  ")
                    i += 2
                elif text[i] == "*" and i + 1 < n and text[i + 1] == "/":
                    depth -= 1
                    out.append("  ")
                    i += 2
                else:
                    out.append("\n" if text[i] == "\n" else " ")
                    i += 1
            continue
        # Raw strings: r"...", r#"..."#, br#"..."#, cr#"..."#
        raw_start = None
        if ch == "r":
            raw_start = i
        elif ch in ("b", "c") and i + 1 < n and text[i + 1] == "r":
            raw_start = i + 1
        if raw_start is not None:
            j = raw_start + 1
            while j < n and text[j] == "#":
                j += 1
            if j < n and text[j] == '"':
                hashes = j - (raw_start + 1)
                closing = '"' + ("#" * hashes)
                end_idx = text.find(closing, j + 1)
                if end_idx == -1:
                    out.append(text[i:])
                    break
                end_pos = end_idx + len(closing)
                out.append(text[i:end_pos])
                i = end_pos
                continue
        # Normal / byte / C string literal
        if ch == '"' or (ch in ("b", "c") and i + 1 < n and text[i + 1] == '"'):
            if ch != '"':
                out.append(ch)
                i += 1
            out.append('"')
            i += 1
            while i < n:
                c = text[i]
                out.append(c)
                if c == "\\" and i + 1 < n:
                    out.append(text[i + 1])
                    i += 2
                    continue
                i += 1
                if c == '"':
                    break
            continue
        # Char literal vs lifetime ('a / 'static)
        if ch == "'":
            if i + 2 < n and text[i + 1] == "\\":
                k = i + 2
                while k < n and text[k] != "'" and text[k] != "\n" and (k - i) <= 12:
                    k += 1
                if k < n and text[k] == "'":
                    out.append(text[i : k + 1])
                    i = k + 1
                    continue
            elif i + 2 < n and text[i + 1] != "'" and text[i + 1] != "\n" and text[i + 2] == "'":
                out.append(text[i : i + 3])
                i += 3
                continue
        out.append(ch)
        i += 1
    return "".join(out)


def iter_dependency_tables(cargo_data: dict[str, Any]) -> list[tuple[str, dict[str, Any]]]:
    tables: list[tuple[str, dict[str, Any]]] = []
    for section in ("dependencies", "dev-dependencies", "build-dependencies"):
        tbl = cargo_data.get(section)
        if isinstance(tbl, dict):
            tables.append((section, tbl))
    ws = cargo_data.get("workspace")
    if isinstance(ws, dict) and isinstance(ws.get("dependencies"), dict):
        tables.append(("workspace.dependencies", ws["dependencies"]))
    targets = cargo_data.get("target")
    if isinstance(targets, dict):
        for cfg_key, cfg_val in targets.items():
            if not isinstance(cfg_val, dict):
                continue
            for section in ("dependencies", "dev-dependencies", "build-dependencies"):
                tbl = cfg_val.get(section)
                if isinstance(tbl, dict):
                    tables.append((f"target.{cfg_key}.{section}", tbl))
    return tables


def lint_level(entry: Any) -> str | None:
    if isinstance(entry, str):
        return entry.strip().lower()
    if isinstance(entry, dict) and isinstance(entry.get("level"), str):
        return entry["level"].strip().lower()
    return None


def resolve_lints_section(cargo_data: dict[str, Any], table_name: str) -> dict[str, Any]:
    lints = cargo_data.get("lints")
    if isinstance(lints, dict):
        if lints.get("workspace") is True:
            ws = cargo_data.get("workspace")
            if isinstance(ws, dict) and isinstance(ws.get("lints"), dict):
                section = ws["lints"].get(table_name)
                return section if isinstance(section, dict) else {}
        section = lints.get(table_name)
        if isinstance(section, dict):
            return section
    return {}


class ReportBuilder:
    def __init__(self, validator: str, root: Path, check: str) -> None:
        self.validator = validator
        self.root = root
        self.check = check
        self.checks: list[dict[str, Any]] = []
        self.metrics: dict[str, Any] = {}
        self.errors: list[str] = []

    def add(
        self,
        name: str,
        ok: bool,
        detail: str,
        evidence: dict[str, Any] | None = None,
    ) -> bool:
        self.checks.append(
            {
                "name": name,
                "ok": ok,
                "detail": detail,
                "evidence": evidence if evidence is not None else {},
            }
        )
        if not ok:
            self.errors.append(f"{name}: {detail}")
        return ok

    def to_dict(self) -> dict[str, Any]:
        overall_ok = bool(self.checks) and all(c["ok"] for c in self.checks) and not self.errors
        return {
            "ok": overall_ok,
            "validator": self.validator,
            "root": str(self.root),
            "check": self.check,
            "checks": self.checks,
            "metrics": self.metrics,
            "errors": self.errors,
        }


def parse_cargo_toml(root: Path, report: ReportBuilder) -> dict[str, Any] | None:
    cargo_path = root / "Cargo.toml"
    if not cargo_path.is_file():
        report.add("cargo_toml_parse", False, f"Cargo.toml not found at {cargo_path}")
        return None
    try:
        data = tomllib.loads(cargo_path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as exc:
        report.add("cargo_toml_parse", False, f"failed to parse Cargo.toml: {exc}")
        return None
    pkg_name = ""
    if isinstance(data.get("package"), dict) and isinstance(data["package"].get("name"), str):
        pkg_name = data["package"]["name"]
    report.add("cargo_toml_parse", True, "Cargo.toml parsed cleanly", {"package": pkg_name})
    return data


def check_manifest_banned(cargo_data: dict[str, Any], report: ReportBuilder) -> None:
    hits: list[dict[str, Any]] = []
    bevy_bad_features: list[dict[str, Any]] = []
    for table_name, deps in iter_dependency_tables(cargo_data):
        for dep_key, dep_spec in deps.items():
            norm_key = normalize_crate(dep_key)
            pkg_override = (
                normalize_crate(dep_spec["package"])
                if isinstance(dep_spec, dict) and isinstance(dep_spec.get("package"), str)
                else None
            )
            if norm_key in BANNED_TOML_CRATES:
                hits.append({"table": table_name, "key": dep_key, "crate": norm_key})
            if pkg_override and pkg_override in BANNED_TOML_CRATES:
                hits.append({"table": table_name, "key": dep_key, "crate": pkg_override})
            if (norm_key == "bevy" or pkg_override == "bevy") and isinstance(dep_spec, dict):
                feats = dep_spec.get("features")
                if isinstance(feats, list):
                    bad = [f for f in feats if isinstance(f, str) and f.strip().lower() in BANNED_BEVY_FEATURES]
                    if bad:
                        bevy_bad_features.append({"table": table_name, "features": bad})

    if hits or bevy_bad_features:
        report.add(
            "cargo_toml_banned_crates",
            False,
            f"found {len(hits)} banned crate(s) and {len(bevy_bad_features)} banned bevy feature set(s)",
            {"banned_crates": hits, "banned_bevy_features": bevy_bad_features},
        )
    else:
        report.add(
            "cargo_toml_banned_crates",
            True,
            "zero network/telemetry/web-sys crates or bevy http/https features in Cargo.toml",
        )


def check_lockfile_banned(
    root: Path,
    cargo_data: dict[str, Any] | None,
    report: ReportBuilder,
    require_lockfile: bool,
) -> None:
    lock_path = root / "Cargo.lock"
    if not lock_path.is_file():
        if require_lockfile:
            report.add("cargo_lock_banned_crates", False, f"Cargo.lock not found at {lock_path}")
        else:
            report.add("cargo_lock_banned_crates", True, "Cargo.lock not present; skipped lockfile scan")
        return

    try:
        lock_data = tomllib.loads(lock_path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as exc:
        report.add("cargo_lock_banned_crates", False, f"failed to parse Cargo.lock: {exc}")
        return

    packages = lock_data.get("package", [])
    if not isinstance(packages, list):
        report.add("cargo_lock_banned_crates", False, "Cargo.lock missing [[package]] array")
        return

    root_pkg = ""
    if cargo_data and isinstance(cargo_data.get("package"), dict):
        name_val = cargo_data["package"].get("name")
        if isinstance(name_val, str):
            root_pkg = normalize_crate(name_val)

    strict_hits: list[dict[str, Any]] = []
    has_web_sys = False
    has_bevy = False
    web_sys_parents: set[str] = set()

    for pkg in packages:
        if not isinstance(pkg, dict):
            continue
        raw_name = pkg.get("name")
        if not isinstance(raw_name, str):
            continue
        norm = normalize_crate(raw_name)
        version = pkg.get("version", "")
        if norm in BANNED_LOCK_CRATES:
            strict_hits.append({"name": raw_name, "version": version})
        if norm == "web-sys":
            has_web_sys = True
        if norm in BEVY_ECOSYSTEM_CRATES:
            has_bevy = True
        deps = pkg.get("dependencies", [])
        if isinstance(deps, list):
            for dep in deps:
                if isinstance(dep, str) and dep.strip():
                    dep_name = normalize_crate(dep.split()[0])
                    if dep_name == "web-sys":
                        web_sys_parents.add(norm)

    web_sys_error: str | None = None
    if has_web_sys:
        if root_pkg and root_pkg in web_sys_parents:
            web_sys_error = f"root crate '{root_pkg}' directly depends on web-sys"
        elif not web_sys_parents:
            web_sys_error = "web-sys appears in Cargo.lock with zero dependents (orphan)"
        elif not has_bevy:
            web_sys_error = "web-sys appears in Cargo.lock without any Bevy dependency"

    if strict_hits or web_sys_error:
        detail_parts = []
        if strict_hits:
            detail_parts.append(f"banned packages in Cargo.lock: {[h['name'] for h in strict_hits]}")
        if web_sys_error:
            detail_parts.append(web_sys_error)
        report.add(
            "cargo_lock_banned_crates",
            False,
            "; ".join(detail_parts),
            {"strict_hits": strict_hits, "web_sys_parents": sorted(web_sys_parents)},
        )
    else:
        ev: dict[str, Any] = {"packages_scanned": len(packages)}
        if has_web_sys:
            ev["wasm32_transitive_only_web_sys_parents"] = sorted(web_sys_parents)
        report.add(
            "cargo_lock_banned_crates",
            True,
            "zero banned network/TLS/telemetry crates in Cargo.lock",
            ev,
        )


def check_source_offline(root: Path, report: ReportBuilder) -> None:
    src_dir = root / "src"
    if not src_dir.is_dir():
        report.add("src_no_network_primitives", False, f"src directory not found at {src_dir}")
        return
    rs_files = sorted(src_dir.rglob("*.rs"))
    if not rs_files:
        report.add("src_no_network_primitives", False, f"no .rs source files found under {src_dir}")
        return

    hits: list[dict[str, Any]] = []
    for path in rs_files:
        try:
            raw = path.read_text(encoding="utf-8")
        except OSError as exc:
            report.add("src_no_network_primitives", False, f"failed reading {path}: {exc}")
            return
        stripped = strip_rust_comments(raw)
        rel = str(path.relative_to(root))
        for pattern_name, regex in BANNED_SOURCE_PATTERNS:
            for match in regex.finditer(stripped):
                line_no = stripped.count("\n", 0, match.start()) + 1
                hits.append(
                    {
                        "file": rel,
                        "line": line_no,
                        "rule": pattern_name,
                        "match": match.group(0),
                    }
                )

    report.metrics["rust_files_scanned"] = len(rs_files)
    if hits:
        report.add(
            "src_no_network_primitives",
            False,
            f"found {len(hits)} prohibited network primitive(s) in src/",
            {"hits": hits[:25]},
        )
    else:
        report.add(
            "src_no_network_primitives",
            True,
            f"scanned {len(rs_files)} Rust source file(s) with zero network primitives",
            {"files_scanned": len(rs_files)},
        )


def find_bincode_spec(cargo_data: dict[str, Any]) -> tuple[str | None, Any]:
    deps = cargo_data.get("dependencies")
    ws_deps = (
        cargo_data.get("workspace", {}).get("dependencies")
        if isinstance(cargo_data.get("workspace"), dict)
        else None
    )
    if isinstance(deps, dict):
        for key, spec in deps.items():
            is_bincode = normalize_crate(key) == "bincode" or (
                isinstance(spec, dict)
                and isinstance(spec.get("package"), str)
                and normalize_crate(spec["package"]) == "bincode"
            )
            if is_bincode:
                if isinstance(spec, dict) and spec.get("workspace") is True and isinstance(ws_deps, dict):
                    return key, ws_deps.get(key, ws_deps.get("bincode"))
                return key, spec
    return None, None


def check_bincode(root: Path, cargo_data: dict[str, Any], report: ReportBuilder) -> None:
    key, spec = find_bincode_spec(cargo_data)
    if key is None or spec is None:
        report.add("cargo_toml_bincode_pin", False, "bincode dependency not found in Cargo.toml [dependencies]")
    else:
        version = spec if isinstance(spec, str) else spec.get("version") if isinstance(spec, dict) else None
        if not isinstance(version, str) or version.strip() != "=2.0.1":
            report.add(
                "cargo_toml_bincode_pin",
                False,
                f"bincode must be pinned strictly to '=2.0.1', found {version!r}",
                {"key": key, "version": version},
            )
        else:
            features = spec.get("features") if isinstance(spec, dict) else None
            if isinstance(features, list) and "serde" not in features:
                report.add(
                    "cargo_toml_bincode_pin",
                    False,
                    "bincode dependency declares features without required 'serde' feature",
                    {"key": key, "version": version, "features": features},
                )
            else:
                report.add(
                    "cargo_toml_bincode_pin",
                    True,
                    "bincode is strictly pinned to '=2.0.1'",
                    {"key": key, "version": version, "features": features},
                )

    lock_path = root / "Cargo.lock"
    if not lock_path.is_file():
        report.add(
            "cargo_lock_bincode_version",
            True,
            "Cargo.lock not present; Cargo.toml '=2.0.1' pin checked",
        )
        return
    try:
        lock_data = tomllib.loads(lock_path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as exc:
        report.add("cargo_lock_bincode_version", False, f"failed to parse Cargo.lock: {exc}")
        return
    bincode_pkgs = [
        pkg
        for pkg in lock_data.get("package", [])
        if isinstance(pkg, dict)
        and isinstance(pkg.get("name"), str)
        and normalize_crate(pkg["name"]) == "bincode"
    ]
    versions = [pkg.get("version") for pkg in bincode_pkgs]
    if not bincode_pkgs or any(v != "2.0.1" for v in versions):
        report.add(
            "cargo_lock_bincode_version",
            False,
            f"Cargo.lock must resolve bincode exclusively to 2.0.1, found {versions}",
            {"versions": versions},
        )
    else:
        report.add(
            "cargo_lock_bincode_version",
            True,
            "Cargo.lock resolves bincode strictly to 2.0.1",
            {"versions": versions},
        )


def check_unsafe(root: Path, cargo_data: dict[str, Any], report: ReportBuilder) -> None:
    rust_lints = resolve_lints_section(cargo_data, "rust")
    level = lint_level(rust_lints.get("unsafe_code"))
    if level != "deny":
        report.add(
            "cargo_toml_unsafe_code_deny",
            False,
            f"[lints.rust] unsafe_code must be 'deny', found {level!r}",
            {"rust_lints": rust_lints},
        )
    else:
        report.add("cargo_toml_unsafe_code_deny", True, "[lints.rust] unsafe_code = 'deny' enforced")

    src_dir = root / "src"
    if not src_dir.is_dir():
        report.add("src_no_unsafe_allow_bypass", True, "src/ absent during manifest-only unsafe check")
        return
    rs_files = sorted(src_dir.rglob("*.rs"))
    bypasses: list[dict[str, Any]] = []
    for path in rs_files:
        try:
            stripped = strip_rust_comments(path.read_text(encoding="utf-8"))
        except OSError as exc:
            report.add("src_no_unsafe_allow_bypass", False, f"failed reading {path}: {exc}")
            return
        rel = str(path.relative_to(root))
        for match in UNSAFE_ALLOW_RE.finditer(stripped):
            line_no = stripped.count("\n", 0, match.start()) + 1
            bypasses.append({"file": rel, "line": line_no, "attr": match.group(0)})
    if bypasses:
        report.add(
            "src_no_unsafe_allow_bypass",
            False,
            f"found {len(bypasses)} unsafe_code allow/expect bypass attribute(s) in src/",
            {"bypasses": bypasses},
        )
    else:
        report.add(
            "src_no_unsafe_allow_bypass",
            True,
            f"zero unsafe_code allow/expect bypasses across {len(rs_files)} source file(s)",
        )


def check_lints_and_profiles(cargo_data: dict[str, Any], report: ReportBuilder) -> None:
    pkg = cargo_data.get("package")
    edition = pkg.get("edition") if isinstance(pkg, dict) else None
    rust_lints = resolve_lints_section(cargo_data, "rust")
    clippy_lints = resolve_lints_section(cargo_data, "clippy")
    cargo_lints = resolve_lints_section(cargo_data, "cargo")

    problems: list[str] = []
    if str(edition) != "2024":
        problems.append(f"edition must be '2024' (found {edition!r})")
    if lint_level(rust_lints.get("unsafe_code")) != "deny":
        problems.append("lints.rust.unsafe_code must be 'deny'")
    if lint_level(clippy_lints.get("unwrap_used")) != "deny":
        problems.append("lints.clippy.unwrap_used must be 'deny'")
    if lint_level(cargo_lints.get("unused_dependencies")) != "deny":
        problems.append("lints.cargo.unused_dependencies must be 'deny'")

    if problems:
        report.add("cargo_toml_rust_2024_and_lints", False, "; ".join(problems))
    else:
        report.add(
            "cargo_toml_rust_2024_and_lints",
            True,
            "edition 2024 and strict rust/clippy/cargo lints verified",
        )

    profile = cargo_data.get("profile")
    release = profile.get("release") if isinstance(profile, dict) else None
    rel_problems: list[str] = []
    if not isinstance(release, dict):
        rel_problems.append("missing [profile.release] table")
    else:
        lto = release.get("lto")
        if lto not in (True, "thin", "fat"):
            rel_problems.append(f"release.lto must be true/'thin'/'fat' (found {lto!r})")
        if release.get("codegen-units") != 1:
            rel_problems.append(
                f"release.codegen-units must be 1 (found {release.get('codegen-units')!r})"
            )
        if release.get("panic") != "abort":
            rel_problems.append(f"release.panic must be 'abort' (found {release.get('panic')!r})")
        strip = release.get("strip")
        if strip not in (True, "symbols", "debuginfo"):
            rel_problems.append(f"release.strip must be true/'symbols' (found {strip!r})")

    if rel_problems:
        report.add("cargo_toml_release_profile", False, "; ".join(rel_problems))
    else:
        report.add(
            "cargo_toml_release_profile",
            True,
            "[profile.release] enables lto, codegen-units=1, panic=abort, strip=true",
        )


def check_leafwing(cargo_data: dict[str, Any], report: ReportBuilder) -> None:
    found_spec: Any = None
    for table_name, deps in iter_dependency_tables(cargo_data):
        if "dependencies" not in table_name or "dev-" in table_name or "build-" in table_name:
            continue
        for key, spec in deps.items():
            norm = normalize_crate(key)
            pkg = (
                normalize_crate(spec["package"])
                if isinstance(spec, dict) and isinstance(spec.get("package"), str)
                else None
            )
            if norm == "leafwing-input-manager" or pkg == "leafwing-input-manager":
                found_spec = spec
                break
        if found_spec is not None:
            break
    if found_spec is None:
        report.add(
            "cargo_toml_leafwing_input_manager",
            False,
            "leafwing-input-manager not found in [dependencies]",
        )
    else:
        report.add(
            "cargo_toml_leafwing_input_manager",
            True,
            "leafwing-input-manager declared in [dependencies]",
            {"spec": found_spec},
        )


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Validate Exiled Forge offline & crate contracts.")
    parser.add_argument("--root", "--repo", dest="root", default=str(DEFAULT_ROOT), help="Repository root path")
    parser.add_argument(
        "--check",
        choices=[
            "all",
            "offline",
            "manifest",
            "lockfile",
            "source",
            "bincode",
            "unsafe",
            "lints-and-profiles",
            "leafwing",
        ],
        default="all",
        help="Sub-check group to execute",
    )
    parser.add_argument("--json", action="store_true", help="Emit JSON output (always enabled)")
    args = parser.parse_args(argv)

    root = Path(args.root).resolve()
    report = ReportBuilder("check_offline_and_crates", root, args.check)

    if args.check == "source":
        check_source_offline(root, report)
    else:
        cargo_data = parse_cargo_toml(root, report)
        if cargo_data is not None:
            if args.check == "manifest":
                check_manifest_banned(cargo_data, report)
            elif args.check == "lockfile":
                check_lockfile_banned(root, cargo_data, report, require_lockfile=True)
            elif args.check == "offline":
                check_manifest_banned(cargo_data, report)
                check_lockfile_banned(root, cargo_data, report, require_lockfile=False)
                check_source_offline(root, report)
            elif args.check == "bincode":
                check_bincode(root, cargo_data, report)
            elif args.check == "unsafe":
                check_unsafe(root, cargo_data, report)
            elif args.check == "lints-and-profiles":
                check_lints_and_profiles(cargo_data, report)
            elif args.check == "leafwing":
                check_leafwing(cargo_data, report)
            elif args.check == "all":
                check_manifest_banned(cargo_data, report)
                check_lockfile_banned(root, cargo_data, report, require_lockfile=False)
                check_source_offline(root, report)
                check_bincode(root, cargo_data, report)
                check_unsafe(root, cargo_data, report)

    payload = report.to_dict()
    print(json.dumps(payload, indent=2, sort_keys=True))
    return 0 if payload["ok"] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
