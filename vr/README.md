# OVERSLOP on Steam Frame

This Windows x64 preview puts you at the runner's spawn in the basin. Look around
and lean to inspect the waterfall, waterwheel and storefront. The first tracked
head position sets the origin. A runtime recenter sets it again. Exit through SteamVR.

## Controls

| Input | Action |
| --- | --- |
| Left stick | Walk relative to head direction, up to 2.52 m/s on level ground |
| Right stick left or right | Turn 30 degrees, then center the stick before turning again |
| Right controller | Position the grip and aim the barrel |
| A | Start the first wave or replay it after victory or defeat |
| Right trigger | Shoot once per press along the barrel |
| Right secondary button (B on Frame) | Swap Sidewinder and Arc Comet |

Center the sticks and release the buttons after returning from the dashboard.
Walking uses the game's 60 Hz movement and collision code within 35 metres
of spawn. The scenery loads once. Lighting, water, foliage and decals use
simplified shaders.

Fight nine bots from the first wave. Sidewinder deals 36 base damage.
Arc Comet deals 22 and chains to nearby enemies. Orange enemies are
attacking. A white flash confirms a hit. The strip beside the grip tracks
your 100 HP and turns solid cyan on victory or red on defeat. Press A
again to restore health and start another wave at your current position.
Shots are unlimited. Ammunition, audio and haptics are pending.

## Run from the repository root

Use the normal OVERSLOP engine setup with a clean checkout at the revision in
the root Cargo.toml. Install Rust via rustup, the Windows C++ tools, Bun, a
Vulkan driver and SPIRV-Tools v2025.1. Put spirv-val on PATH or set SPIRV_VAL
to the full executable path.

```powershell
bun vr/run.mjs inspect
bun vr/run.mjs build
```

The first command runs offscreen without opening OpenXR. To enable Vulkan
validation, install the Khronos validation layer and set EXACT_VK_VALIDATE=1.
The second command stages the checksum-verified x64 OpenXR loader next to
the development binary. For a tracked session, connect Steam Frame to the PC,
start streaming and make SteamVR the active OpenXR runtime. Then run

```powershell
bun vr/run.mjs pcvr
```

The launcher bakes the shader and passes the manifest digest to Exact before
building. The separate Cargo workspace pins exact3-vr and redirects its Exact
dependencies to the game's engine, including the Vulkan backend. This keeps
the host, shader baker and game on one version of the shared types.

## Offscreen verification

The Windows Vulkan check renders two 960 x 960 views with 64 mm between eyes.
It moves the head 15 cm to the right and renders again with the same GPU
resources. The fence edge must move left in both comparisons. Inspect
`vr/target/debug/{basin,lean}-{0,1}.png` for the latest results.
The same run checks both guns, a trigger press and tracking loss. Input
tests compare 90 and 120 Hz walking, snap turns and focus recovery.
The combat checks cover firing after a turn, incoming damage, defeat and
restart. Inspect the wave, flight and attack image pairs in the same folder.

| Synthetic pose | Left eye | Right eye |
| --- | --- | --- |
| Spawn | ![Left eye at spawn](proof/basin-0.png) | ![Right eye at spawn](proof/basin-1.png) |
| Lean right | ![Left eye after leaning](proof/lean-0.png) | ![Right eye after leaning](proof/lean-1.png) |
| Sidewinder firing | ![Left muzzle](proof/fire-0.png) | ![Right muzzle](proof/fire-1.png) |
| Arc Comet | ![Left rifle](proof/comet-0.png) | ![Right rifle](proof/comet-1.png) |

These are offscreen Vulkan captures. Steam Frame tracking, optical comfort
and sustained performance still need a live playtest.
