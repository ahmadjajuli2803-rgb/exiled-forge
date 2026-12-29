#!/usr/bin/env python3
"""Black-box validator for Exiled Forge CLI --validate-assets and --headless-smoke performance budgets."""

from __future__ import annotations

import argparse
import json
import math
import os
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

DEFAULT_ROOT = Path(__file__).resolve().parents[2]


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


def is_strict_int(val: Any) -> bool:
    return isinstance(val, int) and not isinstance(val, bool)


def is_strict_number(val: Any) -> bool:
    return isinstance(val, (int, float)) and not isinstance(val, bool) and math.isfinite(float(val))


def resolve_binary(root: Path, explicit_bin: str | None) -> tuple[Path | None, str | None]:
    if explicit_bin:
        candidate = Path(explicit_bin).resolve()
        if not candidate.is_file() or not os.access(candidate, os.X_OK):
            return None, f"explicit --bin path is missing or not executable: {candidate}"
        return candidate, None

    target_dir = Path(os.environ["CARGO_TARGET_DIR"]).resolve() if os.environ.get("CARGO_TARGET_DIR") else root / "target"
    for profile in ("release", "debug"):
        cand = target_dir / profile / "exiled-forge"
        if cand.is_file() and os.access(cand, os.X_OK):
            return cand, None

    cargo_toml = root / "Cargo.toml"
    if not cargo_toml.is_file():
        return None, f"Cargo.toml not found at {cargo_toml}; cannot locate or build exiled-forge binary"

    try:
        proc = subprocess.run(
            [
                "cargo",
                "build",
                "--manifest-path",
                str(cargo_toml),
                "--bin",
                "exiled-forge",
                "--message-format=json",
            ],
            cwd=str(root),
            capture_output=True,
            text=True,
            timeout=600,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return None, f"cargo build failed to run: {exc}"

    if proc.returncode != 0:
        return None, f"cargo build exited {proc.returncode}: {(proc.stderr or proc.stdout).strip()[:300]}"

    for line in proc.stdout.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if (
            msg.get("reason") == "compiler-artifact"
            and isinstance(msg.get("target"), dict)
            and msg["target"].get("name") == "exiled-forge"
            and isinstance(msg.get("executable"), str)
        ):
            exe = Path(msg["executable"])
            if exe.is_file() and os.access(exe, os.X_OK):
                return exe, None

    fallback = target_dir / "debug" / "exiled-forge"
    if fallback.is_file() and os.access(fallback, os.X_OK):
        return fallback, None
    return None, "cargo build succeeded but exiled-forge executable artifact was not found"


def extract_json_summary(stdout: str) -> dict[str, Any] | None:
    stripped = stdout.strip()
    if not stripped:
        return None
    try:
        obj = json.loads(stripped)
        if isinstance(obj, dict):
            return obj
    except json.JSONDecodeError:
        pass
    for line in reversed(stripped.splitlines()):
        cand = line.strip()
        if cand.startswith("{") and cand.endswith("}"):
            try:
                obj = json.loads(cand)
                if isinstance(obj, dict):
                    return obj
            except json.JSONDecodeError:
                continue
    return None


def run_validate_assets(bin_path: Path, root: Path, timeout_secs: float, report: ReportBuilder) -> None:
    t0 = time.perf_counter()
    try:
        proc = subprocess.run(
            [str(bin_path), "--validate-assets"],
            cwd=str(root),
            capture_output=True,
            text=True,
            timeout=timeout_secs,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        report.add("cli_validate_assets", False, f"failed executing --validate-assets: {exc}")
        return
    elapsed_ms = round((time.perf_counter() - t0) * 1000.0, 2)
    evidence = {
        "binary": str(bin_path),
        "returncode": proc.returncode,
        "elapsed_ms": elapsed_ms,
        "stdout": (proc.stdout or "").strip()[:400],
        "stderr": (proc.stderr or "").strip()[:400],
    }
    if proc.returncode != 0:
        report.add("cli_validate_assets", False, f"--validate-assets exited {proc.returncode}", evidence)
    else:
        report.add("cli_validate_assets", True, f"--validate-assets succeeded in {elapsed_ms} ms", evidence)


def run_headless_smoke(
    bin_path: Path,
    root: Path,
    ticks: int,
    max_startup_ms: float,
    max_rss_mb: float,
    timeout_secs: float,
    report: ReportBuilder,
) -> None:
    t0 = time.perf_counter()
    try:
        proc = subprocess.run(
            [str(bin_path), "--headless-smoke", "--ticks", str(ticks)],
            cwd=str(root),
            capture_output=True,
            text=True,
            timeout=timeout_secs,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        report.add("cli_headless_smoke_run", False, f"failed executing --headless-smoke: {exc}")
        return
    wall_ms = round((time.perf_counter() - t0) * 1000.0, 2)

    if proc.returncode != 0:
        report.add(
            "cli_headless_smoke_run",
            False,
            f"--headless-smoke exited {proc.returncode}: {(proc.stderr or proc.stdout).strip()[:300]}",
            {"returncode": proc.returncode, "wall_ms": wall_ms},
        )
        return

    summary = extract_json_summary(proc.stdout or "")
    if summary is None:
        report.add(
            "cli_headless_smoke_run",
            False,
            "stdout did not contain a valid JSON summary object",
            {"stdout": (proc.stdout or "").strip()[:400], "wall_ms": wall_ms},
        )
        return

    report.add(
        "cli_headless_smoke_run",
        True,
        f"--headless-smoke completed in {wall_ms} ms",
        {"wall_ms": wall_ms, "summary": summary},
    )

    budget_issues: list[str] = []
    if summary.get("ok") is not True:
        budget_issues.append(f"summary.ok must be true (found {summary.get('ok')!r})")

    ticks_val = summary.get("ticks")
    if not is_strict_int(ticks_val) or ticks_val < ticks:
        budget_issues.append(f"summary.ticks must be int >= {ticks} (found {ticks_val!r})")

    startup_ms = summary.get("startup_ms")
    if not is_strict_number(startup_ms) or not (0.0 <= float(startup_ms) < max_startup_ms):
        budget_issues.append(
            f"summary.startup_ms must satisfy 0 <= startup_ms < {max_startup_ms} (found {startup_ms!r})"
        )

    rss_mb = summary.get("rss_mb")
    if not is_strict_number(rss_mb) or not (0.0 < float(rss_mb) <= max_rss_mb):
        budget_issues.append(
            f"summary.rss_mb must satisfy 0 < rss_mb <= {max_rss_mb} (found {rss_mb!r})"
        )

    active_chunks = summary.get("active_chunks")
    if not is_strict_int(active_chunks) or not (1 <= active_chunks <= 9):
        budget_issues.append(
            f"summary.active_chunks must be int in 1..=9 (found {active_chunks!r})"
        )

    ms_per_tick = None
    if is_strict_number(startup_ms) and is_strict_int(ticks_val) and ticks_val > 0:
        ms_per_tick = round(max(0.0, wall_ms - float(startup_ms)) / ticks_val, 3)

    evidence = {
        "wall_ms": wall_ms,
        "ms_per_tick": ms_per_tick,
        "startup_ms": startup_ms,
        "rss_mb": rss_mb,
        "ticks": ticks_val,
        "active_chunks": active_chunks,
    }
    report.metrics.update(evidence)
    if budget_issues:
        report.add("headless_smoke_budget_assertions", False, "; ".join(budget_issues), evidence)
    else:
        report.add(
            "headless_smoke_budget_assertions",
            True,
            f"cold start {startup_ms} ms < {max_startup_ms} ms, RSS {rss_mb} MB <= {max_rss_mb} MB, chunks={active_chunks}",
            evidence,
        )


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Validate Exiled Forge CLI performance and memory budgets.")
    parser.add_argument("--root", "--repo", dest="root", default=str(DEFAULT_ROOT), help="Repository root path")
    parser.add_argument(
        "--check",
        choices=["all", "validate-assets", "headless-smoke", "smoke"],
        default="all",
        help="Sub-check group to execute",
    )
    parser.add_argument("--ticks", type=int, default=120, help="Fixed simulation ticks for --headless-smoke")
    parser.add_argument("--bin", dest="explicit_bin", default=None, help="Explicit path to exiled-forge binary")
    parser.add_argument("--max-startup-ms", type=float, default=2000.0, help="Cold start ceiling in milliseconds")
    parser.add_argument("--max-rss-mb", type=float, default=500.0, help="Peak RSS ceiling in megabytes")
    parser.add_argument("--timeout-secs", type=float, default=60.0, help="Subprocess timeout in seconds")
    parser.add_argument("--json", action="store_true", help="Emit JSON output (always enabled)")
    args = parser.parse_args(argv)

    if args.ticks < 1:
        parser.error("--ticks must be >= 1")
    if args.max_startup_ms <= 0 or args.max_rss_mb <= 0 or args.timeout_secs <= 0:
        parser.error("budgets and timeout must be > 0")

    root = Path(args.root).resolve()
    report = ReportBuilder("check_perf_budget", root, args.check)

    bin_path, err = resolve_binary(root, args.explicit_bin)
    if err or bin_path is None:
        report.add("binary_resolution", False, err or "could not locate exiled-forge binary")
    else:
        report.add("binary_resolution", True, f"resolved binary at {bin_path}", {"binary": str(bin_path)})
        if args.check in ("validate-assets", "all"):
            run_validate_assets(bin_path, root, args.timeout_secs, report)
        if args.check in ("headless-smoke", "smoke", "all"):
            run_headless_smoke(
                bin_path,
                root,
                args.ticks,
                args.max_startup_ms,
                args.max_rss_mb,
                args.timeout_secs,
                report,
            )

    payload = report.to_dict()
    print(json.dumps(payload, indent=2, sort_keys=True))
    return 0 if payload["ok"] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
