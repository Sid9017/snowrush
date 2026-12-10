# SnowRush

A 3D cartoon penguin downhill skiing & snowboarding arcade game inspired by **Frostbeaks**, built on the **Gizlet Rust + raylib 6.0** architecture.

## Highlights

- **Supercell-Style Hero Penguin**: Chunky 1:2 silhouette, thick expressive eyebrows, bright beanie with snow goggles, fluttering striped scarf, 3-band stylized toon shading, rim lighting, and crisp ink outlines.
- **Twin Skis vs Snowboard**:
  - **Twin Skis**: Forward alpine stance with twin neon-gold skis & poles, twin parallel snow tracks, higher top speed & glare-ice control.
  - **Snowboard**: 62° sideways regular stance on a flame-orange twin-tip board, wide single carving trench, faster turns & spins, +20% trick score bonus.
- **Endless Procedural Mountain**:
  - Deterministic seeded slopes with 5 looping alpine bands (*Alpine Forest*, *Glacier Field*, *Boulder Gorge*, *Icefall*, *Summit Night*) and narrowing ski corridors.
  - Carve, tuck for speed, launch kickers & step drops for spins/flips/grabs, smash snowmen/fences/slalom gates to extend combos, surf glare ice, collect herrings, get balled on boulder clips, and outrun the avalanche (hold `Q` / `L` to look back).
  - Dynamic sky & lighting cycling through Alpine Morning, Golden Hour, Twilight Squall, and Aurora Night.

## Controls

| Action | Keyboard | Gamepad / Gizlet |
| --- | --- | --- |
| Steer / Air Spin | `A` / `D` or `←` / `→` | D-Pad / Left Stick |
| Hop / Grab in air | `Space` / `K` / `Enter` | `A` |
| Tuck for speed | `Shift` / `S` / `J` | `B` / `R` |
| Air Front / Back Flip | `W` / `S` or `↑` / `↓` | `Up` / `Down` |
| Switch Skis / Snowboard | `Tab` / `I` | `X` |
| Look Back at Avalanche | `Q` | `L` |
| Pause | `Esc` / `P` | `Start` |
| Switch Language (EN/中文) | `L` / `O` | `Select` |

## Build, Test & Package

```bash
./scripts/dev.sh run
./scripts/dev.sh test
./scripts/dev.sh package aarch64-apple-darwin
./scripts/dev.sh shots
```
