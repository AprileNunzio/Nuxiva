**[🇬🇧 English]** · [🇮🇹 Italiano](../../it/guides/build-nxpkg-algorithm.md) · [🇫🇷 Français](../../fr/guides/build-nxpkg-algorithm.md) · [🇪🇸 Español](../../es/guides/build-nxpkg-algorithm.md)

# Build & Sign `.nxpkg` Algorithm Packages

## 1. In Simple Words (For Everyone)
Think of `.nxpkg` packages like **safe LEGO bricks for intelligence**.
Want a better hand-gesture detector or a custom robot planner? You snap in a new `.nxpkg` brick from port `8080`. If it ever misbehaves or crashes, Nuxiva automatically falls back to the built-in core brick without stopping the robot!

## 2. Practical Guide
1. Scaffold an algorithm for an anatomical slot (e.g. `senses.vision.gesture`).
2. Declare minimal permissions in `manifest.json` (`network: false`, `filesystem: "none"`, `actuators: false`).
3. Run the automated contract tests & sign with your Ed25519 author key.
4. Install via **Port 8080 → Algorithms** — **Auto-Fit** checks RAM/VRAM/CPU compatibility automatically.

## 3. Technical & Scientific Specification
- **Sandbox**: Forbidden imports (`subprocess`, `socket`, raw `os` filesystem access) are rejected statically and at runtime (`scripts/ci/fs_boundary.py` + `anatomy_platform`).
- **Cryptographic Trust**: Every `.nxpkg` archive embeds an Ed25519 signature verified against trusted author fingerprints before loading.
- **Hot Fallback**: On exception or timeout, the slot router falls back deterministically to the native Rust core (e.g. `nuxiva_gesture_core`).
