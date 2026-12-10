# Controllable Character Showcase Asset

The runnable showcase uses the **Vuena Knight rigged character**.

- Source: https://github.com/Vuena/free-low-poly-characters-cc0
- License: CC0 1.0 (public-domain dedication; commercial use permitted)
- Asset format: GLB / glTF 2.0
- Rig: 22-bone humanoid skeleton
- Required clips: `idle`, `walk`, `run`, `jump`, and `fall`
- Expected local filename: `vuena-knight.glb`

The asset is intentionally not committed as a binary. Download the verified GLB directly from the creator's public CC0 repository:

```bash
bash scripts/download_controllable_character_asset.sh
```

Then run the showcase from the repository root:

```bash
cargo run --locked -p zyne-runtime --example controllable_character_showcase
```

The example validates the five required animation names at startup. It does not silently substitute a missing clip.
