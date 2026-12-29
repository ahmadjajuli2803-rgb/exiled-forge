#!/usr/bin/env python3
"""Black-box validator for antislop copy hygiene, WCAG AA palette contrast, and mobile touch targets."""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

DEFAULT_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_CONTRAST_SCRIPT = Path("/home/antigravity/.gemini/skills/antislop-human/contrast-check.py")

# All 8 live-verified text/accent/CTA pairings in the Exiled Forge palette (>= 5.20:1).
# Surface-over-surface #2A3142 on #141824 (1.36:1) is deliberately excluded because it is not text or a focus edge.
DEFAULT_PALETTE_PAIRINGS: list[dict[str, str]] = [
    {"name": "parchment_on_twilight_panel", "fg": "#E8DFC8", "bg": "#141824", "level": "normal"},
    {"name": "pewter_on_twilight_panel", "fg": "#B4BCCB", "bg": "#141824", "level": "normal"},
    {"name": "ember_on_twilight_panel", "fg": "#F08A38", "bg": "#141824", "level": "normal"},
    {"name": "parchment_on_forged_iron", "fg": "#E8DFC8", "bg": "#2A3142", "level": "normal"},
    {"name": "pewter_on_forged_iron", "fg": "#B4BCCB", "bg": "#2A3142", "level": "normal"},
    {"name": "ember_on_forged_iron", "fg": "#F08A38", "bg": "#2A3142", "level": "normal"},
    {"name": "twilight_text_on_ember_cta", "fg": "#141824", "bg": "#F08A38", "level": "normal"},
    {"name": "iron_text_on_ember_cta", "fg": "#2A3142", "bg": "#F08A38", "level": "normal"},
]

BUZZWORD_PATTERNS: list[tuple[str, re.Pattern[str]]] = [
    ("delve", re.compile(r"\bdelve\b", re.IGNORECASE)),
    ("tapestry", re.compile(r"\btapestry\b", re.IGNORECASE)),
    ("seamless", re.compile(r"\bseamless\b", re.IGNORECASE)),
    ("unleash", re.compile(r"\bunleash\b", re.IGNORECASE)),
    ("embark_on_a_journey", re.compile(r"\bembark\s+on\s+a\s+journey\b", re.IGNORECASE)),
    ("testament", re.compile(r"\btestament\b", re.IGNORECASE)),
    ("placeholder_john_doe", re.compile(r"\bjohn\s+doe\b", re.IGNORECASE)),
    ("placeholder_lorem", re.compile(r"\blorem\s+ipsum\b", re.IGNORECASE)),
]

RATIO_RE = re.compile(r"ratio:\s*([0-9]+(?:\.[0-9]+)?):1")
NORMAL_RE = re.compile(r"normal text \(4\.5:1\):\s*(PASS|FAIL)")
LARGE_RE = re.compile(r"large text\s*\(3\.0:1\):\s*(PASS|FAIL)")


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


def is_decorative_emoji(cp: int) -> bool:
    return (
        0x1F300 <= cp <= 0x1F5FF
        or 0x1F600 <= cp <= 0x1F64F
        or 0x1F680 <= cp <= 0x1F6FF
        or 0x1F700 <= cp <= 0x1F7FF
        or 0x1F800 <= cp <= 0x1FAFF
        or 0x2600 <= cp <= 0x26FF
        or 0x2700 <= cp <= 0x27BF
        or cp in (0xFE0F, 0x200D)
    )


def check_copy_hygiene(root: Path, report: ReportBuilder) -> None:
    data_dir = root / "assets" / "data"
    ui_dir = root / "src" / "ui"
    ron_files = sorted(data_dir.rglob("*.ron")) if data_dir.is_dir() else []
    ui_files = sorted(ui_dir.rglob("*.rs")) if ui_dir.is_dir() else []

    if not ron_files or not ui_files:
        report.add(
            "copy_target_files_exist",
            False,
            f"requires >= 1 RON file under assets/data/ (found {len(ron_files)}) and >= 1 Rust file under src/ui/ (found {len(ui_files)})",
            {"ron_count": len(ron_files), "ui_count": len(ui_files)},
        )
        return

    report.add(
        "copy_target_files_exist",
        True,
        f"found {len(ron_files)} RON file(s) and {len(ui_files)} UI Rust file(s)",
        {"ron_count": len(ron_files), "ui_count": len(ui_files)},
    )

    all_files = ron_files + ui_files
    em_dash_hits: list[dict[str, Any]] = []
    emoji_hits: list[dict[str, Any]] = []
    buzzword_hits: list[dict[str, Any]] = []

    for path in all_files:
        rel = str(path.relative_to(root))
        try:
            text = path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError) as exc:
            report.add("copy_target_files_exist", False, f"cannot read UTF-8 file {rel}: {exc}")
            return
        for line_idx, line in enumerate(text.splitlines(), start=1):
            for col_idx, ch in enumerate(line, start=1):
                if ch == "\u2014":
                    em_dash_hits.append({"file": rel, "line": line_idx, "col": col_idx})
                elif is_decorative_emoji(ord(ch)):
                    emoji_hits.append(
                        {"file": rel, "line": line_idx, "col": col_idx, "codepoint": f"U+{ord(ch):04X}"}
                    )
            for label, regex in BUZZWORD_PATTERNS:
                if regex.search(line):
                    buzzword_hits.append({"file": rel, "line": line_idx, "buzzword": label})

    report.metrics["copy_files_scanned"] = len(all_files)
    if em_dash_hits:
        report.add(
            "copy_zero_em_dashes",
            False,
            f"found {len(em_dash_hits)} forbidden U+2014 em dash(es)",
            {"hits": em_dash_hits[:25]},
        )
    else:
        report.add("copy_zero_em_dashes", True, f"zero em dashes across {len(all_files)} file(s)")

    if emoji_hits:
        report.add(
            "copy_zero_decorative_emojis",
            False,
            f"found {len(emoji_hits)} decorative emoji character(s)",
            {"hits": emoji_hits[:25]},
        )
    else:
        report.add("copy_zero_decorative_emojis", True, f"zero decorative emojis across {len(all_files)} file(s)")

    if buzzword_hits:
        report.add(
            "copy_zero_ai_buzzwords",
            False,
            f"found {len(buzzword_hits)} AI buzzword or placeholder hit(s)",
            {"hits": buzzword_hits[:25]},
        )
    else:
        report.add("copy_zero_ai_buzzwords", True, f"zero AI buzzwords or placeholder names across {len(all_files)} file(s)")


def load_palette_pairings(palette_json: str | None) -> tuple[list[dict[str, str]] | None, str | None]:
    if not palette_json:
        return DEFAULT_PALETTE_PAIRINGS, None
    path = Path(palette_json).resolve()
    if not path.is_file():
        return None, f"palette JSON not found at {path}"
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        return None, f"failed parsing palette JSON: {exc}"
    items = raw.get("pairings") if isinstance(raw, dict) else raw
    if not isinstance(items, list) or not items:
        return None, "palette JSON must be a non-empty list or object with non-empty 'pairings'"
    parsed: list[dict[str, str]] = []
    for idx, item in enumerate(items):
        if not isinstance(item, dict):
            return None, f"pairing[{idx}] must be an object"
        fg = item.get("fg")
        bg = item.get("bg")
        level = item.get("level", "normal")
        name = item.get("name", f"pair_{idx}")
        if not isinstance(fg, str) or not isinstance(bg, str) or level not in ("normal", "large", "ui"):
            return None, f"pairing[{idx}] invalid fg/bg/level fields"
        parsed.append({"name": str(name), "fg": fg, "bg": bg, "level": str(level)})
    return parsed, None


def check_contrast(contrast_script: Path, palette_json: str | None, report: ReportBuilder) -> None:
    if not contrast_script.is_file():
        report.add("contrast_script_available", False, f"contrast-check.py not found at {contrast_script}")
        return
    try:
        selftest = subprocess.run(
            [sys.executable, str(contrast_script), "--selftest"],
            capture_output=True,
            text=True,
            timeout=15,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        report.add("contrast_script_available", False, f"contrast-check.py --selftest failed: {exc}")
        return
    if selftest.returncode != 0:
        report.add(
            "contrast_script_available",
            False,
            f"contrast-check.py --selftest exited {selftest.returncode}: {(selftest.stdout + selftest.stderr).strip()}",
        )
        return
    report.add("contrast_script_available", True, selftest.stdout.strip() or "contrast-check.py selftest OK")

    pairings, err = load_palette_pairings(palette_json)
    if err or pairings is None:
        report.add("contrast_wcag_aa_pairings", False, err or "no palette pairings loaded")
        return

    results: list[dict[str, Any]] = []
    failed_names: list[str] = []
    for pair in pairings:
        try:
            proc = subprocess.run(
                [sys.executable, str(contrast_script), pair["fg"], pair["bg"]],
                capture_output=True,
                text=True,
                timeout=15,
                check=False,
            )
        except (OSError, subprocess.TimeoutExpired) as exc:
            failed_names.append(pair["name"])
            results.append({**pair, "ok": False, "error": str(exc)})
            continue

        out = proc.stdout or ""
        ratio_m = RATIO_RE.search(out)
        normal_m = NORMAL_RE.search(out)
        large_m = LARGE_RE.search(out)

        if proc.returncode == 2 or not (ratio_m and normal_m and large_m):
            failed_names.append(pair["name"])
            results.append(
                {
                    **pair,
                    "ok": False,
                    "returncode": proc.returncode,
                    "error": (out + (proc.stderr or "")).strip()[:200],
                }
            )
            continue

        ratio = float(ratio_m.group(1))
        normal_verdict = normal_m.group(1)
        large_verdict = large_m.group(1)
        if pair["level"] == "normal":
            pair_ok = proc.returncode == 0 and normal_verdict == "PASS" and large_verdict == "PASS"
        else:
            pair_ok = proc.returncode in (0, 1) and large_verdict == "PASS"

        if not pair_ok:
            failed_names.append(pair["name"])
        results.append(
            {
                **pair,
                "ratio": ratio,
                "normal": normal_verdict,
                "large": large_verdict,
                "ok": pair_ok,
            }
        )

    report.metrics["contrast_pairings_checked"] = len(results)
    if failed_names:
        report.add(
            "contrast_wcag_aa_pairings",
            False,
            f"{len(failed_names)} palette pairing(s) failed WCAG AA contrast: {failed_names}",
            {"pairings": results},
        )
    else:
        report.add(
            "contrast_wcag_aa_pairings",
            True,
            f"all {len(results)} palette pairings passed WCAG AA contrast via contrast-check.py",
            {"pairings": results},
        )


def check_touch_targets(root: Path, report: ReportBuilder) -> None:
    files: list[Path] = []
    for sub in ("src/ui", "src/core"):
        d = root / sub
        if d.is_dir():
            files.extend(sorted(d.rglob("*.rs")))
    if not files:
        report.add("touch_targets_48dp_and_safe_area", False, "no Rust files found under src/ui/ or src/core/")
        return

    combined = "\n".join(p.read_text(encoding="utf-8") for p in files)
    touch_size_matches = re.findall(
        r"\b(?:TOUCH|TAP|BUTTON|JOYSTICK)_[A-Z0-9_]*(?:SIZE|DP|DIAMETER|MIN)[A-Z0-9_]*\s*:\s*f32\s*=\s*([0-9]+(?:\.[0-9]+)?)\s*;",
        combined,
    )
    sizes = [float(s) for s in touch_size_matches]
    has_44_plus = any(s >= 44.0 for s in sizes)
    has_too_small = any(s < 44.0 for s in sizes)
    has_safe_area = bool(re.search(r"safe_area|SAFE_AREA|safe_inset|SAFE_INSET", combined))

    issues: list[str] = []
    if not sizes:
        issues.append("no touch target f32 size constants (e.g. TOUCH_BUTTON_MIN_DP >= 48.0) found in src/ui/ or src/core/")
    elif not has_44_plus or has_too_small:
        issues.append(f"touch target size constant(s) violate >= 44.0 dp rule: {sizes}")
    if not has_safe_area:
        issues.append("no safe-area margin/inset constant found for Android touch controls")

    if issues:
        report.add("touch_targets_48dp_and_safe_area", False, "; ".join(issues), {"sizes": sizes})
    else:
        report.add(
            "touch_targets_48dp_and_safe_area",
            True,
            f"Android touch targets meet >= 44 dp rule ({sizes}) with safe-area insets",
            {"sizes": sizes},
        )


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Validate Exiled Forge antislop copy and WCAG AA contrast.")
    parser.add_argument("--root", "--repo", dest="root", default=str(DEFAULT_ROOT), help="Repository root path")
    parser.add_argument(
        "--check",
        choices=["all", "copy", "contrast", "touch-targets"],
        default="all",
        help="Sub-check group to execute",
    )
    parser.add_argument("--palette-json", default=None, help="Optional JSON file overriding palette pairings")
    parser.add_argument(
        "--contrast-script",
        default=str(DEFAULT_CONTRAST_SCRIPT),
        help="Path to antislop-human contrast-check.py",
    )
    parser.add_argument("--json", action="store_true", help="Emit JSON output (always enabled)")
    args = parser.parse_args(argv)

    root = Path(args.root).resolve()
    contrast_script = Path(args.contrast_script).resolve()
    report = ReportBuilder("check_antislop_contrast", root, args.check)

    if args.check == "copy":
        check_copy_hygiene(root, report)
    elif args.check == "contrast":
        check_contrast(contrast_script, args.palette_json, report)
    elif args.check == "touch-targets":
        check_touch_targets(root, report)
    elif args.check == "all":
        check_copy_hygiene(root, report)
        check_contrast(contrast_script, args.palette_json, report)

    payload = report.to_dict()
    print(json.dumps(payload, indent=2, sort_keys=True))
    return 0 if payload["ok"] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
