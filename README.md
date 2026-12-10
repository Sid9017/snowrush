# SnowRush · 极速雪冲

A 3D Supercell-style chibi penguin downhill skiing & snowboarding arcade game inspired by **Frostbeaks**, built with the **Gizlet Rust + raylib 6.0** architecture.

## Highlights

- **Supercell-Style Hero Penguin**: Chunky 1:2 silhouette, thick expressive eyebrows, bright beanie with snow goggles, fluttering striped scarf, 3-band stylized toon shading, rim lighting, and crisp ink outlines.
- **Twin Skis vs Snowboard**:
  - **Twin Skis**: Forward alpine stance with twin neon-gold skis & poles, twin parallel snow tracks, higher top speed & glare-ice control.
  - **Snowboard**: 62° sideways regular stance on a flame-orange twin-tip board, wide single carving trench, faster turns & spins, +20% trick score bonus.
- **Frostbeaks Core Loop**:
  - Deterministic seeded endless mountain with 5 looping alpine bands (*Alpine Forest*, *Glacier Field*, *Boulder Gorge*, *Icefall*, *Summit Night*) and narrowing ski corridors.
  - Carve, tuck for speed (trading turn authority), launch kickers & step drops for spins/flips/grabs, smash snowmen/fences/slalom gates to keep combos alive, surf glare ice, collect herrings, get rolled into a snowball on boulder clips, and outrun the avalanche (hold `Q` / `L1` to look back!).
  - Dynamic sky & lighting cycling through Alpine Morning, Golden Hour, Twilight Squall, and Aurora Night.

## Controls

| Action | Keyboard | Gamepad / Gizlet |
| --- | --- | --- |
| Steer / Air Spin | `A` / `D` or `←` / `→` | D-Pad / Left Stick |
| Hop / Grab in air | `Space` / `K` / `Enter` | `A` |
| Tuck for speed | `Shift` / `S` / `J` | `B` / `R1` |
| Air Front / Back Flip | `W` / `S` or `↑` / `↓` | `Up` / `Down` |
| Switch Skis / Snowboard | `Tab` / `I` | `X` |
| Look Back at Avalanche | `Q` | `L1` |
| Pause | `Esc` / `P` | `Start` |
| Switch Language (中文/EN) | `L` / `O` | `Select` |

## Build & Run

```bash
./scripts/dev.sh run
./scripts/dev.sh test
```
