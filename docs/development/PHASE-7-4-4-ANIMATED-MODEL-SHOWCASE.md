# Phase 7.4.4.4 — Animated glTF Showcase

**Status:** showcase asset and runtime render path implemented; physical-GPU visual review pending.

## Reproducible sample asset

The showcase uses [Fox.glb](../../assets/showcase/fox/Fox.glb), pinned from KhronosGroup/glTF-Sample-Assets revision `e124e8d8d7330a5372bc2b4d00d39a4a9d7997ea`. The upstream Git blob SHA is `1ef5c0d05658caea339680fe581aa2c8302b3365`, matching the checked-in binary exactly.

The model includes a skinned mesh and three animation cycles: `Survey`, `Walk`, and `Run`. Attribution and per-contribution licensing are recorded in [the asset README](../../assets/showcase/fox/README.md) and [LICENSE.md](../../assets/showcase/fox/LICENSE.md).

## Runtime path

The new `Application::run_scene_with_animated_models` entry point runs the variable update, advances registered imported-model animation controllers, synchronizes material/texture and imported primitive GPU resources, then renders the bound imported-model instances. The same joint-palette batch reaches the lit geometry and directional-shadow passes.

The example creates a procedural ground receiver as a second imported-model asset so the fox and its shadow are submitted in the same render frame.

## Run

From the repository root:

```bash
cargo run --locked -p zyne-runtime --example animated_model_showcase
```

Controls:

| Key / input | Action |
|---|---|
| `1` | Select Survey |
| `2` | Select Walk |
| `3` | Select Run |
| `Space` | Pause / resume |
| `Home` | Pause at the initial pose |
| `End` | Pause at the final pose |
| `Left` / `Right` | Step the paused clip by 0.1 seconds |
| `R` | Resume looping playback |
| Right mouse drag | Orbit camera |
| Middle mouse drag | Pan camera |
| Mouse wheel | Zoom |

The importer acceptance test loads the checked-in GLB and evaluates initial, middle, and final samples for all three clips. This is automated data/runtime validation; it does not replace visual inspection.

## Physical-GPU visual acceptance record

**Pending user execution on Intel UHD Graphics 770 (Vulkan).** After running the example, inspect and record:

- Survey, Walk, and Run at initial, middle, and final samples
- Visible skin deformation at joints, with no exploding vertices or pose discontinuities
- Character remains grounded and the camera framing remains useful
- Directional shadow follows the animated silhouette and remains spatially coherent
- No missing texture, flicker, z-fighting, or GPU validation errors

Record the GPU adapter/driver, date, selected clip and sample time, plus screenshots or a short capture. Do not mark 7.4.4.4 or full 7.4.4 accepted until this physical-GPU visual review is complete.
