#!/usr/bin/env python3
"""Generate deterministic LDtk 16px-grid maps for Exiled Forge.

Outputs:
- assets/maps/overworld.ldtk (4x3 grid of 512x512 px / 32x32 tile chunks)
- assets/maps/dungeons/sunken_crypt.ldtk (640x480 px handcrafted dungeon)
"""

from __future__ import annotations

import json
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
TILE = 16
CHUNK_TILES = 32
CHUNK_PX = TILE * CHUNK_TILES  # 512


def make_int_grid_layer(grid: list[int], width: int, height: int, level_uid: int) -> dict:
    return {
        "__identifier": "Collisions",
        "__type": "IntGrid",
        "__cWid": width,
        "__cHei": height,
        "__gridSize": TILE,
        "__opacity": 1,
        "__pxTotalOffsetX": 0,
        "__pxTotalOffsetY": 0,
        "__tilesetDefUid": None,
        "__tilesetRelPath": None,
        "levelId": level_uid,
        "layerDefUid": 1,
        "intGridCsv": grid,
        "autoLayerTiles": [],
        "gridTiles": [],
        "entityInstances": [],
    }


def make_entity(
    ident: str,
    entity_uid: int,
    px_x: int,
    px_y: int,
    fields: dict[str, object] | None = None,
) -> dict:
    field_instances = []
    if fields:
        for k, v in fields.items():
            if isinstance(v, bool):
                ftype = "Bool"
            elif isinstance(v, int):
                ftype = "Int"
            elif isinstance(v, float):
                ftype = "Float"
            else:
                ftype = "String"
            field_instances.append(
                {
                    "__identifier": k,
                    "__type": ftype,
                    "__value": v,
                    "defUid": 0,
                }
            )
    return {
        "__identifier": ident,
        "__grid": [px_x // TILE, px_y // TILE],
        "__pivot": [0.5, 0.5],
        "__tags": [],
        "__tile": None,
        "__smartColor": "#F08A38",
        "width": TILE,
        "height": TILE,
        "defUid": entity_uid,
        "px": [px_x, px_y],
        "fieldInstances": field_instances,
    }


def make_entities_layer(entities: list[dict], width: int, height: int, level_uid: int) -> dict:
    return {
        "__identifier": "Entities",
        "__type": "Entities",
        "__cWid": width,
        "__cHei": height,
        "__gridSize": TILE,
        "__opacity": 1,
        "__pxTotalOffsetX": 0,
        "__pxTotalOffsetY": 0,
        "__tilesetDefUid": None,
        "__tilesetRelPath": None,
        "levelId": level_uid,
        "layerDefUid": 2,
        "intGridCsv": [],
        "autoLayerTiles": [],
        "gridTiles": [],
        "entityInstances": entities,
    }


def make_defs() -> dict:
    return {
        "layers": [
            {
                "__type": "IntGrid",
                "identifier": "Collisions",
                "uid": 1,
                "gridSize": TILE,
                "intGridValues": [
                    {"value": 1, "identifier": "Wall", "color": "#2A3142"},
                    {"value": 2, "identifier": "Water", "color": "#2C6EC2"},
                ],
            },
            {
                "__type": "Entities",
                "identifier": "Entities",
                "uid": 2,
                "gridSize": TILE,
            },
        ],
        "entities": [],
        "tilesets": [],
        "enums": [],
        "externalEnums": [],
        "levelFields": [],
    }


def build_overworld() -> dict:
    cols = 4
    rows = 3
    levels = []

    # Tile semantics: 0 = walkable grass/road, 1 = solid wall/cliff/building, 2 = road decor (walkable)
    for cy in range(rows):
        for cx in range(cols):
            uid = cy * cols + cx + 1
            grid = [0] * (CHUNK_TILES * CHUNK_TILES)
            region = "Oakhaven" if cx <= 1 and cy == 0 else "AshwoodWilds"

            def set_cell(tx: int, ty: int, val: int) -> None:
                if 0 <= tx < CHUNK_TILES and 0 <= ty < CHUNK_TILES:
                    grid[ty * CHUNK_TILES + tx] = val

            # Perimeter outer world walls (1 tile thick)
            if cx == 0:
                for ty in range(CHUNK_TILES):
                    set_cell(0, ty, 1)
            if cx == cols - 1:
                for ty in range(CHUNK_TILES):
                    set_cell(CHUNK_TILES - 1, ty, 1)
            if cy == 0:
                for tx in range(CHUNK_TILES):
                    set_cell(tx, 0, 1)
            if cy == rows - 1:
                for tx in range(CHUNK_TILES):
                    set_cell(tx, CHUNK_TILES - 1, 1)

            # Clear east-west road across row cy == 0 (tiles ty 14..18) so player sprints freely across 4 chunks.
            # Keep western perimeter x = 16 solid and free along +Y for wall-slide checks.
            if (cx, cy) == (0, 0):
                # Town houses placed well north/south of spawn road (spawn at local 256,256 -> tile 16,16).
                for ty in range(4, 8):
                    for tx in range(8, 13):
                        set_cell(tx, ty, 1)
                for ty in range(4, 8):
                    for tx in range(19, 24):
                        set_cell(tx, ty, 1)
                for ty in range(23, 27):
                    for tx in range(2, 7):
                        set_cell(tx, ty, 1)
                # Keep road strip clear from west wall tx=1 to tx=31 at ty=14..18.
                for ty in range(14, 19):
                    for tx in range(1, CHUNK_TILES):
                        set_cell(tx, ty, 0)
            elif (cx, cy) == (1, 0):
                # Stone bridge/outpost flanks leaving road ty=14..18 wide open.
                for ty in range(6, 9):
                    for tx in range(14, 18):
                        set_cell(tx, ty, 1)
                for ty in range(22, 25):
                    for tx in range(14, 18):
                        set_cell(tx, ty, 1)
            elif cx in (2, 3) and cy == 0:
                # Forest boulders off the main road.
                for tx, ty in [(8, 8), (9, 8), (22, 9), (10, 24), (24, 23)]:
                    set_cell(tx, ty, 1)
            elif (cx, cy) == (0, 1):
                # Continuous southern ruin wall south of spawn so wall-slide checks slide cleanly along +X.
                for tx in range(10, 25):
                    set_cell(tx, 22, 1)
                for tx, ty in [(6, 7), (7, 7), (20, 12)]:
                    set_cell(tx, ty, 1)
            else:
                # Scatter small stone ruins in southern chunks.
                for tx, ty in [(6, 7), (7, 7), (20, 12), (24, 22), (25, 22)]:
                    set_cell(tx, ty, 1)

            entities: list[dict] = []
            wx = cx * CHUNK_PX
            wy = cy * CHUNK_PX

            if (cx, cy) == (0, 0):
                entities.append(make_entity("PlayerSpawn", 10, 256, 256))
                # Town NPCs in Oakhaven (local pixel coords; converted cleanly in engine)
                entities.append(make_entity("NpcSpawn", 20, 192, 192, {"npc_id": "merchant_tomas"}))
                entities.append(make_entity("NpcSpawn", 21, 320, 192, {"npc_id": "blacksmith_doran"}))
                entities.append(make_entity("NpcSpawn", 22, 224, 336, {"npc_id": "miller_bram"}))
                entities.append(make_entity("NpcSpawn", 23, 352, 240, {"npc_id": "captain_aldric"}))
                entities.append(make_entity("NpcSpawn", 24, 160, 320, {"npc_id": "innkeeper_mara"}))
                entities.append(make_entity("NpcSpawn", 25, 112, 208, {"npc_id": "vesper_nightbroker", "night_only": True}))
                # Close-range hostile goblins & crypt rats outside Oakhaven town aggro radius
                entities.append(make_entity("EnemySpawn", 30, 416, 288, {"enemy_id": "goblin"}))
                entities.append(make_entity("EnemySpawn", 31, 472, 192, {"enemy_id": "goblin"}))
                entities.append(make_entity("EnemySpawn", 32, 176, 448, {"enemy_id": "crypt_rat"}))
                entities.append(make_entity("EnemySpawn", 33, 240, 448, {"enemy_id": "crypt_rat"}))
                entities.append(make_entity("EnemySpawn", 34, 304, 448, {"enemy_id": "crypt_rat"}))
                entities.append(make_entity("EnemySpawn", 35, 368, 448, {"enemy_id": "crypt_rat"}))
                entities.append(make_entity("EnemySpawn", 36, 432, 448, {"enemy_id": "crypt_rat"}))
                entities.append(make_entity("EnemySpawn", 37, 480, 448, {"enemy_id": "crypt_rat"}))
                entities.append(make_entity("EnemySpawn", 38, 400, 400, {"enemy_id": "crypt_rat"}))
                entities.append(make_entity("EnemySpawn", 39, 464, 400, {"enemy_id": "crypt_rat"}))
                entities.append(make_entity("DungeonPortal", 40, 448, 128, {"dungeon_id": "sunken_crypt"}))
                entities.append(make_entity("RiftPortal", 41, 448, 432, {"dungeon_id": "endless_rift"}))
                entities.append(make_entity("WallTorch", 50, 208, 144))
                entities.append(make_entity("WallTorch", 51, 304, 144))

            if (cx, cy) == (1, 0):
                # Autonomous bandit vs town_guard patrol skirmish along the road.
                entities.append(make_entity("EnemySpawn", 30, 128, 256, {"enemy_id": "town_guard"}))
                entities.append(make_entity("EnemySpawn", 31, 176, 256, {"enemy_id": "bandit"}))
                entities.append(make_entity("EnemySpawn", 32, 104, 176, {"enemy_id": "goblin"}))
                entities.append(make_entity("EnemySpawn", 33, 384, 288, {"enemy_id": "goblin"}))
                entities.append(make_entity("EnemySpawn", 34, 224, 320, {"enemy_id": "crypt_rat"}))
                entities.append(make_entity("EnemySpawn", 35, 256, 320, {"enemy_id": "crypt_rat"}))
                entities.append(make_entity("EnemySpawn", 36, 288, 160, {"enemy_id": "shadow_stalker", "nocturnal_only": True}))

            if (cx, cy) == (2, 0):
                entities.append(make_entity("EnemySpawn", 30, 160, 240, {"enemy_id": "goblin"}))
                entities.append(make_entity("EnemySpawn", 31, 320, 272, {"enemy_id": "bandit"}))
                entities.append(make_entity("EnemySpawn", 32, 240, 176, {"enemy_id": "wraith", "nocturnal_only": True}))

            if (cx, cy) == (0, 1):
                entities.append(make_entity("EnemySpawn", 30, 200, 140, {"enemy_id": "goblin"}))
                entities.append(make_entity("EnemySpawn", 31, 300, 240, {"enemy_id": "shadow_stalker", "nocturnal_only": True}))

            levels.append(
                {
                    "identifier": f"Chunk_{cx}_{cy}",
                    "uid": uid,
                    "worldX": wx,
                    "worldY": wy,
                    "pxWid": CHUNK_PX,
                    "pxHei": CHUNK_PX,
                    "bgColor": "#141824",
                    "fieldInstances": [
                        {"__identifier": "region", "__type": "String", "__value": region, "defUid": 0}
                    ],
                    "layerInstances": [
                        make_int_grid_layer(grid, CHUNK_TILES, CHUNK_TILES, uid),
                        make_entities_layer(entities, CHUNK_TILES, CHUNK_TILES, uid),
                    ],
                }
            )

    return {
        "jsonVersion": "1.5.3",
        "worldLayout": "Free",
        "worldGridWidth": CHUNK_PX,
        "worldGridHeight": CHUNK_PX,
        "defaultGridSize": TILE,
        "bgColor": "#141824",
        "defs": make_defs(),
        "levels": levels,
    }


def build_sunken_crypt() -> dict:
    # 40x30 tiles = 640x480 px handcrafted dungeon
    w_tiles = 40
    h_tiles = 30
    grid = [1] * (w_tiles * h_tiles)

    def carve(x0: int, y0: int, x1: int, y1: int) -> None:
        for ty in range(y0, y1):
            for tx in range(x0, x1):
                if 1 <= tx < w_tiles - 1 and 1 <= ty < h_tiles - 1:
                    grid[ty * w_tiles + tx] = 0

    # Entry hall, central chamber, secret vault, boss sanctum.
    carve(2, 10, 12, 20)   # Entry hall
    carve(11, 13, 16, 17)  # Entry corridor
    carve(15, 8, 26, 22)   # Central chamber
    carve(18, 2, 24, 7)    # Secret vault north (connected via secret door at y=7)
    carve(25, 13, 30, 17)  # Boss corridor
    carve(29, 7, 38, 23)   # Boss sanctum
    # Secret door starts blocked (tile 1) at (20..22, 7) until lever pulled
    grid[7 * w_tiles + 20] = 1
    grid[7 * w_tiles + 21] = 1

    entities = [
        make_entity("PlayerSpawn", 10, 80, 240),
        make_entity("WallTorch", 20, 64, 176),
        make_entity("WallTorch", 21, 160, 176),
        make_entity("WallTorch", 22, 288, 144),
        make_entity("WallTorch", 23, 512, 144),
        make_entity("FloorTrap", 30, 128, 240, {"trap_id": "crypt_trap_1", "damage": 14}),
        make_entity("ArrowTrap", 31, 304, 240, {"trap_id": "crypt_trap_2", "damage": 16}),
        make_entity("PuzzleLever", 40, 272, 160, {"lever_id": "crypt_lever_1", "unlocks": "secret_vault_door"}),
        make_entity("SecretDoor", 41, 328, 120, {"door_id": "secret_vault_door"}),
        make_entity("LoreNote", 50, 112, 208, {
            "note_id": "crypt_note_1",
            "text": "The wardens sealed the lower hearth after the iron bell cracked. Pull the east lever to unbar the vault.",
        }),
        make_entity("TreasureChest", 60, 336, 72, {"chest_id": "crypt_chest_1", "item_id": "sunforged_blade"}),
        make_entity("EnemySpawn", 70, 288, 208, {"enemy_id": "skeleton_knight"}),
        make_entity("EnemySpawn", 71, 352, 288, {"enemy_id": "skeleton_knight"}),
        make_entity("BossSpawn", 72, 528, 240, {"enemy_id": "crypt_warden_boss"}),
        make_entity("ExitPortal", 80, 48, 240),
    ]

    return {
        "jsonVersion": "1.5.3",
        "worldLayout": "Free",
        "worldGridWidth": w_tiles * TILE,
        "worldGridHeight": h_tiles * TILE,
        "defaultGridSize": TILE,
        "bgColor": "#0B0E16",
        "defs": make_defs(),
        "levels": [
            {
                "identifier": "SunkenCrypt_Main",
                "uid": 100,
                "worldX": 0,
                "worldY": 0,
                "pxWid": w_tiles * TILE,
                "pxHei": h_tiles * TILE,
                "bgColor": "#0B0E16",
                "fieldInstances": [
                    {"__identifier": "region", "__type": "String", "__value": "SunkenCrypt", "defUid": 0}
                ],
                "layerInstances": [
                    make_int_grid_layer(grid, w_tiles, h_tiles, 100),
                    make_entities_layer(entities, w_tiles, h_tiles, 100),
                ],
            }
        ],
    }


def main() -> None:
    maps_dir = REPO_ROOT / "assets" / "maps"
    dungeons_dir = maps_dir / "dungeons"
    dungeons_dir.mkdir(parents=True, exist_ok=True)

    overworld_path = maps_dir / "overworld.ldtk"
    overworld_path.write_text(json.dumps(build_overworld(), indent=2) + "\n", encoding="utf-8")

    crypt_path = dungeons_dir / "sunken_crypt.ldtk"
    crypt_path.write_text(json.dumps(build_sunken_crypt(), indent=2) + "\n", encoding="utf-8")

    print(f"Wrote {overworld_path}")
    print(f"Wrote {crypt_path}")


if __name__ == "__main__":
    main()
