#!/usr/bin/env python3
"""Black-box validator for Exiled Forge RON data tables, LDtk maps, sprites, audio, and viewport contracts."""

from __future__ import annotations

import argparse
import json
import re
import struct
import sys
from pathlib import Path
from typing import Any

DEFAULT_ROOT = Path(__file__).resolve().parents[2]

REQUIRED_RON_FILES = [
    "items.ron",
    "enemies.ron",
    "quests.ron",
    "npcs.ron",
    "dialogues.ron",
    "recipes.ron",
    "classes.ron",
    "skills.ron",
    "companions.ron",
    "regions.ron",
]

REQUIRED_CLASSES = ("vanguard", "shadowblade", "arcanist", "templar")
REQUIRED_NPCS = (
    "miller_bram",
    "merchant_tomas",
    "blacksmith_doran",
    "vesper_nightbroker",
    "captain_aldric",
    "innkeeper_mara",
)
REQUIRED_REGIONS = ("Oakhaven", "AshwoodWilds", "SunkenCrypt", "EndlessRift")
REQUIRED_COMPANIONS = ("ser_kaelen", "lyra_ashvale")
PNG_MAGIC = b"\x89PNG\r\n\x1a\n"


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


def strip_ron_comments(text: str) -> str:
    """Strip RON // and nested /* */ comments while preserving strings and newlines."""
    out: list[str] = []
    n = len(text)
    i = 0
    while i < n:
        ch = text[i]
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            i += 2
            while i < n and text[i] != "\n":
                out.append(" ")
                i += 1
            continue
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
        if ch == "r":
            j = i + 1
            while j < n and text[j] == "#":
                j += 1
            if j < n and text[j] == '"':
                closing = '"' + ("#" * (j - (i + 1)))
                end_idx = text.find(closing, j + 1)
                if end_idx == -1:
                    out.append(text[i:])
                    break
                end_pos = end_idx + len(closing)
                out.append(text[i:end_pos])
                i = end_pos
                continue
        if ch == '"':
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


def check_balanced_delimiters(text: str) -> tuple[bool, str]:
    stack: list[str] = []
    matching = {")": "(", "]": "[", "}": "{"}
    n = len(text)
    i = 0
    while i < n:
        ch = text[i]
        if ch == "r":
            j = i + 1
            while j < n and text[j] == "#":
                j += 1
            if j < n and text[j] == '"':
                closing = '"' + ("#" * (j - (i + 1)))
                end_idx = text.find(closing, j + 1)
                if end_idx == -1:
                    return False, "unterminated raw string literal"
                i = end_idx + len(closing)
                continue
        if ch == '"':
            i += 1
            closed = False
            while i < n:
                if text[i] == "\\":
                    i += 2
                    continue
                if text[i] == '"':
                    i += 1
                    closed = True
                    break
                i += 1
            if not closed:
                return False, "unterminated string literal"
            continue
        if ch in "([{":
            stack.append(ch)
        elif ch in ")]}":
            if not stack or stack[-1] != matching[ch]:
                return False, f"unexpected closing delimiter '{ch}'"
            stack.pop()
        i += 1
    if stack:
        return False, f"unclosed delimiter(s): {''.join(stack)}"
    return True, "balanced"


def find_matching_close(text: str, open_idx: int) -> int:
    open_ch = text[open_idx]
    close_ch = {"(": ")", "[": "]", "{": "}"}[open_ch]
    depth = 0
    n = len(text)
    i = open_idx
    while i < n:
        ch = text[i]
        if ch == '"':
            i += 1
            while i < n:
                if text[i] == "\\":
                    i += 2
                    continue
                if text[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        if ch == open_ch:
            depth += 1
        elif ch == close_ch:
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return -1


def split_top_level_commas(body: str) -> list[str]:
    entries: list[str] = []
    depth = 0
    start = 0
    n = len(body)
    i = 0
    while i < n:
        ch = body[i]
        if ch == '"':
            i += 1
            while i < n:
                if body[i] == "\\":
                    i += 2
                    continue
                if body[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        elif ch == "," and depth == 0:
            chunk = body[start:i].strip()
            if chunk:
                entries.append(chunk)
            start = i + 1
        i += 1
    tail = body[start:].strip()
    if tail:
        entries.append(tail)
    return entries


def strip_ron_extensions(stripped: str) -> str:
    s = stripped.lstrip()
    while s.startswith("#!["):
        close_idx = find_matching_close(s, 2)
        if close_idx == -1:
            break
        s = s[close_idx + 1 :].lstrip()
    return s


def extract_ron_entries(stripped: str) -> list[str]:
    """Extract top-level RON entries from a list [...], named wrapper Foo([...]), map {...}, or struct (...)."""
    s = strip_ron_extensions(stripped)
    if not s:
        return []
    # Prefer the first top-level [...] list if present outside strings.
    first_bracket = -1
    depth = 0
    i = 0
    n = len(s)
    while i < n:
        ch = s[i]
        if ch == '"':
            i += 1
            while i < n:
                if s[i] == "\\":
                    i += 2
                    continue
                if s[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        if ch == "[" and depth <= 1:
            first_bracket = i
            break
        if ch in "({":
            depth += 1
        elif ch in ")}":
            depth -= 1
        i += 1

    if first_bracket != -1:
        close_idx = find_matching_close(s, first_bracket)
        if close_idx != -1:
            return split_top_level_commas(s[first_bracket + 1 : close_idx])

    if s[0] == "{":
        close_idx = find_matching_close(s, 0)
        if close_idx != -1:
            return split_top_level_commas(s[1:close_idx])

    if s[0] == "(":
        close_idx = find_matching_close(s, 0)
        if close_idx != -1:
            return [s[: close_idx + 1]]

    return []


def extract_named_call(scope: str, name: str) -> list[str]:
    """Return balanced '(...)' substrings for every `<name>(` outside string literals."""
    results: list[str] = []
    n = len(scope)
    i = 0
    ident_re = re.compile(rf"\b{re.escape(name)}\s*\(")
    in_string = False
    while i < n:
        ch = scope[i]
        if in_string:
            if ch == "\\":
                i += 2
                continue
            if ch == '"':
                in_string = False
            i += 1
            continue
        if ch == '"':
            in_string = True
            i += 1
            continue
        match = ident_re.match(scope, i)
        if match:
            open_paren = match.end() - 1
            close_paren = find_matching_close(scope, open_paren)
            if close_paren != -1:
                results.append(scope[open_paren : close_paren + 1])
                i = close_paren + 1
                continue
        i += 1
    return results


def extract_field_paren_block(scope: str, field_name: str) -> str | None:
    pattern = re.compile(rf"\b{re.escape(field_name)}\s*:\s*(?:[A-Za-z0-9_:]+\s*)?\(")
    match = pattern.search(scope)
    if not match:
        return None
    open_paren = match.end() - 1
    close_paren = find_matching_close(scope, open_paren)
    if close_paren == -1:
        return None
    return scope[open_paren : close_paren + 1]


def extract_top_level_entry_id(entry: str) -> str | None:
    """Extract the top-level `id: "..."` field of a RON struct entry (ignoring nested structs)."""
    open_idx = entry.find("(")
    if open_idx == -1:
        return None
    close_idx = find_matching_close(entry, open_idx)
    if close_idx == -1:
        return None
    fields = split_top_level_commas(entry[open_idx + 1 : close_idx])
    for field in fields:
        m = re.match(r'^id\s*:\s*"([^"]+)"$', field)
        if m:
            return m.group(1)
    return None


def load_ron_entries(root: Path, filename: str) -> tuple[list[str] | None, str | None, str | None]:
    path = root / "assets" / "data" / filename
    if not path.is_file():
        return None, None, f"missing file {path}"
    try:
        raw = path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        return None, None, f"cannot read UTF-8 from {path}: {exc}"
    stripped = strip_ron_comments(raw)
    if not stripped.strip():
        return None, stripped, f"{filename} is empty"
    balanced, reason = check_balanced_delimiters(stripped)
    if not balanced:
        return None, stripped, f"{filename} delimiter error: {reason}"
    entries = extract_ron_entries(stripped)
    if not entries:
        return None, stripped, f"{filename} has 0 RON entries"
    return entries, stripped, None


def check_ron_parse_all(root: Path, report: ReportBuilder) -> None:
    missing_or_bad: list[dict[str, Any]] = []
    entry_counts: dict[str, int] = {}
    for fname in REQUIRED_RON_FILES:
        entries, _, err = load_ron_entries(root, fname)
        if err is not None or entries is None:
            missing_or_bad.append({"file": fname, "error": err or "parse error"})
            continue
        entry_counts[fname] = len(entries)
        seen_ids: set[str] = set()
        dup_ids: set[str] = set()
        for entry in entries:
            eid = extract_top_level_entry_id(entry)
            if eid is not None:
                if eid in seen_ids:
                    dup_ids.add(eid)
                seen_ids.add(eid)
        if dup_ids:
            missing_or_bad.append({"file": fname, "error": f"duplicate top-level id(s): {sorted(dup_ids)}"})

    report.metrics["ron_entry_counts"] = entry_counts
    if missing_or_bad:
        report.add(
            "ron_all_10_files_exist_and_balanced",
            False,
            f"{len(missing_or_bad)} RON file(s) missing, unbalanced, or have duplicate IDs",
            {"failures": missing_or_bad},
        )
    else:
        report.add(
            "ron_all_10_files_exist_and_balanced",
            True,
            "all 10 required RON data files exist, are balanced, non-empty, and have unique IDs",
            {"entry_counts": entry_counts},
        )


def check_classes(root: Path, report: ReportBuilder, strict_fields: bool) -> None:
    entries, _, err = load_ron_entries(root, "classes.ron")
    if err or entries is None:
        report.add("ron_classes_4_archetypes", False, err or "classes.ron unreadable")
        return
    matched: dict[str, str] = {}
    for entry in entries:
        lower = entry.lower()
        for cls in REQUIRED_CLASSES:
            if re.search(rf'\b(?:id|name)\s*:\s*"{cls}"', lower):
                matched[cls] = entry
    missing = [c for c in REQUIRED_CLASSES if c not in matched]
    if missing or len(entries) < 4:
        report.add(
            "ron_classes_4_archetypes",
            False,
            f"missing archetype(s) {missing} in classes.ron (total entries={len(entries)})",
            {"found": sorted(matched.keys()), "missing": missing},
        )
        return
    if strict_fields:
        weak: list[str] = []
        for cls, entry in matched.items():
            has_attr = bool(re.search(r"\b(str|strength)\b", entry, re.IGNORECASE))
            has_skills = bool(re.search(r"\bskills?\b", entry, re.IGNORECASE))
            if not (has_attr and has_skills):
                weak.append(cls)
        if weak:
            report.add(
                "ron_classes_4_archetypes",
                False,
                f"classes missing starting attributes or skills: {weak}",
                {"incomplete": weak},
            )
            return
    report.add(
        "ron_classes_4_archetypes",
        True,
        "all 4 PRD archetypes (vanguard, shadowblade, arcanist, templar) defined",
        {"count": len(entries)},
    )


def check_companions(root: Path, report: ReportBuilder, strict_named: bool) -> None:
    entries, _, err = load_ron_entries(root, "companions.ron")
    if err or entries is None:
        report.add("ron_companions_min_2", False, err or "companions.ron unreadable")
        return
    ids = [eid for e in entries if (eid := extract_top_level_entry_id(e)) is not None]
    if len(entries) < 2:
        report.add(
            "ron_companions_min_2",
            False,
            f"companions.ron must define >= 2 recruitable companions, found {len(entries)}",
            {"ids": ids},
        )
        return
    if strict_named:
        missing = [c for c in REQUIRED_COMPANIONS if c not in ids]
        if missing:
            report.add(
                "ron_companions_min_2",
                False,
                f"companions.ron missing required companions: {missing}",
                {"found": ids, "missing": missing},
            )
            return
    report.add(
        "ron_companions_min_2",
        True,
        f"companions.ron defines {len(entries)} recruitable companion(s)",
        {"ids": ids},
    )


def check_sunforged_blade(root: Path, report: ReportBuilder) -> None:
    entries, _, err = load_ron_entries(root, "items.ron")
    if err or entries is None:
        report.add("items_sunforged_blade_prd_4_3", False, err or "items.ron unreadable")
        return
    matches = [e for e in entries if extract_top_level_entry_id(e) == "sunforged_blade"]
    if len(matches) != 1:
        report.add(
            "items_sunforged_blade_prd_4_3",
            False,
            f"expected exactly 1 'sunforged_blade' entry in items.ron, found {len(matches)}",
        )
        return
    entry = matches[0]
    failures: list[str] = []
    if not re.search(r'\bname\s*:\s*"Sunforged Blade"', entry):
        failures.append('name must be "Sunforged Blade"')
    if not re.search(r"\brarity\s*:\s*(?:Rarity::)?Rare\b", entry):
        failures.append("rarity must be Rare")
    weapon_calls = extract_named_call(entry, "Weapon")
    if len(weapon_calls) != 1:
        failures.append(f"expected 1 Weapon(...) inside sunforged_blade, found {len(weapon_calls)}")
    else:
        weapon = weapon_calls[0]
        if not re.search(r"\bdamage\s*:\s*24(?:\.0+)?\b", weapon):
            failures.append("Weapon.damage must be 24")
        if not re.search(r"\bstamina_cost\s*:\s*12(?:\.0+)?\b", weapon):
            failures.append("Weapon.stamina_cost must be 12")
        if not re.search(r"\brange\s*:\s*30(?:\.0+)?\b", weapon):
            failures.append("Weapon.range must be 30.0")
        if not re.search(r"\bFireDamage\s*\(\s*6(?:\.0+)?\s*\)", weapon):
            failures.append("Weapon.bonus must include FireDamage(6)")
    if not re.search(r"\bbuy_price\s*:\s*450\b", entry):
        failures.append("buy_price must be 450")
    if not re.search(r"\bsell_price\s*:\s*210\b", entry):
        failures.append("sell_price must be 210")

    if failures:
        report.add(
            "items_sunforged_blade_prd_4_3",
            False,
            "; ".join(failures),
            {"failures": failures},
        )
    else:
        report.add(
            "items_sunforged_blade_prd_4_3",
            True,
            "sunforged_blade matches PRD 4.3 schema exactly",
        )


def check_item_rarities(root: Path, report: ReportBuilder, check_traits: bool) -> None:
    entries, _, err = load_ron_entries(root, "items.ron")
    if err or entries is None:
        report.add("items_all_4_rarity_tiers", False, err or "items.ron unreadable")
        return
    by_rarity: dict[str, list[str]] = {"Common": [], "Uncommon": [], "Rare": [], "Epic": []}
    for entry in entries:
        m = re.search(r"\brarity\s*:\s*(?:Rarity::)?(Common|Uncommon|Rare|Epic)\b", entry)
        if m:
            by_rarity[m.group(1)].append(entry)
    missing = [tier for tier, items in by_rarity.items() if not items]
    if missing:
        report.add(
            "items_all_4_rarity_tiers",
            False,
            f"items.ron missing rarity tier(s): {missing}",
            {"counts": {k: len(v) for k, v in by_rarity.items()}},
        )
        return
    if check_traits:
        trait_issues: list[str] = []
        if not any(re.search(r"\b(stat_bonuses|bonus|strength|agility|intelligence|charisma)\b", e) for e in by_rarity["Uncommon"]):
            trait_issues.append("no Uncommon item with attribute bonus")
        if not any(re.search(r"\b(Bleed|Lifesteal)\b", e) for e in by_rarity["Rare"]):
            trait_issues.append("no Rare item with Bleed or Lifesteal passive effect")
        if not any(re.search(r"\blore\s*:", e) for e in by_rarity["Epic"]):
            trait_issues.append("no Epic item with custom lore")
        if trait_issues:
            report.add(
                "items_all_4_rarity_tiers",
                False,
                "; ".join(trait_issues),
                {"counts": {k: len(v) for k, v in by_rarity.items()}, "trait_issues": trait_issues},
            )
            return
    report.add(
        "items_all_4_rarity_tiers",
        True,
        "all 4 rarity tiers (Common, Uncommon, Rare, Epic) verified",
        {"counts": {k: len(v) for k, v in by_rarity.items()}},
    )


def check_quests(root: Path, report: ReportBuilder) -> None:
    entries, _, err = load_ron_entries(root, "quests.ron")
    if err or entries is None:
        report.add("quests_sq_millers_cellar_prd_4_3", False, err or "quests.ron unreadable")
        return

    matches = [e for e in entries if extract_top_level_entry_id(e) == "sq_millers_cellar"]
    if len(matches) != 1:
        report.add(
            "quests_sq_millers_cellar_prd_4_3",
            False,
            f"expected exactly 1 'sq_millers_cellar' entry in quests.ron, found {len(matches)}",
        )
    else:
        entry = matches[0]
        failures: list[str] = []
        if not re.search(r'\btitle\s*:\s*"Bayangan di Gudang Kincir"', entry):
            failures.append('title must be "Bayangan di Gudang Kincir"')
        if not re.search(r"\bis_main_quest\s*:\s*false\b", entry):
            failures.append("is_main_quest must be false")
        if not re.search(r'\bregion\s*:\s*"Oakhaven"', entry):
            failures.append('region must be "Oakhaven"')
        kill_calls = extract_named_call(entry, "Kill")
        if not any(
            re.search(r'\benemy_id\s*:\s*"crypt_rat"', kc) and re.search(r"\bcount\s*:\s*6\b", kc)
            for kc in kill_calls
        ):
            failures.append('objectives must include Kill(enemy_id: "crypt_rat", count: 6)')
        talk_calls = extract_named_call(entry, "TalkTo")
        if not any(re.search(r'\bnpc_id\s*:\s*"miller_bram"', tc) for tc in talk_calls):
            failures.append('objectives must include TalkTo(npc_id: "miller_bram")')
        rewards_block = extract_field_paren_block(entry, "rewards")
        if rewards_block is None:
            failures.append("missing rewards tuple block")
        else:
            if not re.search(r"\bxp\s*:\s*180\b", rewards_block):
                failures.append("rewards.xp must be 180")
            if not re.search(r"\bgold\s*:\s*95\b", rewards_block):
                failures.append("rewards.gold must be 95")
            if not re.search(r'\breputation\s*:\s*\[[^\]]*\(\s*"Oakhaven"\s*,\s*10\s*\)', rewards_block):
                failures.append('rewards.reputation must contain ("Oakhaven", 10)')
        if failures:
            report.add("quests_sq_millers_cellar_prd_4_3", False, "; ".join(failures), {"failures": failures})
        else:
            report.add(
                "quests_sq_millers_cellar_prd_4_3",
                True,
                "sq_millers_cellar matches PRD 4.3 schema exactly",
            )

    main_count = sum(1 for e in entries if re.search(r"\bis_main_quest\s*:\s*true\b", e))
    side_count = sum(1 for e in entries if re.search(r"\bis_main_quest\s*:\s*false\b", e))
    if main_count < 1 or side_count < 3:
        report.add(
            "quests_main_and_side_counts",
            False,
            f"expected >= 1 main quest and >= 3 side quests, found main={main_count}, side={side_count}",
            {"main_count": main_count, "side_count": side_count},
        )
    else:
        report.add(
            "quests_main_and_side_counts",
            True,
            f"quest counts satisfied (main={main_count}, side={side_count})",
            {"main_count": main_count, "side_count": side_count},
        )


def check_npcs(root: Path, report: ReportBuilder) -> None:
    entries, _, err = load_ron_entries(root, "npcs.ron")
    if err or entries is None:
        report.add("ron_npcs_schedules", False, err or "npcs.ron unreadable")
        return
    ids = {eid for e in entries if (eid := extract_top_level_entry_id(e)) is not None}
    missing = [npc for npc in REQUIRED_NPCS if npc not in ids]
    has_schedule = any(re.search(r"\bschedule\b", e) for e in entries)
    if missing or not has_schedule:
        report.add(
            "ron_npcs_schedules",
            False,
            f"npcs.ron missing required NPCs {missing} or schedule definitions (has_schedule={has_schedule})",
            {"found": sorted(ids), "missing": missing},
        )
    else:
        report.add(
            "ron_npcs_schedules",
            True,
            f"all {len(REQUIRED_NPCS)} required town NPCs and hourly schedules defined",
            {"count": len(entries)},
        )


def check_dialogues(root: Path, report: ReportBuilder) -> None:
    entries, stripped, err = load_ron_entries(root, "dialogues.ron")
    if err or entries is None or stripped is None:
        report.add("ron_dialogues_branching_and_int_check", False, err or "dialogues.ron unreadable")
        return
    has_options = bool(re.search(r"\boptions\s*:\s*\[", stripped))
    has_int_check = bool(
        re.search(r"Intelligence", stripped)
        and re.search(r"\b(?:min|min_value|threshold)\s*:\s*4\b|Intelligence\s*,\s*4\b", stripped)
    )
    if not (has_options and has_int_check):
        report.add(
            "ron_dialogues_branching_and_int_check",
            False,
            f"dialogues.ron missing branching options ({has_options}) or Intelligence >= 4 check ({has_int_check})",
        )
    else:
        report.add(
            "ron_dialogues_branching_and_int_check",
            True,
            "dialogues.ron defines branching dialogue nodes and Intelligence >= 4 attribute check",
            {"entry_count": len(entries)},
        )


def check_recipes(root: Path, report: ReportBuilder) -> None:
    entries, stripped, err = load_ron_entries(root, "recipes.ron")
    if err or entries is None or stripped is None:
        report.add("ron_recipes_upgrades_and_forging", False, err or "recipes.ron unreadable")
        return
    has_tiers = all(re.search(rf"\b{t}\b", stripped) for t in (1, 2, 3, 4, 5))
    has_item_ref = bool(re.search(r'\b(?:output_item|output|result|item_id)\s*:\s*"[^"]+"', stripped))
    if not (has_tiers and has_item_ref):
        report.add(
            "ron_recipes_upgrades_and_forging",
            False,
            f"recipes.ron must define +1..+5 upgrade tiers ({has_tiers}) and item references ({has_item_ref})",
        )
    else:
        report.add(
            "ron_recipes_upgrades_and_forging",
            True,
            "recipes.ron defines +1..+5 upgrade costs and forging recipes",
            {"entry_count": len(entries)},
        )


def check_regions(root: Path, report: ReportBuilder) -> None:
    entries, _, err = load_ron_entries(root, "regions.ron")
    if err or entries is None:
        report.add("ron_regions_defined", False, err or "regions.ron unreadable")
        return
    ids = {eid for e in entries if (eid := extract_top_level_entry_id(e)) is not None}
    missing = [r for r in REQUIRED_REGIONS if r not in ids]
    if missing:
        report.add(
            "ron_regions_defined",
            False,
            f"regions.ron missing required region(s): {missing}",
            {"found": sorted(ids), "missing": missing},
        )
    else:
        report.add(
            "ron_regions_defined",
            True,
            "all 4 required regions (Oakhaven, AshwoodWilds, SunkenCrypt, EndlessRift) defined",
            {"regions": sorted(ids)},
        )


def collect_ids(root: Path, filename: str) -> tuple[set[str] | None, str | None]:
    entries, _, err = load_ron_entries(root, filename)
    if err or entries is None:
        return None, err or f"cannot load {filename}"
    ids = {eid for e in entries if (eid := extract_top_level_entry_id(e)) is not None}
    return ids, None


def check_refs_narrative(root: Path, report: ReportBuilder) -> None:
    tables: dict[str, set[str]] = {}
    for fname in ("enemies.ron", "npcs.ron", "regions.ron", "items.ron", "quests.ron"):
        ids, err = collect_ids(root, fname)
        if err or ids is None:
            report.add("ron_refs_narrative", False, f"prerequisite failed for {fname}: {err}")
            return
        tables[fname] = ids

    dangling: list[dict[str, str]] = []
    for source_file in ("quests.ron", "dialogues.ron"):
        _, stripped, err = load_ron_entries(root, source_file)
        if err or stripped is None:
            report.add("ron_refs_narrative", False, f"cannot read {source_file}: {err}")
            return
        ref_rules = [
            ("enemy_id", "enemies.ron"),
            ("npc_id", "npcs.ron"),
            ("region", "regions.ron"),
            ("item_id", "items.ron"),
            ("quest_id", "quests.ron"),
        ]
        for field_name, target_file in ref_rules:
            for m in re.finditer(rf'\b{field_name}\s*:\s*"([^"]+)"', stripped):
                ref_id = m.group(1)
                if ref_id not in tables[target_file]:
                    dangling.append(
                        {"source": source_file, "field": field_name, "ref": ref_id, "target": target_file}
                    )

    if dangling:
        report.add(
            "ron_refs_narrative",
            False,
            f"found {len(dangling)} dangling narrative RON reference(s)",
            {"dangling": dangling[:20]},
        )
    else:
        report.add("ron_refs_narrative", True, "all quest and dialogue cross-file RON references resolve")


def check_refs_rpg(root: Path, report: ReportBuilder) -> None:
    tables: dict[str, set[str]] = {}
    for fname in ("items.ron", "skills.ron", "quests.ron"):
        ids, err = collect_ids(root, fname)
        if err or ids is None:
            report.add("ron_refs_rpg", False, f"prerequisite failed for {fname}: {err}")
            return
        tables[fname] = ids

    dangling: list[dict[str, str]] = []
    for source_file in ("recipes.ron", "classes.ron", "skills.ron", "companions.ron"):
        _, stripped, err = load_ron_entries(root, source_file)
        if err or stripped is None:
            report.add("ron_refs_rpg", False, f"cannot read {source_file}: {err}")
            return
        ref_rules = [
            ("item_id", "items.ron"),
            ("output_item", "items.ron"),
            ("skill_id", "skills.ron"),
            ("personal_quest_id", "quests.ron"),
        ]
        for field_name, target_file in ref_rules:
            for m in re.finditer(rf'\b{field_name}\s*:\s*"([^"]+)"', stripped):
                ref_id = m.group(1)
                if ref_id not in tables[target_file]:
                    dangling.append(
                        {"source": source_file, "field": field_name, "ref": ref_id, "target": target_file}
                    )

    if dangling:
        report.add(
            "ron_refs_rpg",
            False,
            f"found {len(dangling)} dangling RPG RON reference(s)",
            {"dangling": dangling[:20]},
        )
    else:
        report.add("ron_refs_rpg", True, "all recipe, class, skill, and companion RON references resolve")


def check_deny_unknown(root: Path, report: ReportBuilder) -> None:
    data_src = root / "src" / "data"
    if not data_src.is_dir():
        report.add("src_data_deny_unknown_fields", False, f"src/data directory not found at {data_src}")
        return
    rs_files = sorted(data_src.rglob("*.rs"))
    if not rs_files:
        report.add("src_data_deny_unknown_fields", False, "no .rs files found under src/data/")
        return
    hits = 0
    for path in rs_files:
        content = path.read_text(encoding="utf-8")
        hits += len(re.findall(r"#\[serde\([^]]*\bdeny_unknown_fields\b[^]]*\)\]", content))
    if hits == 0:
        report.add(
            "src_data_deny_unknown_fields",
            False,
            "zero #[serde(deny_unknown_fields)] attributes found under src/data/",
        )
    else:
        report.add(
            "src_data_deny_unknown_fields",
            True,
            f"found {hits} #[serde(deny_unknown_fields)] schema guard(s) under src/data/",
            {"count": hits},
        )


def check_viewport_config(root: Path, report: ReportBuilder) -> None:
    src_core = root / "src" / "core"
    src_lib = root / "src" / "lib.rs"
    files: list[Path] = []
    if src_core.is_dir():
        files.extend(sorted(src_core.rglob("*.rs")))
    if src_lib.is_file():
        files.append(src_lib)
    if not files:
        report.add("viewport_480x270_config", False, "src/core/ and src/lib.rs not found")
        return
    combined = "\n".join(p.read_text(encoding="utf-8") for p in files)
    has_nearest = "ImagePlugin::default_nearest()" in combined
    has_480 = bool(re.search(r"\b480(?:\.0)?\b", combined))
    has_270 = bool(re.search(r"\b270(?:\.0)?\b", combined))
    z_consts = re.findall(r"\bconst\s+Z_[A-Z0-9_]+\s*:\s*f32\s*=\s*([0-9]+(?:\.[0-9]+)?)\s*;", combined)
    unique_z = {float(v) for v in z_consts}

    if not (has_nearest and has_480 and has_270):
        report.add(
            "viewport_480x270_config",
            False,
            f"missing 480x270 nearest-neighbor viewport config (nearest={has_nearest}, 480={has_480}, 270={has_270})",
        )
    else:
        report.add(
            "viewport_480x270_config",
            True,
            "ImagePlugin::default_nearest() and 480x270 virtual canvas verified",
        )

    if len(unique_z) < 6 or len(unique_z) != len(z_consts):
        report.add(
            "viewport_distinct_z_layers",
            False,
            f"expected >= 6 distinct Z_* f32 layer constants, found {len(unique_z)} unique out of {len(z_consts)}",
            {"z_values": sorted(unique_z)},
        )
    else:
        report.add(
            "viewport_distinct_z_layers",
            True,
            f"found {len(unique_z)} strictly distinct Z_* f32 sprite layer constants",
            {"z_values": sorted(unique_z)},
        )


def check_ldtk_map(root: Path, rel_path: str, check_name: str, require_chunk_multiple: bool, report: ReportBuilder) -> None:
    map_path = root / rel_path
    if not map_path.is_file():
        report.add(check_name, False, f"LDtk map not found at {map_path}")
        return
    try:
        data = json.loads(map_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        report.add(check_name, False, f"invalid JSON in {rel_path}: {exc}")
        return
    if not isinstance(data, dict):
        report.add(check_name, False, f"{rel_path} root must be a JSON object")
        return

    issues: list[str] = []
    if data.get("defaultGridSize") != 16:
        issues.append(f"defaultGridSize must be 16 (found {data.get('defaultGridSize')!r})")

    levels = data.get("levels")
    if not isinstance(levels, list) or not levels:
        issues.append("levels must be a non-empty list")
        levels = []

    entity_ids: list[str] = []
    for idx, lvl in enumerate(levels):
        if not isinstance(lvl, dict):
            issues.append(f"level[{idx}] is not an object")
            continue
        pw = lvl.get("pxWid")
        ph = lvl.get("pxHei")
        if not isinstance(pw, int) or isinstance(pw, bool) or not isinstance(ph, int) or isinstance(ph, bool):
            issues.append(f"level[{idx}] missing integer pxWid/pxHei")
        elif require_chunk_multiple:
            if pw < 512 or pw % 512 != 0 or ph < 512 or ph % 512 != 0:
                issues.append(f"level[{idx}] size {pw}x{ph} must be positive multiples of 512 (32x32 tiles)")
        else:
            if pw < 16 or pw % 16 != 0 or ph < 16 or ph % 16 != 0:
                issues.append(f"level[{idx}] size {pw}x{ph} must be positive multiples of 16")

        layer_instances = lvl.get("layerInstances")
        if isinstance(layer_instances, list):
            for lidx, layer in enumerate(layer_instances):
                if not isinstance(layer, dict):
                    continue
                if "__gridSize" in layer and layer["__gridSize"] != 16:
                    issues.append(f"level[{idx}].layerInstances[{lidx}].__gridSize must be 16")
                for ent in layer.get("entityInstances") or []:
                    if isinstance(ent, dict) and isinstance(ent.get("__identifier"), str):
                        entity_ids.append(ent["__identifier"])

    defs = data.get("defs")
    if isinstance(defs, dict) and isinstance(defs.get("layers"), list):
        for lidx, ldef in enumerate(defs["layers"]):
            if isinstance(ldef, dict) and "gridSize" in ldef and ldef["gridSize"] != 16:
                issues.append(f"defs.layers[{lidx}].gridSize must be 16")

    evidence = {
        "level_count": len(levels),
        "worldGridWidth": data.get("worldGridWidth"),
        "worldGridHeight": data.get("worldGridHeight"),
        "entity_identifiers": sorted(set(entity_ids)),
    }
    if issues:
        report.add(check_name, False, "; ".join(issues), evidence)
    else:
        report.add(check_name, True, f"{rel_path} passed LDtk 16px grid and level geometry checks", evidence)


def check_sprites(root: Path, report: ReportBuilder) -> None:
    sprites_dir = root / "assets" / "sprites"
    if not sprites_dir.is_dir():
        report.add("sprites_valid_png", False, f"assets/sprites directory not found at {sprites_dir}")
        return
    png_files = sorted(sprites_dir.rglob("*.png"))
    if not png_files:
        report.add("sprites_valid_png", False, f"no .png files found under {sprites_dir}")
        return
    bad: list[dict[str, Any]] = []
    dims: dict[str, list[int]] = {}
    for path in png_files:
        rel = str(path.relative_to(root))
        try:
            header = path.read_bytes()[:24]
        except OSError as exc:
            bad.append({"file": rel, "error": str(exc)})
            continue
        if len(header) < 24 or header[:8] != PNG_MAGIC or header[12:16] != b"IHDR":
            bad.append({"file": rel, "error": "invalid PNG magic or missing IHDR"})
            continue
        width, height = struct.unpack(">II", header[16:24])
        if width <= 0 or height <= 0:
            bad.append({"file": rel, "error": f"non-positive dimensions {width}x{height}"})
            continue
        dims[rel] = [width, height]

    report.metrics["sprite_png_count"] = len(png_files)
    if bad:
        report.add("sprites_valid_png", False, f"{len(bad)} invalid PNG file(s) under assets/sprites/", {"bad": bad})
    else:
        report.add(
            "sprites_valid_png",
            True,
            f"verified {len(png_files)} valid PNG sprite file(s)",
            {"count": len(png_files), "dimensions": dims},
        )


def check_audio(root: Path, report: ReportBuilder) -> None:
    audio_dir = root / "assets" / "audio"
    if not audio_dir.is_dir():
        report.add("audio_valid_ogg_wav", False, f"assets/audio directory not found at {audio_dir}")
        return
    audio_files = sorted(
        p for p in audio_dir.rglob("*") if p.is_file() and p.suffix.lower() in (".ogg", ".wav")
    )
    if not audio_files:
        report.add("audio_valid_ogg_wav", False, f"no .ogg or .wav files found under {audio_dir}")
        return
    bad: list[dict[str, Any]] = []
    for path in audio_files:
        rel = str(path.relative_to(root))
        try:
            data = path.read_bytes()
        except OSError as exc:
            bad.append({"file": rel, "error": str(exc)})
            continue
        ext = path.suffix.lower()
        if ext == ".ogg":
            if len(data) < 27 or data[:4] != b"OggS":
                bad.append({"file": rel, "error": "invalid OGG header or < 27 bytes"})
        elif ext == ".wav":
            if len(data) < 44 or data[:4] != b"RIFF" or data[8:12] != b"WAVE":
                bad.append({"file": rel, "error": "invalid WAV RIFF/WAVE header or < 44 bytes"})

    report.metrics["audio_file_count"] = len(audio_files)
    if bad:
        report.add("audio_valid_ogg_wav", False, f"{len(bad)} invalid audio file(s) under assets/audio/", {"bad": bad})
    else:
        report.add(
            "audio_valid_ogg_wav",
            True,
            f"verified {len(audio_files)} valid offline OGG/WAV audio file(s)",
            {"files": [str(p.relative_to(root)) for p in audio_files]},
        )


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Validate Exiled Forge RON, LDtk, sprite, and audio assets.")
    parser.add_argument("--root", "--repo", dest="root", default=str(DEFAULT_ROOT), help="Repository root path")
    parser.add_argument(
        "--check",
        choices=[
            "all",
            "ron",
            "ron-parse",
            "items",
            "sunforged-blade",
            "rarities",
            "quests",
            "classes",
            "companions",
            "npcs",
            "dialogues",
            "recipes",
            "regions",
            "refs-narrative",
            "refs-rpg",
            "deny-unknown",
            "overworld",
            "dungeon",
            "sprites",
            "audio",
            "viewport-config",
        ],
        default="all",
        help="Sub-check group to execute",
    )
    parser.add_argument("--json", action="store_true", help="Emit JSON output (always enabled)")
    args = parser.parse_args(argv)

    root = Path(args.root).resolve()
    report = ReportBuilder("check_assets_ron_ldtk", root, args.check)

    mode = args.check
    if mode == "ron-parse":
        check_ron_parse_all(root, report)
    elif mode == "ron":
        check_ron_parse_all(root, report)
        check_classes(root, report, strict_fields=False)
        check_companions(root, report, strict_named=False)
    elif mode == "sunforged-blade":
        check_sunforged_blade(root, report)
    elif mode == "rarities":
        check_item_rarities(root, report, check_traits=True)
    elif mode == "items":
        check_sunforged_blade(root, report)
        check_item_rarities(root, report, check_traits=False)
    elif mode == "quests":
        check_quests(root, report)
    elif mode == "classes":
        check_classes(root, report, strict_fields=True)
    elif mode == "companions":
        check_companions(root, report, strict_named=True)
    elif mode == "npcs":
        check_npcs(root, report)
    elif mode == "dialogues":
        check_dialogues(root, report)
    elif mode == "recipes":
        check_recipes(root, report)
    elif mode == "regions":
        check_regions(root, report)
    elif mode == "refs-narrative":
        check_refs_narrative(root, report)
    elif mode == "refs-rpg":
        check_refs_rpg(root, report)
    elif mode == "deny-unknown":
        check_deny_unknown(root, report)
    elif mode == "overworld":
        check_ldtk_map(root, "assets/maps/overworld.ldtk", "ldtk_overworld_32x32", True, report)
    elif mode == "dungeon":
        check_ldtk_map(root, "assets/maps/dungeons/sunken_crypt.ldtk", "ldtk_sunken_crypt", False, report)
    elif mode == "sprites":
        check_sprites(root, report)
    elif mode == "audio":
        check_audio(root, report)
    elif mode == "viewport-config":
        check_viewport_config(root, report)
    elif mode == "all":
        check_ron_parse_all(root, report)
        check_classes(root, report, strict_fields=False)
        check_companions(root, report, strict_named=False)
        check_sunforged_blade(root, report)
        check_item_rarities(root, report, check_traits=False)
        check_quests(root, report)
        check_ldtk_map(root, "assets/maps/overworld.ldtk", "ldtk_overworld_32x32", True, report)
        check_ldtk_map(root, "assets/maps/dungeons/sunken_crypt.ldtk", "ldtk_sunken_crypt", False, report)
        check_sprites(root, report)
        check_audio(root, report)

    payload = report.to_dict()
    print(json.dumps(payload, indent=2, sort_keys=True))
    return 0 if payload["ok"] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
