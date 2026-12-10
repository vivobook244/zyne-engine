# Controllable Character Showcase Asset

The runnable showcase uses the **EvonX Knight rigged character**.

- Source: https://evonx.ai/free-game-assets/rigged-3d-characters
- License: CC0 1.0 (public-domain dedication; commercial use permitted)
- Asset format: GLB / glTF 2.0
- Rig: 24-bone humanoid skeleton
- Required clips: `Idle`, `Walk`, `Run`, `Jump`, and `Fall down`
- Expected local filename: `evonx-knight-rigged.glb`

The asset is intentionally not committed as a binary. Download it automatically from the source page's published model path:

```bash
bash scripts/download_controllable_character_asset.sh
```

Then run the showcase from the repository root:

```bash
cargo run --locked -p zyne-runtime --example controllable_character_showcase
```

The example validates the five required animation names at startup. It does not silently substitute a missing clip.
