#!/usr/bin/env python3
"""Black-box validator for Exiled Forge Android crate layout, Gradle GameActivity config, and APK."""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tomllib
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path
from typing import Any

DEFAULT_ROOT = Path(__file__).resolve().parents[2]
MAX_APK_BYTES = 150 * 1024 * 1024
ANDROID_NS = "{http://schemas.android.com/apk/res/android}"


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


def strip_c_comments(text: str) -> str:
    text = re.sub(r"/\*.*?\*/", " ", text, flags=re.DOTALL)
    text = re.sub(r"//[^\n]*", "", text)
    return text


def version_key(name: str) -> tuple[int, ...]:
    parts = [int(p) for p in name.split(".") if p.isdigit()]
    return tuple(parts) if parts else (0,)


def find_android_tool(name: str) -> Path | None:
    on_path = shutil.which(name)
    if on_path:
        return Path(on_path)
    sdk_roots: list[Path] = []
    for env_var in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        val = os.environ.get(env_var)
        if val:
            sdk_roots.append(Path(val))
    sdk_roots.append(Path("/opt/android-sdk"))
    seen: set[Path] = set()
    for sdk in sdk_roots:
        resolved = sdk.resolve()
        if resolved in seen:
            continue
        seen.add(resolved)
        bt_dir = resolved / "build-tools"
        if not bt_dir.is_dir():
            continue
        candidates = sorted((d for d in bt_dir.iterdir() if d.is_dir()), key=lambda d: version_key(d.name), reverse=True)
        for ver_dir in candidates:
            tool = ver_dir / name
            if tool.is_file() and os.access(tool, os.X_OK):
                return tool
    return None


def find_apk(root: Path, explicit: str | None) -> Path | None:
    if explicit:
        return Path(explicit).resolve()
    search_dirs = [
        root / "android" / "app" / "build" / "outputs" / "apk" / "release",
        root / "android" / "app" / "build" / "outputs" / "apk" / "debug",
    ]
    for d in search_dirs:
        if d.is_dir():
            apks = sorted(d.glob("*.apk"))
            if apks:
                signed = [p for p in apks if "unsigned" not in p.name.lower()]
                return signed[0] if signed else apks[0]
    android_dir = root / "android"
    if android_dir.is_dir():
        apks = sorted(android_dir.rglob("*.apk"))
        if apks:
            signed = [p for p in apks if "unsigned" not in p.name.lower()]
            return signed[0] if signed else apks[0]
    return None


def check_cargo_android(root: Path, report: ReportBuilder, require_rlib: bool) -> None:
    cargo_path = root / "Cargo.toml"
    if not cargo_path.is_file():
        report.add("cargo_toml_android_cdylib_and_game_activity", False, f"Cargo.toml not found at {cargo_path}")
        return
    try:
        data = tomllib.loads(cargo_path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as exc:
        report.add("cargo_toml_android_cdylib_and_game_activity", False, f"failed to parse Cargo.toml: {exc}")
        return

    issues: list[str] = []
    lib = data.get("lib")
    crate_types = lib.get("crate-type") if isinstance(lib, dict) else None
    if not isinstance(crate_types, list) or "cdylib" not in crate_types:
        issues.append(f"[lib] crate-type must include 'cdylib' (found {crate_types!r})")
    elif require_rlib and not any(t in crate_types for t in ("lib", "rlib")):
        issues.append(f"[lib] crate-type must also include 'lib' or 'rlib' (found {crate_types!r})")

    has_game_activity = False
    dep_tables: list[dict[str, Any]] = []
    if isinstance(data.get("dependencies"), dict):
        dep_tables.append(data["dependencies"])
    targets = data.get("target")
    if isinstance(targets, dict):
        for cfg_key, cfg_val in targets.items():
            if "android" in cfg_key and isinstance(cfg_val, dict) and isinstance(cfg_val.get("dependencies"), dict):
                dep_tables.append(cfg_val["dependencies"])
    for tbl in dep_tables:
        bevy_spec = tbl.get("bevy")
        if isinstance(bevy_spec, dict):
            feats = bevy_spec.get("features")
            if isinstance(feats, list) and "android-game-activity" in feats:
                has_game_activity = True
    features_tbl = data.get("features")
    if isinstance(features_tbl, dict):
        for feat_vals in features_tbl.values():
            if isinstance(feat_vals, list) and any(
                isinstance(v, str) and "android-game-activity" in v for v in feat_vals
            ):
                has_game_activity = True
    if not has_game_activity:
        issues.append("bevy 'android-game-activity' feature not enabled in Cargo.toml")

    if issues:
        report.add("cargo_toml_android_cdylib_and_game_activity", False, "; ".join(issues))
    else:
        report.add(
            "cargo_toml_android_cdylib_and_game_activity",
            True,
            "Cargo.toml declares cdylib and Bevy android-game-activity",
            {"crate_type": crate_types},
        )


def check_rust_entrypoints(root: Path, report: ReportBuilder) -> None:
    src_lib = root / "src" / "lib.rs"
    src_main = root / "src" / "main.rs"
    issues: list[str] = []
    if not src_main.is_file():
        issues.append(f"desktop binary entrypoint missing: {src_main}")
    if not src_lib.is_file():
        issues.append(f"library crate entrypoint missing: {src_lib}")
    else:
        lib_text = src_lib.read_text(encoding="utf-8")
        if not re.search(r"#\[(?:bevy::prelude::|bevy::)?bevy_main\]", lib_text):
            issues.append("src/lib.rs missing #[bevy_main] Android entrypoint")
    if issues:
        report.add("android_rust_entrypoints", False, "; ".join(issues))
    else:
        report.add("android_rust_entrypoints", True, "src/lib.rs (#[bevy_main]) and src/main.rs verified")


def find_manifest(root: Path) -> Path | None:
    for rel in ("android/app/src/main/AndroidManifest.xml", "android/src/main/AndroidManifest.xml"):
        cand = root / rel
        if cand.is_file():
            return cand
    return None


def check_android_manifest(root: Path, report: ReportBuilder, require_launcher_landscape: bool) -> None:
    android_dir = root / "android"
    if not android_dir.is_dir():
        report.add("android_manifest_valid_and_offline", False, f"android/ directory not found at {android_dir}")
        return
    manifest_path = find_manifest(root)
    if manifest_path is None:
        report.add("android_manifest_valid_and_offline", False, "AndroidManifest.xml not found under android/")
        return
    try:
        tree = ET.parse(manifest_path)
        root_elem = tree.getroot()
    except (OSError, ET.ParseError) as exc:
        report.add("android_manifest_valid_and_offline", False, f"failed parsing AndroidManifest.xml: {exc}")
        return

    issues: list[str] = []
    if root_elem.tag != "manifest":
        issues.append(f"root element must be <manifest>, found <{root_elem.tag}>")
    app_elem = root_elem.find("application")
    if app_elem is None:
        issues.append("missing <application> element")
    activities = root_elem.findall(".//activity")
    if not activities:
        issues.append("missing <activity> element")

    permissions: list[str] = []
    for perm in root_elem.findall(".//uses-permission"):
        name = perm.attrib.get(f"{ANDROID_NS}name") or perm.attrib.get("name") or ""
        if name:
            permissions.append(name)
    if "android.permission.INTERNET" in permissions:
        issues.append("forbidden android.permission.INTERNET declared in AndroidManifest.xml")

    if issues:
        report.add(
            "android_manifest_valid_and_offline",
            False,
            "; ".join(issues),
            {"manifest": str(manifest_path), "permissions": permissions},
        )
    else:
        report.add(
            "android_manifest_valid_and_offline",
            True,
            "AndroidManifest.xml is valid XML with zero INTERNET permission",
            {"manifest": str(manifest_path), "permissions": permissions},
        )

    if require_launcher_landscape:
        has_main = False
        has_launcher = False
        orientations: list[str] = []
        for act in activities:
            orient = act.attrib.get(f"{ANDROID_NS}screenOrientation") or act.attrib.get("screenOrientation")
            if orient:
                orientations.append(orient)
        for action in root_elem.findall(".//action"):
            val = action.attrib.get(f"{ANDROID_NS}name") or action.attrib.get("name") or ""
            if val == "android.intent.action.MAIN":
                has_main = True
        for cat in root_elem.findall(".//category"):
            val = cat.attrib.get(f"{ANDROID_NS}name") or cat.attrib.get("name") or ""
            if val == "android.intent.category.LAUNCHER":
                has_launcher = True
        landscape_ok = any(o.lower() in ("landscape", "sensorlandscape", "userlandscape") for o in orientations)
        ll_issues: list[str] = []
        if not (has_main and has_launcher):
            ll_issues.append("missing MAIN + LAUNCHER intent filter")
        if not landscape_ok:
            ll_issues.append(f"missing landscape screenOrientation (found {orientations})")
        if ll_issues:
            report.add("android_manifest_launcher_landscape", False, "; ".join(ll_issues))
        else:
            report.add(
                "android_manifest_launcher_landscape",
                True,
                "AndroidManifest.xml declares MAIN/LAUNCHER and landscape orientation",
                {"orientations": orientations},
            )


def check_gradle_build(root: Path, report: ReportBuilder) -> None:
    app_gradle = None
    for rel in ("android/app/build.gradle", "android/app/build.gradle.kts"):
        cand = root / rel
        if cand.is_file():
            app_gradle = cand
            break
    if app_gradle is None:
        report.add("gradle_build_requirements", False, "android/app/build.gradle(.kts) not found")
        return

    gradle_files: list[Path] = [app_gradle]
    for rel in (
        "android/build.gradle",
        "android/build.gradle.kts",
        "android/gradle/libs.versions.toml",
    ):
        cand = root / rel
        if cand.is_file():
            gradle_files.append(cand)

    combined = "\n".join(strip_c_comments(p.read_text(encoding="utf-8")) for p in gradle_files)
    issues: list[str] = []

    has_games_activity = bool(
        re.search(r"androidx\.games:games-activity", combined)
        or (
            re.search(r'group\s*=\s*"androidx\.games"', combined)
            and re.search(r'name\s*=\s*"games-activity"', combined)
        )
    )
    if not has_games_activity:
        issues.append("missing androidx.games:games-activity dependency")

    if "arm64-v8a" not in combined:
        issues.append("missing arm64-v8a ABI filter")

    if not re.search(r"\bprefab\s*(?:=|\s)\s*true\b", combined):
        issues.append("missing prefab true buildFeature")

    min_m = re.search(r'\bminSdk(?:Version)?\s*(?:=|\s|\()\s*"?(\d+)"?', combined)
    compile_m = re.search(r'\bcompileSdk(?:Version)?\s*(?:=|\s|\()\s*"?(\d+)"?', combined)
    target_m = re.search(r'\btargetSdk(?:Version)?\s*(?:=|\s|\()\s*"?(\d+)"?', combined)

    min_sdk = int(min_m.group(1)) if min_m else None
    compile_sdk = int(compile_m.group(1)) if compile_m else None
    target_sdk = int(target_m.group(1)) if target_m else None

    if min_sdk is None or min_sdk < 24:
        issues.append(f"minSdk must be >= 24 (found {min_sdk})")
    if compile_sdk is None or compile_sdk < 34:
        issues.append(f"compileSdk must be >= 34 (found {compile_sdk})")
    if target_sdk is None or target_sdk < 34:
        issues.append(f"targetSdk must be >= 34 (found {target_sdk})")

    evidence = {
        "files": [str(p.relative_to(root)) for p in gradle_files],
        "minSdk": min_sdk,
        "compileSdk": compile_sdk,
        "targetSdk": target_sdk,
    }
    if issues:
        report.add("gradle_build_requirements", False, "; ".join(issues), evidence)
    else:
        report.add("gradle_build_requirements", True, "Gradle GameActivity, arm64-v8a, prefab, and SDK levels verified", evidence)


def check_apk(root: Path, explicit_apk: str | None, report: ReportBuilder) -> None:
    apk_path = find_apk(root, explicit_apk)
    if apk_path is None or not apk_path.is_file():
        report.add("apk_exists_and_under_150mb", False, f"APK file not found (searched={explicit_apk or root / 'android'})")
        return

    size_bytes = apk_path.stat().st_size
    size_mb = round(size_bytes / (1024 * 1024), 2)
    report.metrics["apk_size_bytes"] = size_bytes
    report.metrics["apk_size_mb"] = size_mb

    if size_bytes == 0 or size_bytes >= MAX_APK_BYTES:
        report.add(
            "apk_exists_and_under_150mb",
            False,
            f"APK size {size_mb} MB violates (0 < size < 150 MB) budget",
            {"apk": str(apk_path), "size_bytes": size_bytes, "size_mb": size_mb},
        )
    else:
        report.add(
            "apk_exists_and_under_150mb",
            True,
            f"APK exists and size {size_mb} MB is under 150 MB budget",
            {"apk": str(apk_path), "size_bytes": size_bytes, "size_mb": size_mb},
        )

    try:
        with zipfile.ZipFile(apk_path, "r") as zf:
            infos = {info.filename: info for info in zf.infolist()}
    except (OSError, zipfile.BadZipFile) as exc:
        report.add("apk_zip_required_entries", False, f"invalid APK zip archive: {exc}")
        return

    zip_issues: list[str] = []
    for req_so in ("lib/arm64-v8a/libexiled_forge.so", "lib/arm64-v8a/libc++_shared.so"):
        info = infos.get(req_so)
        if info is None or info.file_size == 0:
            zip_issues.append(f"missing or empty {req_so}")

    asset_entries = [name for name, info in infos.items() if name.startswith("assets/") and not info.is_dir() and info.file_size > 0]
    if not asset_entries:
        zip_issues.append("no non-empty files bundled under assets/")

    asset_breakdown = {
        "data": sum(1 for n in asset_entries if n.startswith("assets/data/")),
        "maps": sum(1 for n in asset_entries if n.startswith("assets/maps/")),
        "sprites": sum(1 for n in asset_entries if n.startswith("assets/sprites/")),
        "audio": sum(1 for n in asset_entries if n.startswith("assets/audio/")),
        "total": len(asset_entries),
    }
    if zip_issues:
        report.add("apk_zip_required_entries", False, "; ".join(zip_issues), {"assets": asset_breakdown})
    else:
        report.add(
            "apk_zip_required_entries",
            True,
            "APK bundles libexiled_forge.so, libc++_shared.so, and non-empty assets/",
            {"assets": asset_breakdown},
        )

    aapt2 = find_android_tool("aapt2")
    if aapt2 is None:
        report.add("aapt2_dump_badging", False, "aapt2 not found in PATH or Android SDK build-tools")
    else:
        try:
            proc = subprocess.run(
                [str(aapt2), "dump", "badging", str(apk_path)],
                capture_output=True,
                text=True,
                timeout=30,
                check=False,
            )
        except (OSError, subprocess.TimeoutExpired) as exc:
            report.add("aapt2_dump_badging", False, f"aapt2 execution failed: {exc}")
        else:
            out = proc.stdout or ""
            aapt_issues: list[str] = []
            if proc.returncode != 0:
                aapt_issues.append(f"aapt2 exited {proc.returncode}: {(proc.stderr or '').strip()[:200]}")
            if "package: name=" not in out:
                aapt_issues.append("badging output missing 'package: name='")
            if "sdkVersion:" not in out and "minSdkVersion:" not in out:
                aapt_issues.append("badging output missing 'sdkVersion:' or 'minSdkVersion:'")
            if "uses-permission: name='android.permission.INTERNET'" in out:
                aapt_issues.append("APK declares forbidden android.permission.INTERNET")
            sdk_m = re.search(r"(?m)^(?:minS|s)dkVersion:'(\d+)'", out)
            if sdk_m and int(sdk_m.group(1)) < 24:
                aapt_issues.append(f"APK sdkVersion {sdk_m.group(1)} < 24")
            if aapt_issues:
                report.add("aapt2_dump_badging", False, "; ".join(aapt_issues), {"tool": str(aapt2)})
            else:
                report.add(
                    "aapt2_dump_badging",
                    True,
                    "aapt2 dump badging verified package, sdkVersion >= 24, and zero INTERNET permission",
                    {"tool": str(aapt2)},
                )

    apksigner = find_android_tool("apksigner")
    if apksigner is None:
        report.add("apksigner_verify", False, "apksigner not found in PATH or Android SDK build-tools")
    else:
        try:
            proc = subprocess.run(
                [str(apksigner), "verify", "--print-certs", str(apk_path)],
                capture_output=True,
                text=True,
                timeout=30,
                check=False,
            )
        except (OSError, subprocess.TimeoutExpired) as exc:
            report.add("apksigner_verify", False, f"apksigner execution failed: {exc}")
        else:
            if proc.returncode != 0:
                report.add(
                    "apksigner_verify",
                    False,
                    f"apksigner verify failed (rc={proc.returncode}): {(proc.stderr or proc.stdout).strip()[:240]}",
                    {"tool": str(apksigner)},
                )
            else:
                report.add("apksigner_verify", True, "APK signature verified by apksigner", {"tool": str(apksigner)})


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Validate Exiled Forge Android configuration and APK.")
    parser.add_argument("--root", "--repo", dest="root", default=str(DEFAULT_ROOT), help="Repository root path")
    parser.add_argument(
        "--check",
        choices=["all", "crate-layout", "gradle", "manifest", "apk"],
        default="all",
        help="Sub-check group to execute",
    )
    parser.add_argument("--apk", default=None, help="Explicit path to APK file")
    parser.add_argument("--json", action="store_true", help="Emit JSON output (always enabled)")
    args = parser.parse_args(argv)

    root = Path(args.root).resolve()
    report = ReportBuilder("check_android_apk", root, args.check)

    if args.check == "crate-layout":
        check_cargo_android(root, report, require_rlib=True)
        check_rust_entrypoints(root, report)
    elif args.check == "manifest":
        check_android_manifest(root, report, require_launcher_landscape=True)
    elif args.check == "gradle":
        check_cargo_android(root, report, require_rlib=False)
        check_android_manifest(root, report, require_launcher_landscape=False)
        check_gradle_build(root, report)
    elif args.check == "apk":
        check_apk(root, args.apk, report)
    elif args.check == "all":
        check_cargo_android(root, report, require_rlib=False)
        check_android_manifest(root, report, require_launcher_landscape=False)
        check_gradle_build(root, report)
        check_apk(root, args.apk, report)

    payload = report.to_dict()
    print(json.dumps(payload, indent=2, sort_keys=True))
    return 0 if payload["ok"] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
