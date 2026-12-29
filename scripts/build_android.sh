#!/usr/bin/env bash
set -euo pipefail

readonly REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readonly NDK_VERSION="27.3.13750724"
readonly ANDROID_API="26"
readonly MAX_APK_BYTES=157286400 # 150 MiB (PRD < 150 MB)

export ANDROID_HOME="${ANDROID_HOME:-/opt/android-sdk}"
export ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:-${ANDROID_HOME}}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-${ANDROID_HOME}/ndk/${NDK_VERSION}}"
export ANDROID_NDK_ROOT="${ANDROID_NDK_HOME}"
export JAVA_HOME="${JAVA_HOME:-/usr/lib/jvm/java-21-openjdk-amd64}"

BUILD_TOOLS_DIR="${ANDROID_HOME}/build-tools/35.0.0"
if [[ ! -d "${BUILD_TOOLS_DIR}" ]]; then
  BUILD_TOOLS_DIR="$(find "${ANDROID_HOME}/build-tools" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -n 1)"
fi

readonly AAPT2="${BUILD_TOOLS_DIR}/aapt2"
readonly APKSIGNER="${BUILD_TOOLS_DIR}/apksigner"
readonly JNI_LIBS_DIR="${REPO_ROOT}/android/app/src/main/jniLibs"
readonly ABI_DIR="${JNI_LIBS_DIR}/arm64-v8a"
readonly NDK_LIBCXX="${ANDROID_NDK_HOME}/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so"
readonly APK_PATH="${REPO_ROOT}/android/app/build/outputs/apk/debug/app-debug.apk"

for req in "${ANDROID_HOME}" "${ANDROID_NDK_HOME}" "${JAVA_HOME}" "${NDK_LIBCXX}"; do
  if [[ ! -e "${req}" ]]; then
    echo "ERROR: Required Android toolchain path missing: ${req}" >&2
    echo "Run 'bash scripts/bootstrap_env.sh' first." >&2
    exit 1
  fi
done

for tool in cargo cargo-ndk gradle readelf file unzip "${AAPT2}" "${APKSIGNER}"; do
  if ! command -v "${tool}" >/dev/null 2>&1 && [[ ! -x "${tool}" ]]; then
    echo "ERROR: Required tool not found: ${tool}" >&2
    exit 1
  fi
done

echo "[1/4] Building arm64-v8a native library via cargo-ndk (API ${ANDROID_API})..."
mkdir -p "${ABI_DIR}"
cargo ndk \
  --manifest-path "${REPO_ROOT}/Cargo.toml" \
  -t arm64-v8a \
  -P "${ANDROID_API}" \
  -o "${JNI_LIBS_DIR}" \
  build --release --lib

# Copy libc++_shared.so without linking libexiled_forge.so against both static and shared C++ STLs.
cp -f "${NDK_LIBCXX}" "${ABI_DIR}/libc++_shared.so"

echo "[2/4] Verifying native ELF artifacts..."
for so in "${ABI_DIR}/libexiled_forge.so" "${ABI_DIR}/libc++_shared.so"; do
  test -s "${so}"
  readelf -h "${so}" | grep -q 'Machine:.*AArch64'
  file "${so}" | grep -q 'ELF 64-bit LSB shared object, ARM aarch64'
done

echo "DT_NEEDED for libexiled_forge.so:"
readelf -d "${ABI_DIR}/libexiled_forge.so" | grep 'NEEDED' || true
echo "ELF LOAD alignment (16KB check):"
readelf -l "${ABI_DIR}/libexiled_forge.so" | grep -E 'LOAD|0x4000' | head -n 6 || true

echo "[3/4] Assembling signed debug APK via Gradle..."
gradle -p "${REPO_ROOT}/android" --no-daemon assembleDebug
test -s "${APK_PATH}"

echo "[4/4] Validating APK metadata, signature, assets, permissions & size..."
BADGING="$("${AAPT2}" dump badging "${APK_PATH}")"
grep -q "package: name='com.exiledforge.rpg'" <<< "${BADGING}"
grep -q "minSdkVersion:'${ANDROID_API}'" <<< "${BADGING}"
grep -q "targetSdkVersion:'35'" <<< "${BADGING}"
grep -q "native-code: 'arm64-v8a'" <<< "${BADGING}"
grep -q "launchable-activity: name='com.exiledforge.rpg.MainActivity'" <<< "${BADGING}"

PERMS="$("${AAPT2}" dump permissions "${APK_PATH}")"
if grep -q 'android.permission.INTERNET' <<< "${PERMS}"; then
  echo "ERROR: Offline violation: APK requests android.permission.INTERNET" >&2
  exit 1
fi

"${APKSIGNER}" verify --verbose "${APK_PATH}"

APK_ENTRIES="$(unzip -Z1 "${APK_PATH}")"
REQUIRED_ENTRIES=(
  "AndroidManifest.xml"
  "classes.dex"
  "lib/arm64-v8a/libexiled_forge.so"
  "lib/arm64-v8a/libc++_shared.so"
  "assets/data/items.ron"
  "assets/data/enemies.ron"
  "assets/data/quests.ron"
  "assets/data/npcs.ron"
  "assets/data/dialogues.ron"
  "assets/data/recipes.ron"
  "assets/data/classes.ron"
  "assets/data/skills.ron"
  "assets/data/companions.ron"
  "assets/data/regions.ron"
  "assets/maps/overworld.ldtk"
  "assets/maps/dungeons/sunken_crypt.ldtk"
  "assets/sprites/player_sheet.png"
  "assets/sprites/goblin_sheet.png"
  "assets/sprites/overworld_tileset.png"
  "assets/sprites/vfx_sheet.png"
  "assets/sprites/ui_icons.png"
  "assets/audio/bgm_day.wav"
  "assets/audio/bgm_night.wav"
  "assets/audio/bgm_dungeon.wav"
  "assets/audio/ambience_rain.wav"
  "assets/audio/ambience_fog.wav"
  "assets/audio/sfx_swing.wav"
  "assets/audio/sfx_hit.wav"
  "assets/audio/sfx_dodge.wav"
  "assets/audio/sfx_parry.wav"
  "assets/audio/sfx_spell.wav"
  "assets/audio/sfx_heal.wav"
)

for entry in "${REQUIRED_ENTRIES[@]}"; do
  if ! grep -Fxq "${entry}" <<< "${APK_ENTRIES}"; then
    echo "ERROR: Missing expected APK entry: ${entry}" >&2
    exit 1
  fi
done

APK_SIZE_BYTES="$(stat -c%s "${APK_PATH}")"
APK_SIZE_MB="$(awk "BEGIN { printf \"%.2f\", ${APK_SIZE_BYTES} / 1048576 }")"
if (( APK_SIZE_BYTES >= MAX_APK_BYTES )); then
  echo "ERROR: APK size ${APK_SIZE_MB} MiB exceeds 150 MiB budget (${APK_SIZE_BYTES} bytes)" >&2
  exit 1
fi

echo "=== Android APK Verification PASSED ==="
echo "APK:  ${APK_PATH}"
echo "Size: ${APK_SIZE_MB} MiB (${APK_SIZE_BYTES} bytes < ${MAX_APK_BYTES})"
echo "ABI:  arm64-v8a (minSdk ${ANDROID_API}, targetSdk 35, 100% offline)"
