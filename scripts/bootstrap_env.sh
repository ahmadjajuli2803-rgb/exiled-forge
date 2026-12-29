#!/usr/bin/env bash
set -euo pipefail

readonly NDK_VERSION="27.3.13750724"
readonly CARGO_NDK_VERSION="4.1.2"
readonly ANDROID_SDK_DIR="${ANDROID_HOME:-/opt/android-sdk}"
readonly NDK_DIR="${ANDROID_SDK_DIR}/ndk/${NDK_VERSION}"

readonly APT_PACKAGES=(
  libasound2-dev
  libudev-dev
  libwayland-dev
  libxkbcommon-dev
  libxcursor-dev
  libxi-dev
  libxrandr-dev
  mesa-vulkan-drivers
  vulkan-tools
  mold
)

echo "[1/4] Checking Linux Bevy & Vulkan apt dependencies..."
missing_pkgs=()
for pkg in "${APT_PACKAGES[@]}"; do
  if ! dpkg-query -W -f='${Status}' "$pkg" 2>/dev/null | grep -qx 'install ok installed'; then
    missing_pkgs+=("$pkg")
  fi
done

if (( ${#missing_pkgs[@]} > 0 )); then
  echo "Installing missing apt packages: ${missing_pkgs[*]}"
  sudo DEBIAN_FRONTEND=noninteractive apt-get update -qq
  sudo DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${missing_pkgs[@]}"
else
  echo "All apt packages already installed."
fi

echo "[2/4] Checking Android NDK ${NDK_VERSION}..."
NDK_CLANG="${NDK_DIR}/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang"
if [[ ! -x "${NDK_CLANG}" || ! -f "${NDK_DIR}/source.properties" ]]; then
  echo "Installing ndk;${NDK_VERSION} into ${ANDROID_SDK_DIR}..."
  # Bounded answer buffer avoids SIGPIPE (exit 141) under set -o pipefail.
  printf 'y\ny\ny\ny\ny\ny\ny\ny\ny\ny\n' | sdkmanager --sdk_root="${ANDROID_SDK_DIR}" "ndk;${NDK_VERSION}"
else
  echo "Android NDK ${NDK_VERSION} already installed at ${NDK_DIR}."
fi

echo "[3/4] Checking Rust target aarch64-linux-android..."
if ! rustup target list --installed | grep -qx 'aarch64-linux-android'; then
  rustup target add aarch64-linux-android
else
  echo "Rust target aarch64-linux-android already installed."
fi

echo "[4/4] Checking cargo-ndk ${CARGO_NDK_VERSION}..."
if ! command -v cargo-ndk >/dev/null 2>&1 || ! cargo ndk --version | grep -q "${CARGO_NDK_VERSION}"; then
  cargo install cargo-ndk --version "${CARGO_NDK_VERSION}" --locked
else
  echo "cargo-ndk ${CARGO_NDK_VERSION} already installed."
fi

echo "=== Post-install Verification ==="
pkg-config --exists alsa libudev wayland-client xkbcommon x11
echo "pkg-config: OK (alsa, libudev, wayland-client, xkbcommon, x11)"

mold --version

vulkan_summary="$(vulkaninfo --summary 2>&1 || true)"
if ! grep -qiE 'llvmpipe|lavapipe' <<< "${vulkan_summary}"; then
  echo "ERROR: software Vulkan (llvmpipe/lavapipe) not detected in vulkaninfo --summary" >&2
  echo "${vulkan_summary}" >&2
  exit 1
fi
echo "vulkaninfo: OK (llvmpipe/lavapipe detected)"

rustup target list --installed | grep -qx 'aarch64-linux-android'
cargo ndk --version

test -x "${NDK_CLANG}"
test -f "${NDK_DIR}/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so"
test -f "${NDK_DIR}/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/26/libaaudio.so"
echo "NDK ${NDK_VERSION}: OK (clang, libc++_shared.so, API-26 libaaudio.so verified)"
echo "Bootstrap complete."
