#!/usr/bin/env python3
"""Deterministic 16-bit procedural pixel-art sprite sheet generator for Exiled Forge.

Generates original, crisp nearest-neighbor RGBA PNG sheets calibrated to the
480x270 virtual canvas and twilight-forge palette (ready for M5 art polish).
Fixed RNG seed guarantees byte-identical PNG output across runs.
"""

from __future__ import annotations

from pathlib import Path
import numpy as np
from PIL import Image

SEED = 0xE11ED001
OUT_DIR = Path(__file__).resolve().parent.parent / "assets" / "sprites"

# Twilight-forge 16-bit palette (RGBA).
T = (0, 0, 0, 0)
OUTLINE = (0x0E, 0x11, 0x1B, 0xFF)
SLATE_DARK = (0x14, 0x18, 0x24, 0xFF)
IRON_DARK = (0x22, 0x28, 0x38, 0xFF)
IRON_MID = (0x2A, 0x31, 0x42, 0xFF)
IRON_LIGHT = (0x4D, 0x58, 0x73, 0xFF)
IRON_RIM = (0x7B, 0x87, 0xA1, 0xFF)
STEEL_BRIGHT = (0xD8, 0xDE, 0xE9, 0xFF)
PARCHMENT = (0xE8, 0xDF, 0xC8, 0xFF)
PEWTER = (0xB4, 0xBC, 0xCB, 0xFF)
EMBER_DARK = (0xB3, 0x4E, 0x19, 0xFF)
EMBER = (0xF0, 0x8A, 0x38, 0xFF)
EMBER_GOLD = (0xF5, 0xC8, 0x5B, 0xFF)
CLOAK_DARK = (0x54, 0x20, 0x2B, 0xFF)
CLOAK_MID = (0x8A, 0x2E, 0x3D, 0xFF)
CLOAK_LIGHT = (0xC9, 0x3B, 0x47, 0xFF)
SKIN_MID = (0xD9, 0xA4, 0x7A, 0xFF)
SKIN_SHADOW = (0xA8, 0x74, 0x51, 0xFF)
WOOD_DARK = (0x4A, 0x2E, 0x1C, 0xFF)
WOOD_MID = (0x75, 0x4B, 0x2D, 0xFF)
WOOD_LIGHT = (0x9C, 0x6B, 0x43, 0xFF)
GOBLIN_DARK = (0x2D, 0x4E, 0x29, 0xFF)
GOBLIN_MID = (0x4D, 0x7A, 0x3E, 0xFF)
GOBLIN_LIGHT = (0x74, 0xA8, 0x59, 0xFF)
GOBLIN_EYE = (0xF5, 0xC8, 0x5B, 0xFF)
GRASS_DARK = (0x1D, 0x33, 0x29, 0xFF)
GRASS_MID = (0x2B, 0x4A, 0x37, 0xFF)
GRASS_LIGHT = (0x41, 0x6B, 0x4A, 0xFF)
DIRT_DARK = (0x3F, 0x2F, 0x24, 0xFF)
DIRT_MID = (0x59, 0x43, 0x32, 0xFF)
DIRT_LIGHT = (0x78, 0x5C, 0x44, 0xFF)
STONE_DARK = (0x29, 0x2F, 0x3E, 0xFF)
STONE_MID = (0x42, 0x4B, 0x61, 0xFF)
STONE_LIGHT = (0x67, 0x73, 0x8F, 0xFF)
WATER_DARK = (0x19, 0x31, 0x54, 0xFF)
WATER_MID = (0x26, 0x4C, 0x7D, 0xFF)
WATER_LIGHT = (0x4E, 0x85, 0xBD, 0xFF)
PINE_DARK = (0x14, 0x29, 0x25, 0xFF)
PINE_MID = (0x21, 0x42, 0x35, 0xFF)
PINE_LIGHT = (0x36, 0x63, 0x49, 0xFF)
DUST_DARK = (0x5A, 0x61, 0x75, 0xFF)
DUST_LIGHT = (0xA8, 0xB0, 0xC4, 0xFF)
HP_RED = (0xC9, 0x3B, 0x47, 0xFF)
HP_PINK = (0xF2, 0x78, 0x82, 0xFF)
STAMINA_GREEN = (0x2D, 0x8A, 0x43, 0xFF)
STAMINA_LIGHT = (0x6C, 0xD4, 0x7A, 0xFF)
MANA_BLUE = (0x2C, 0x6E, 0xC2, 0xFF)
RARE_BLUE = (0x72, 0xBD, 0xFF, 0xFF)
EPIC_PURPLE = (0xD3, 0x9B, 0xFF, 0xFF)
SHADOW_RGBA = (0x0A, 0x0C, 0x14, 0xAA)


def px(buf: np.ndarray, x: int, y: int, color: tuple[int, int, int, int]) -> None:
    h, w, _ = buf.shape
    if 0 <= x < w and 0 <= y < h:
        buf[y, x] = color


def rect(
    buf: np.ndarray,
    x: int,
    y: int,
    w: int,
    h: int,
    color: tuple[int, int, int, int],
) -> None:
    bh, bw, _ = buf.shape
    x0, y0 = max(0, x), max(0, y)
    x1, y1 = min(bw, x + w), min(bh, y + h)
    if x0 < x1 and y0 < y1:
        buf[y0:y1, x0:x1] = color


def line(
    buf: np.ndarray,
    x0: int,
    y0: int,
    x1: int,
    y1: int,
    color: tuple[int, int, int, int],
) -> None:
    dx = abs(x1 - x0)
    dy = -abs(y1 - y0)
    sx = 1 if x0 < x1 else -1
    sy = 1 if y0 < y1 else -1
    err = dx + dy
    x, y = x0, y0
    while True:
        px(buf, x, y, color)
        if x == x1 and y == y1:
            break
        e2 = 2 * err
        if e2 >= dy:
            err += dy
            x += sx
        if e2 <= dx:
            err += dx
            y += sy


def add_outline(cell: np.ndarray, outline: tuple[int, int, int, int] = OUTLINE) -> np.ndarray:
    h, w, _ = cell.shape
    alpha = cell[:, :, 3] > 0
    padded = np.pad(alpha, 1, mode="constant", constant_values=False)
    neighbors = (
        padded[:-2, 1:-1]
        | padded[2:, 1:-1]
        | padded[1:-1, :-2]
        | padded[1:-1, 2:]
    )
    border = neighbors & (~alpha)
    out = cell.copy()
    out[border] = outline
    return out


def draw_shadow(cell: np.ndarray, cx: int, cy: int, rx: int) -> None:
    rect(cell, cx - rx, cy, rx * 2, 2, SHADOW_RGBA)
    rect(cell, cx - rx + 1, cy - 1, max(1, (rx - 1) * 2), 1, SHADOW_RGBA)


def draw_player_frame(row: int, col: int) -> np.ndarray:
    cell = np.zeros((24, 24, 4), dtype=np.uint8)
    bob = 1 if (row == 0 and col in (1, 2)) else 0
    if row == 1:
        bob = 1 if col in (0, 2) else 0

    if row == 3:
        # Dodge roll tucked silhouettes.
        draw_shadow(cell, 12, 21, 5)
        offsets = [(0, 2), (1, 0), (1, -1), (0, 1)]
        ox, oy = offsets[col]
        cx, cy = 12 + ox, 13 + oy
        rect(cell, cx - 5, cy - 4, 10, 9, CLOAK_MID)
        rect(cell, cx - 4, cy - 5, 8, 2, CLOAK_LIGHT)
        rect(cell, cx - 3, cy - 2, 6, 5, IRON_LIGHT)
        rect(cell, cx - 2, cy - 1, 4, 3, IRON_RIM)
        if col in (1, 2):
            line(cell, cx - 6, cy + 2, cx - 3, cy + 4, DUST_LIGHT)
            line(cell, cx - 5, cy - 2, cx + 3, cy - 4, EMBER)
        else:
            rect(cell, cx - 2, cy - 5, 4, 3, IRON_RIM)
            px(cell, cx + 1, cy - 4, EMBER_GOLD)
        return add_outline(cell)

    draw_shadow(cell, 12, 21, 5)
    body_y = 9 + bob

    # Crimson cloak behind torso.
    cloak_shift = -1 if (row == 1 and col == 1) else (1 if (row == 1 and col == 3) else 0)
    rect(cell, 7 + cloak_shift, body_y + 1, 10, 8, CLOAK_DARK)
    rect(cell, 8 + cloak_shift, body_y, 8, 6, CLOAK_MID)

    # Legs / boots.
    l_leg_x, r_leg_x = 9, 13
    l_leg_y, r_leg_y = 17, 17
    if row == 1:
        strides = [(-1, 1, -1, 0), (0, 0, 0, 0), (1, -1, 0, -1), (0, 0, 0, 0)]
        dlx, drx, dly, dry = strides[col]
        l_leg_x += dlx
        r_leg_x += drx
        l_leg_y += dly
        r_leg_y += dry
    rect(cell, l_leg_x, l_leg_y, 2, 4, IRON_DARK)
    rect(cell, r_leg_x, r_leg_y, 2, 4, IRON_DARK)
    px(cell, l_leg_x, l_leg_y + 3, WOOD_MID)
    px(cell, r_leg_x + 1, r_leg_y + 3, WOOD_MID)

    # Forged-iron breastplate & belt.
    rect(cell, 8, body_y, 8, 8, IRON_MID)
    rect(cell, 9, body_y, 6, 4, IRON_LIGHT)
    rect(cell, 9, body_y, 5, 1, IRON_RIM)
    rect(cell, 8, body_y + 6, 8, 2, WOOD_DARK)
    px(cell, 11, body_y + 6, EMBER_GOLD)
    px(cell, 12, body_y + 6, EMBER)

    # Pauldrons.
    rect(cell, 6, body_y, 3, 3, IRON_LIGHT)
    rect(cell, 15, body_y, 3, 3, IRON_LIGHT)
    px(cell, 7, body_y, STEEL_BRIGHT)
    px(cell, 16, body_y, STEEL_BRIGHT)

    # Helmeted head with ember visor glint.
    head_y = 3 + bob
    rect(cell, 8, head_y, 8, 6, IRON_LIGHT)
    rect(cell, 9, head_y - 1, 6, 1, IRON_RIM)
    rect(cell, 9, head_y, 5, 2, STEEL_BRIGHT)
    rect(cell, 9, head_y + 3, 6, 2, SLATE_DARK)
    px(cell, 10, head_y + 3, EMBER_GOLD)
    px(cell, 13, head_y + 3, EMBER_GOLD)
    # Crest plume.
    rect(cell, 10, head_y - 2, 4, 2, CLOAK_LIGHT)

    if row == 2:
        # 4-frame attack slash.
        if col == 0:
            line(cell, 16, 11, 20, 4, STEEL_BRIGHT)
            line(cell, 17, 11, 21, 5, EMBER)
            rect(cell, 15, 10, 3, 2, WOOD_LIGHT)
        elif col == 1:
            line(cell, 14, 12, 22, 10, STEEL_BRIGHT)
            line(cell, 14, 13, 22, 11, EMBER)
            line(cell, 17, 6, 22, 12, EMBER_GOLD)
            line(cell, 15, 5, 21, 9, PARCHMENT)
        elif col == 2:
            line(cell, 14, 13, 22, 17, STEEL_BRIGHT)
            line(cell, 14, 14, 22, 18, EMBER)
            line(cell, 18, 9, 22, 16, EMBER_GOLD)
        else:
            line(cell, 15, 14, 20, 19, IRON_RIM)
            px(cell, 20, 19, EMBER)
    elif row == 4:
        # 4-frame shield block and molten parry flash.
        sx = 14 if col < 2 else 15
        rect(cell, sx, 8 + bob, 6, 9, WOOD_MID)
        rect(cell, sx + 1, 9 + bob, 4, 7, IRON_MID)
        rect(cell, sx, 8 + bob, 6, 1, IRON_RIM)
        rect(cell, sx, 16 + bob, 6, 1, IRON_RIM)
        px(cell, sx + 2, 12 + bob, EMBER_GOLD)
        if col == 2:
            # Bright parry glint cross.
            line(cell, sx + 2, 6, sx + 2, 18, EMBER_GOLD)
            line(cell, sx - 1, 12, sx + 7, 12, PARCHMENT)
            px(cell, sx + 2, 12, STEEL_BRIGHT)
        elif col == 3:
            rect(cell, sx + 1, 9 + bob, 4, 2, EMBER)
    else:
        # Idle / walk carried sword + buckler.
        sw_y = 11 + bob + (1 if (row == 1 and col == 2) else 0)
        line(cell, 17, sw_y + 2, 20, sw_y - 5, STEEL_BRIGHT)
        line(cell, 18, sw_y + 2, 21, sw_y - 4, EMBER if col % 2 == 0 else IRON_RIM)
        rect(cell, 16, sw_y + 1, 3, 2, EMBER_GOLD)
        rect(cell, 4, 11 + bob, 4, 6, WOOD_MID)
        rect(cell, 5, 12 + bob, 2, 4, IRON_RIM)

    return add_outline(cell)


def draw_goblin_frame(row: int, col: int) -> np.ndarray:
    cell = np.zeros((24, 24, 4), dtype=np.uint8)
    if row == 5:
        # Collapse / dead progression.
        if col == 0:
            draw_shadow(cell, 12, 21, 5)
            rect(cell, 8, 12, 8, 7, GOBLIN_MID)
            rect(cell, 9, 9, 6, 4, GOBLIN_LIGHT)
            px(cell, 10, 10, GOBLIN_EYE)
            line(cell, 16, 14, 20, 18, IRON_RIM)
        elif col == 1:
            draw_shadow(cell, 12, 21, 6)
            rect(cell, 6, 15, 11, 5, GOBLIN_DARK)
            rect(cell, 7, 14, 6, 4, GOBLIN_MID)
            line(cell, 16, 17, 21, 19, IRON_RIM)
        else:
            draw_shadow(cell, 12, 21, 7)
            rect(cell, 5, 17, 13, 4, GOBLIN_DARK)
            rect(cell, 6, 16, 5, 3, GOBLIN_MID)
            rect(cell, 11, 17, 5, 3, WOOD_DARK)
            line(cell, 17, 19, 21, 18, IRON_LIGHT)
            if col == 2:
                px(cell, 9, 15, CLOAK_LIGHT)
        return add_outline(cell)

    bob = 1 if (row in (0, 1) and col in (1, 2)) else 0
    recoil_x = -2 if (row == 4 and col in (0, 1)) else (-1 if (row == 4 and col == 2) else 0)
    draw_shadow(cell, 12 + recoil_x, 21, 5)

    torso_y = 11 + bob
    # Legs.
    lx, rx = 9 + recoil_x, 13 + recoil_x
    if row == 1:
        lx += -1 if col == 0 else (1 if col == 2 else 0)
        rx += 1 if col == 0 else (-1 if col == 2 else 0)
    rect(cell, lx, 17, 2, 4, GOBLIN_DARK)
    rect(cell, rx, 17, 2, 4, GOBLIN_DARK)

    # Leather rags & hunched torso.
    rect(cell, 8 + recoil_x, torso_y, 8, 7, WOOD_DARK)
    rect(cell, 9 + recoil_x, torso_y, 6, 5, WOOD_MID)
    rect(cell, 8 + recoil_x, torso_y + 4, 8, 2, IRON_DARK)

    # Head with pointed ears.
    head_y = 6 + bob
    rect(cell, 8 + recoil_x, head_y, 8, 6, GOBLIN_MID)
    rect(cell, 9 + recoil_x, head_y, 6, 2, GOBLIN_LIGHT)
    # Pointed ears.
    rect(cell, 5 + recoil_x, head_y + 1, 3, 2, GOBLIN_MID)
    px(cell, 4 + recoil_x, head_y + 1, GOBLIN_LIGHT)
    rect(cell, 16 + recoil_x, head_y + 1, 3, 2, GOBLIN_MID)
    px(cell, 19 + recoil_x, head_y + 1, GOBLIN_LIGHT)
    # Glowing eyes & snarl.
    eye_col = HP_PINK if row == 2 else GOBLIN_EYE
    px(cell, 10 + recoil_x, head_y + 3, eye_col)
    px(cell, 13 + recoil_x, head_y + 3, eye_col)
    rect(cell, 10 + recoil_x, head_y + 5, 4, 1, PARCHMENT)

    # Arms & rusted cleaver by state.
    if row == 2:
        # Heavy attack telegraph: overhead cleaver + pulsing amber warning cue.
        lift = min(col, 2)
        rect(cell, 14, 7 - lift, 3, 5, GOBLIN_MID)
        rect(cell, 10, 3 - (lift // 2), 9, 3, IRON_RIM)
        rect(cell, 11, 2, 7, 1, STEEL_BRIGHT)
        # Warning flare diamond above head.
        flare_color = EMBER_GOLD if col % 2 == 1 else EMBER
        px(cell, 12, 0, flare_color)
        rect(cell, 11, 1, 3, 1, flare_color)
        if col >= 2:
            px(cell, 12, 2, PARCHMENT)
    elif row == 3:
        # Heavy downward chop.
        if col == 0:
            line(cell, 15, 7, 22, 11, STEEL_BRIGHT)
            line(cell, 16, 8, 22, 12, EMBER)
        elif col == 1:
            line(cell, 15, 11, 22, 18, STEEL_BRIGHT)
            line(cell, 16, 12, 22, 19, EMBER_GOLD)
            rect(cell, 19, 17, 3, 3, IRON_RIM)
        elif col == 2:
            rect(cell, 17, 16, 4, 4, IRON_LIGHT)
            px(cell, 18, 20, DUST_LIGHT)
            px(cell, 21, 19, DUST_LIGHT)
        else:
            line(cell, 15, 14, 19, 18, IRON_RIM)
    elif row == 4:
        # Hurt flash highlight.
        line(cell, 15 + recoil_x, 12, 18 + recoil_x, 16, IRON_LIGHT)
        if col in (0, 1):
            rect(cell, 9 + recoil_x, head_y, 6, 1, PARCHMENT)
            px(cell, 17, 9, EMBER_GOLD)
            px(cell, 18, 11, HP_PINK)
    else:
        # Idle / walk cleaver held low.
        cy = 13 + bob
        rect(cell, 16, cy, 4, 3, IRON_LIGHT)
        rect(cell, 17, cy, 3, 1, STEEL_BRIGHT)
        rect(cell, 15, cy + 2, 2, 2, WOOD_LIGHT)

    return add_outline(cell)


def generate_player_sheet() -> Image.Image:
    sheet = np.zeros((120, 96, 4), dtype=np.uint8)
    for r in range(5):
        for c in range(4):
            sheet[r * 24 : (r + 1) * 24, c * 24 : (c + 1) * 24] = draw_player_frame(r, c)
    return Image.fromarray(sheet, mode="RGBA")


def generate_goblin_sheet() -> Image.Image:
    sheet = np.zeros((144, 96, 4), dtype=np.uint8)
    for r in range(6):
        for c in range(4):
            sheet[r * 24 : (r + 1) * 24, c * 24 : (c + 1) * 24] = draw_goblin_frame(r, c)
    return Image.fromarray(sheet, mode="RGBA")


def draw_overworld_tile(idx: int, rng: np.random.Generator) -> np.ndarray:
    tile = np.zeros((16, 16, 4), dtype=np.uint8)

    if idx in (0, 1, 2):
        # Grass variants.
        rect(tile, 0, 0, 16, 16, GRASS_MID)
        for _ in range(18):
            x, y = int(rng.integers(0, 16)), int(rng.integers(0, 16))
            px(tile, x, y, GRASS_DARK)
        for _ in range(10 if idx == 0 else 16):
            x, y = int(rng.integers(0, 16)), int(rng.integers(1, 15))
            px(tile, x, y, GRASS_LIGHT)
            if idx == 1:
                px(tile, x, y - 1, GRASS_LIGHT)
        if idx == 2:
            for bx, by in ((3, 4), (11, 10), (7, 13)):
                rect(tile, bx, by, 2, 2, STONE_MID)
                px(tile, bx, by, STONE_LIGHT)
    elif idx == 3:
        # Dirt road.
        rect(tile, 0, 0, 16, 16, DIRT_MID)
        for _ in range(22):
            px(tile, int(rng.integers(0, 16)), int(rng.integers(0, 16)), DIRT_DARK)
        for _ in range(12):
            px(tile, int(rng.integers(0, 16)), int(rng.integers(0, 16)), DIRT_LIGHT)
    elif idx == 4:
        # Grass-dirt transition edge.
        rect(tile, 0, 0, 16, 16, DIRT_MID)
        rect(tile, 0, 0, 16, 6, GRASS_MID)
        for x in range(16):
            edge_y = 6 + (1 if x % 3 == 0 else 0)
            px(tile, x, edge_y, GRASS_DARK)
            px(tile, x, edge_y - 1, GRASS_LIGHT)
        for _ in range(10):
            px(tile, int(rng.integers(0, 16)), int(rng.integers(8, 16)), DIRT_DARK)
    elif idx in (5, 6):
        # Cobblestone A / B.
        rect(tile, 0, 0, 16, 16, STONE_DARK)
        stones = (
            [(1, 1, 6, 6), (8, 1, 7, 5), (1, 8, 8, 7), (10, 7, 5, 8)]
            if idx == 5
            else [(1, 1, 4, 6), (6, 1, 9, 6), (1, 8, 7, 7), (9, 8, 6, 7)]
        )
        for sx, sy, sw, sh in stones:
            rect(tile, sx, sy, sw, sh, STONE_MID)
            rect(tile, sx, sy, sw - 1, 1, STONE_LIGHT)
            rect(tile, sx, sy, 1, sh - 1, STONE_LIGHT)
    elif idx == 7:
        # Town plaza tile.
        rect(tile, 0, 0, 16, 16, STONE_MID)
        rect(tile, 0, 0, 16, 1, STONE_DARK)
        rect(tile, 0, 0, 1, 16, STONE_DARK)
        rect(tile, 1, 1, 14, 1, STONE_LIGHT)
        rect(tile, 1, 1, 1, 14, STONE_LIGHT)
        rect(tile, 6, 6, 4, 4, IRON_MID)
        rect(tile, 7, 7, 2, 2, IRON_RIM)
    elif idx == 8:
        # Stone wall top.
        rect(tile, 0, 0, 16, 16, STONE_LIGHT)
        rect(tile, 0, 13, 16, 3, STONE_DARK)
        rect(tile, 0, 0, 16, 2, IRON_RIM)
        for x in (5, 11):
            line(tile, x, 2, x, 12, STONE_MID)
    elif idx == 9:
        # Stone wall brick face.
        rect(tile, 0, 0, 16, 16, STONE_DARK)
        for row_y, shift in ((1, 0), (6, 4), (11, 2)):
            for bx in range(-4, 16, 8):
                rect(tile, bx + shift, row_y, 7, 4, STONE_MID)
                rect(tile, bx + shift, row_y, 7, 1, STONE_LIGHT)
    elif idx == 10:
        # Stone wall corner.
        rect(tile, 0, 0, 16, 16, STONE_DARK)
        rect(tile, 1, 1, 14, 14, STONE_MID)
        rect(tile, 1, 1, 14, 2, IRON_RIM)
        rect(tile, 1, 1, 2, 14, IRON_RIM)
        rect(tile, 5, 5, 6, 6, STONE_LIGHT)
    elif idx == 11:
        # Cliff upper lip.
        rect(tile, 0, 0, 16, 16, STONE_DARK)
        rect(tile, 0, 0, 16, 5, GRASS_MID)
        rect(tile, 0, 5, 16, 2, GRASS_DARK)
        rect(tile, 0, 7, 16, 3, STONE_LIGHT)
        rect(tile, 0, 10, 16, 6, STONE_MID)
    elif idx == 12:
        # Cliff lower rockface.
        rect(tile, 0, 0, 16, 16, STONE_DARK)
        for sx, sy, sw, sh in ((0, 0, 7, 9), (8, 0, 8, 7), (1, 10, 14, 5)):
            rect(tile, sx, sy, sw, sh, STONE_MID)
            rect(tile, sx, sy, sw, 2, STONE_LIGHT)
    elif idx == 13:
        # Wooden fence over grass.
        rect(tile, 0, 0, 16, 16, GRASS_MID)
        rect(tile, 0, 5, 16, 2, WOOD_MID)
        rect(tile, 0, 10, 16, 2, WOOD_MID)
        rect(tile, 2, 2, 3, 12, WOOD_DARK)
        rect(tile, 11, 2, 3, 12, WOOD_DARK)
        rect(tile, 2, 2, 2, 11, WOOD_LIGHT)
        rect(tile, 11, 2, 2, 11, WOOD_LIGHT)
    elif idx == 14:
        # Ruin pillar.
        rect(tile, 0, 0, 16, 16, GRASS_DARK)
        rect(tile, 4, 1, 8, 14, STONE_MID)
        rect(tile, 3, 1, 10, 3, STONE_LIGHT)
        rect(tile, 3, 12, 10, 3, STONE_DARK)
        line(tile, 6, 4, 6, 11, IRON_RIM)
        line(tile, 9, 4, 9, 11, STONE_DARK)
    elif idx == 15:
        # Crypt arch stone entrance.
        rect(tile, 0, 0, 16, 16, STONE_MID)
        rect(tile, 3, 4, 10, 12, SLATE_DARK)
        rect(tile, 4, 3, 8, 2, SLATE_DARK)
        rect(tile, 1, 1, 14, 2, STONE_LIGHT)
        px(tile, 7, 7, EMBER)
        px(tile, 8, 7, EMBER)
    elif idx in (16, 17):
        # Water A / B.
        rect(tile, 0, 0, 16, 16, WATER_MID)
        rect(tile, 0, 0, 16, 16, WATER_DARK)
        rect(tile, 0, 1, 16, 14, WATER_MID)
        shift = 0 if idx == 16 else 4
        for ry in (3, 8, 13):
            x0 = (ry * 3 + shift) % 10
            rect(tile, x0, ry, 5, 1, WATER_LIGHT)
            rect(tile, (x0 + 8) % 13, ry + 1, 3, 1, WATER_DARK)
    elif idx == 18:
        # Water shore edge.
        rect(tile, 0, 0, 16, 16, WATER_MID)
        rect(tile, 0, 0, 16, 5, DIRT_MID)
        rect(tile, 0, 5, 16, 2, DIRT_DARK)
        rect(tile, 0, 7, 16, 1, WATER_LIGHT)
        rect(tile, 3, 11, 5, 1, WATER_LIGHT)
    elif idx == 19:
        # Bridge planks.
        rect(tile, 0, 0, 16, 16, WOOD_DARK)
        for y in range(1, 16, 4):
            rect(tile, 0, y, 16, 3, WOOD_MID)
            rect(tile, 0, y, 16, 1, WOOD_LIGHT)
    elif idx == 20:
        # Bridge rail over water.
        rect(tile, 0, 0, 16, 16, WATER_MID)
        rect(tile, 0, 8, 16, 8, WOOD_MID)
        rect(tile, 0, 3, 16, 3, WOOD_LIGHT)
        rect(tile, 2, 2, 3, 10, WOOD_DARK)
        rect(tile, 11, 2, 3, 10, WOOD_DARK)
    elif idx == 21:
        # Pine canopy.
        rect(tile, 0, 0, 16, 16, GRASS_DARK)
        rect(tile, 6, 1, 4, 3, PINE_LIGHT)
        rect(tile, 4, 4, 8, 4, PINE_MID)
        rect(tile, 2, 8, 12, 6, PINE_DARK)
        rect(tile, 4, 8, 8, 3, PINE_MID)
        rect(tile, 5, 5, 4, 2, PINE_LIGHT)
    elif idx == 22:
        # Pine trunk base.
        rect(tile, 0, 0, 16, 16, GRASS_MID)
        rect(tile, 5, 0, 6, 6, PINE_DARK)
        rect(tile, 6, 5, 4, 9, WOOD_DARK)
        rect(tile, 7, 5, 2, 8, WOOD_MID)
        rect(tile, 4, 13, 8, 2, GRASS_DARK)
    elif idx == 23:
        # Twilight bush.
        rect(tile, 0, 0, 16, 16, GRASS_MID)
        rect(tile, 2, 4, 12, 9, PINE_DARK)
        rect(tile, 3, 3, 10, 7, PINE_MID)
        rect(tile, 5, 4, 6, 3, PINE_LIGHT)
        px(tile, 6, 8, CLOAK_LIGHT)
        px(tile, 10, 7, EMBER)
    elif idx == 24:
        # Interior timber floor.
        rect(tile, 0, 0, 16, 16, WOOD_DARK)
        for y in (0, 4, 8, 12):
            rect(tile, 0, y + 1, 16, 3, WOOD_MID)
            rect(tile, 0, y + 1, 16, 1, WOOD_LIGHT)
            px(tile, (y * 3 + 5) % 15, y + 2, WOOD_DARK)
    elif idx == 25:
        # Roof shingle.
        rect(tile, 0, 0, 16, 16, CLOAK_DARK)
        for y in (1, 6, 11):
            for x in range(0, 16, 4):
                rect(tile, x, y, 3, 4, CLOAK_MID)
                rect(tile, x, y, 3, 1, CLOAK_LIGHT)
    elif idx == 26:
        # Forge anvil with glowing coals.
        rect(tile, 0, 0, 16, 16, STONE_DARK)
        rect(tile, 1, 1, 14, 14, STONE_MID)
        rect(tile, 3, 4, 10, 4, IRON_DARK)
        rect(tile, 4, 4, 8, 2, IRON_RIM)
        rect(tile, 6, 8, 4, 4, IRON_DARK)
        rect(tile, 4, 11, 8, 3, IRON_MID)
        rect(tile, 2, 12, 3, 2, EMBER)
        px(tile, 3, 12, EMBER_GOLD)
    elif idx == 27:
        # Merchant stall awning.
        rect(tile, 0, 0, 16, 16, WOOD_DARK)
        for x in range(0, 16, 4):
            col = CLOAK_MID if (x // 4) % 2 == 0 else PARCHMENT
            rect(tile, x, 1, 4, 7, col)
        rect(tile, 1, 9, 14, 5, WOOD_MID)
        rect(tile, 2, 10, 12, 2, WOOD_LIGHT)
    elif idx == 28:
        # Wooden supply crate.
        rect(tile, 0, 0, 16, 16, STONE_DARK)
        rect(tile, 2, 2, 12, 12, WOOD_MID)
        rect(tile, 2, 2, 12, 2, WOOD_LIGHT)
        rect(tile, 2, 12, 12, 2, WOOD_DARK)
        line(tile, 3, 3, 12, 12, WOOD_DARK)
        line(tile, 12, 3, 3, 12, WOOD_DARK)
    elif idx in (29, 30, 31):
        # Wall torch: unlit, lit frame A, lit frame B.
        rect(tile, 0, 0, 16, 16, STONE_MID)
        rect(tile, 6, 7, 4, 7, WOOD_DARK)
        rect(tile, 7, 7, 2, 6, WOOD_LIGHT)
        rect(tile, 5, 6, 6, 2, IRON_RIM)
        if idx == 30:
            rect(tile, 6, 3, 4, 3, EMBER)
            rect(tile, 7, 1, 2, 3, EMBER_GOLD)
            px(tile, 7, 2, PARCHMENT)
        elif idx == 31:
            rect(tile, 5, 3, 6, 3, EMBER_DARK)
            rect(tile, 6, 2, 4, 3, EMBER)
            rect(tile, 7, 0, 2, 3, EMBER_GOLD)
            px(tile, 8, 2, PARCHMENT)
    return tile


def generate_overworld_tileset() -> Image.Image:
    rng = np.random.default_rng(SEED)
    sheet = np.zeros((64, 128, 4), dtype=np.uint8)
    for idx in range(32):
        r, c = divmod(idx, 8)
        sheet[r * 16 : (r + 1) * 16, c * 16 : (c + 1) * 16] = draw_overworld_tile(idx, rng)
    return Image.fromarray(sheet, mode="RGBA")


def draw_vfx_frame(row: int, col: int) -> np.ndarray:
    cell = np.zeros((32, 32, 4), dtype=np.uint8)
    cx, cy = 16, 16
    if row == 0:
        # Steel-to-ember crescent slash arc.
        radii = [9, 12, 13, 11]
        r_outer = radii[col]
        angles = [(-0.9, 0.2), (-1.2, 1.0), (-0.4, 1.3), (0.3, 1.4)]
        a0, a1 = angles[col]
        for y in range(32):
            for x in range(32):
                dx, dy = x - cx, y - cy
                dist = (dx * dx + dy * dy) ** 0.5
                ang = float(np.arctan2(dy, dx))
                if (r_outer - 3.5) <= dist <= r_outer and a0 <= ang <= a1:
                    if dist >= r_outer - 1.3:
                        px(cell, x, y, PARCHMENT if col < 2 else EMBER_GOLD)
                    elif dist >= r_outer - 2.4:
                        px(cell, x, y, EMBER)
                    else:
                        px(cell, x, y, EMBER_DARK)
    elif row == 1:
        # Impact sparks burst.
        spread = [4, 7, 10, 12][col]
        if col < 2:
            rect(cell, cx - 2, cy - 2, 4, 4, PARCHMENT)
        dirs = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)]
        for dx, dy in dirs:
            sx = cx + dx * spread
            sy = cy + dy * spread
            color = EMBER_GOLD if col <= 1 else EMBER
            px(cell, sx, sy, color)
            if col < 3:
                px(cell, sx - dx, sy - dy, EMBER_DARK)
    elif row == 2:
        # Dodge dust cloud.
        blobs = [
            [(14, 18, 4), (17, 17, 3)],
            [(10, 18, 4), (15, 15, 5), (20, 18, 4)],
            [(8, 17, 3), (15, 13, 4), (22, 17, 3), (16, 20, 3)],
            [(7, 16, 2), (16, 12, 2), (23, 16, 2)],
        ]
        for bx, by, br in blobs[col]:
            rect(cell, bx - br, by - br + 1, br * 2, max(2, br * 2 - 2), DUST_DARK)
            rect(cell, bx - br + 1, by - br, max(2, br * 2 - 2), max(2, br * 2 - 2), DUST_LIGHT)
    elif row == 3:
        # Heavy telegraph warning diamond and exclamation flare.
        rad = [6, 9, 11, 8][col]
        for y in range(32):
            for x in range(32):
                d = abs(x - cx) + abs(y - cy)
                if d == rad or d == rad - 1:
                    px(cell, x, y, EMBER_GOLD if col % 2 == 0 else EMBER)
                elif d < rad - 1 and d >= rad - 3 and col >= 1:
                    px(cell, x, y, EMBER_DARK)
        # Crisp exclamation mark inside diamond.
        rect(cell, cx - 1, cy - 5, 2, 6, PARCHMENT)
        rect(cell, cx - 1, cy + 3, 2, 2, EMBER_GOLD)
    return add_outline(cell)


def generate_vfx_sheet() -> Image.Image:
    sheet = np.zeros((128, 128, 4), dtype=np.uint8)
    for r in range(4):
        for c in range(4):
            sheet[r * 32 : (r + 1) * 32, c * 32 : (c + 1) * 32] = draw_vfx_frame(r, c)
    return Image.fromarray(sheet, mode="RGBA")


def draw_ui_icon(row: int, col: int) -> np.ndarray:
    cell = np.zeros((16, 16, 4), dtype=np.uint8)
    if row == 0:
        if col == 0:
            # Sword (Attack).
            line(cell, 3, 12, 12, 3, STEEL_BRIGHT)
            line(cell, 4, 12, 12, 4, EMBER)
            line(cell, 4, 8, 8, 12, EMBER_GOLD)
            rect(cell, 2, 11, 3, 3, WOOD_LIGHT)
        elif col == 1:
            # Dodge boot.
            rect(cell, 5, 3, 5, 8, WOOD_MID)
            rect(cell, 5, 9, 8, 4, WOOD_LIGHT)
            line(cell, 2, 6, 4, 6, EMBER_GOLD)
            line(cell, 1, 9, 4, 9, PARCHMENT)
        elif col == 2:
            # Shield (Block).
            rect(cell, 3, 2, 10, 8, IRON_MID)
            rect(cell, 4, 10, 8, 2, IRON_MID)
            rect(cell, 6, 12, 4, 2, IRON_MID)
            rect(cell, 4, 3, 8, 1, IRON_RIM)
            rect(cell, 7, 5, 2, 6, EMBER_GOLD)
            rect(cell, 5, 7, 6, 2, EMBER)
        elif col == 3:
            # Sprint wing.
            line(cell, 2, 11, 12, 4, PARCHMENT)
            line(cell, 3, 12, 13, 6, EMBER_GOLD)
            line(cell, 5, 12, 13, 9, EMBER)
            rect(cell, 9, 3, 4, 2, STEEL_BRIGHT)
        elif col == 4:
            # Pause bars.
            rect(cell, 3, 3, 4, 10, PARCHMENT)
            rect(cell, 9, 3, 4, 10, PARCHMENT)
            rect(cell, 3, 3, 4, 2, EMBER_GOLD)
            rect(cell, 9, 3, 4, 2, EMBER_GOLD)
        elif col == 5:
            # Heart (HP).
            rect(cell, 3, 4, 4, 4, HP_RED)
            rect(cell, 9, 4, 4, 4, HP_RED)
            rect(cell, 2, 5, 12, 4, HP_RED)
            rect(cell, 4, 9, 8, 2, HP_RED)
            rect(cell, 6, 11, 4, 2, HP_RED)
            rect(cell, 7, 13, 2, 1, HP_RED)
            rect(cell, 4, 5, 2, 2, HP_PINK)
        elif col == 6:
            # Stamina bolt.
            line(cell, 9, 2, 5, 8, STAMINA_LIGHT)
            line(cell, 10, 2, 6, 8, STAMINA_GREEN)
            rect(cell, 5, 7, 6, 2, STAMINA_LIGHT)
            line(cell, 10, 8, 6, 14, STAMINA_LIGHT)
            line(cell, 9, 8, 5, 14, STAMINA_GREEN)
        elif col == 7:
            # Health potion flask.
            rect(cell, 6, 2, 4, 2, WOOD_LIGHT)
            rect(cell, 6, 4, 4, 2, PEWTER)
            rect(cell, 4, 6, 8, 7, HP_RED)
            rect(cell, 5, 7, 2, 4, HP_PINK)
            rect(cell, 5, 13, 6, 1, CLOAK_DARK)
        elif col == 8:
            # Lit torch.
            rect(cell, 7, 7, 2, 7, WOOD_MID)
            rect(cell, 5, 6, 6, 2, IRON_RIM)
            rect(cell, 5, 3, 6, 3, EMBER)
            rect(cell, 6, 1, 4, 3, EMBER_GOLD)
            px(cell, 7, 2, PARCHMENT)
        elif col == 9:
            # Backpack.
            rect(cell, 3, 4, 10, 10, WOOD_MID)
            rect(cell, 4, 3, 8, 2, WOOD_LIGHT)
            rect(cell, 3, 8, 10, 2, WOOD_DARK)
            rect(cell, 7, 8, 2, 3, EMBER_GOLD)
        return add_outline(cell)

    # Row 1: bevel patches, joystick parts, rarity badges, warning emblem.
    if col == 0:
        rect(cell, 0, 0, 16, 16, IRON_RIM)
        rect(cell, 1, 1, 14, 14, IRON_MID)
        rect(cell, 1, 14, 14, 1, SLATE_DARK)
        rect(cell, 14, 1, 1, 14, SLATE_DARK)
        return cell
    if col == 1:
        rect(cell, 0, 0, 16, 16, EMBER)
        rect(cell, 1, 1, 14, 14, (0x3D, 0x47, 0x61, 0xFF))
        rect(cell, 1, 1, 14, 1, EMBER_GOLD)
        return cell
    if col == 2:
        rect(cell, 0, 0, 16, 16, IRON_RIM)
        rect(cell, 1, 1, 14, 14, SLATE_DARK)
        return cell
    if col == 3:
        # Joystick outer ring.
        for y in range(16):
            for x in range(16):
                d = ((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
                if 5.5 <= d <= 7.4:
                    px(cell, x, y, IRON_RIM)
                elif d < 5.5:
                    px(cell, x, y, (0x14, 0x18, 0x24, 0xB0))
        return cell
    if col == 4:
        # Joystick inner knob.
        for y in range(16):
            for x in range(16):
                d = ((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
                if d <= 5.5:
                    px(cell, x, y, EMBER if d > 3.5 else EMBER_GOLD)
        return add_outline(cell)
    if col in (5, 6, 7, 8):
        # Rarity badge gems: Common, Uncommon, Rare, Epic.
        badge_colors = [STEEL_BRIGHT, STAMINA_LIGHT, RARE_BLUE, EPIC_PURPLE]
        color = badge_colors[col - 5]
        rect(cell, 2, 2, 12, 12, SLATE_DARK)
        rect(cell, 3, 3, 10, 10, IRON_MID)
        for y in range(16):
            for x in range(16):
                if abs(x - 7.5) + abs(y - 7.5) <= 4.5:
                    px(cell, x, y, color)
        px(cell, 7, 6, PARCHMENT)
        return add_outline(cell)

    # col == 9: Warning emblem.
    for y in range(2, 14):
        half = (y - 2) // 2 + 1
        rect(cell, 8 - half, y, half * 2, 1, EMBER)
    rect(cell, 7, 5, 2, 5, SLATE_DARK)
    rect(cell, 7, 11, 2, 2, SLATE_DARK)
    return add_outline(cell)


def generate_ui_icons() -> Image.Image:
    sheet = np.zeros((32, 160, 4), dtype=np.uint8)
    for r in range(2):
        for c in range(10):
            sheet[r * 16 : (r + 1) * 16, c * 16 : (c + 1) * 16] = draw_ui_icon(r, c)
    return Image.fromarray(sheet, mode="RGBA")


def save_deterministic(img: Image.Image, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    img.save(path, format="PNG", compress_level=9, optimize=False)


def main() -> None:
    specs = [
        ("player_sheet.png", generate_player_sheet(), (96, 120), (4, 5)),
        ("goblin_sheet.png", generate_goblin_sheet(), (96, 144), (4, 6)),
        ("overworld_tileset.png", generate_overworld_tileset(), (128, 64), (8, 4)),
        ("vfx_sheet.png", generate_vfx_sheet(), (128, 128), (4, 4)),
        ("ui_icons.png", generate_ui_icons(), (160, 32), (10, 2)),
    ]

    for filename, img, expected_size, (cols, rows) in specs:
        assert img.mode == "RGBA", f"{filename}: expected RGBA, got {img.mode}"
        assert img.size == expected_size, f"{filename}: expected {expected_size}, got {img.size}"
        arr = np.asarray(img)
        cw = expected_size[0] // cols
        ch = expected_size[1] // rows
        for r in range(rows):
            for c in range(cols):
                cell = arr[r * ch : (r + 1) * ch, c * cw : (c + 1) * cw]
                opaque = int((cell[:, :, 3] > 0).sum())
                assert opaque > 0, f"{filename}: cell ({c}, {r}) is empty"
        out_path = OUT_DIR / filename
        save_deterministic(img, out_path)
        print(f"Generated {out_path.relative_to(OUT_DIR.parent.parent)} ({img.size[0]}x{img.size[1]}, {cols}x{rows})")


if __name__ == "__main__":
    main()
