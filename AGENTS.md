# Working on SnowRush

SnowRush is a 3D downhill skiing and snowboarding arcade game built on the Gizlet Rust + raylib 6.0 architecture (`raylib-sys = "6.0"`, `gizlet-device-input`, 640×480 virtual HUD canvas, custom GLSL toon + ink outline shaders).

- Run locally: `./scripts/dev.sh run`
- Run tests: `./scripts/dev.sh test`
- Build release: `./scripts/dev.sh build`
- Capture headless visual checks: `SNOWRUSH_CAPTURE=out.png SNOWRUSH_SCENE=title_skis cargo run --release`
- Keep all gameplay playable with D-pad/stick, A (hop/grab), B/R1 (tuck), X (switch Skis/Snowboard), L1 (look back), Start, and Select at 640×480.
