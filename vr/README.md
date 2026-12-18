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
| Right trigger | Fire along the barrel or sweep with Fang. Hold to repeat |
| B / Y | Select the next / previous weapon |
| Right stick click | Reload a partially used magazine |
| X or click the left stick | Open Settings and pause the fight |

Center the sticks and release the buttons after returning from the dashboard.
Walking uses the game's 60 Hz movement and collision code within 35 metres
of spawn. The scenery loads once. The meadow follows the player using
the same world tiles as the browser.

Press A to fight the nine bots in wave one. Raise your left hand to see
the radar and kill count. The top of the radar follows your gaze. Red
chevrons mark distant targets. They turn gold during a windup. Wounded
bots show a health bar. The enemy director uses the tracked head pose.

The segmented strip by your right hand tracks your 100 HP. Incoming damage
flashes at the edge of your vision. Press A after victory or defeat to
restore health and refill all magazines at your current position.

## Weapons and reloads

You start with Sidewinder. All eight weapons are available at base tier,
including before you start a wave. Press B to cycle in the order below
or Y to go back. Each weapon keeps its own rounds when you switch.

| Weapon | Rounds | Attack |
| --- | ---: | --- |
| Sidewinder | 12 | Every third round echoes to nearby enemies |
| Arc Comet | 16 | Lightning chains between targets |
| Solar Flare | 10 | Explodes and sets nearby enemies on fire |
| Void Prism | 8 | Pierces and freezes up to two targets |
| Wildfire | 4 | Ignites enemies in a wide fan |
| Fang | — | Sweeps nearby enemies on a trigger pull |
| Breacher-12 | 6 | Heavy impact with a shockwave |
| Yellowjacket | 24 | Rapid fire |

The panel above the health strip shows your weapon and remaining rounds.
Its edges turn red at a quarter magazine. Click the right stick to reload
early or wait for an empty magazine to reload automatically. The cyan bar
tracks the animation. Weapon changes and firing resume once it finishes.
The left hand stays tracked throughout. There is no manual magazine grab.

Damage numbers show the health lost on each hit. Smoke, sparks and knockout
bursts stay at the impact as you turn, move or swap guns. The right glove
and gun kick together without moving the camera or changing the shot.

## Audio and haptics

PCVR uses the Windows default output when it gains focus. SteamVR controls
where that audio is sent. The game leaves system volume and device settings
alone. Gunshots, hits and enemy attacks pan as you turn. Walking changes
from footsteps to splashes in the water. The basin ambience and the rhythm
and motion parts of the original score loop under the fight.

Each weapon has its own firing pulse. The trigger hand also taps on weapon
changes and at three points in the reload animation. The left hand confirms hits and
kills. Both hands signal the start of a wave and incoming damage. Only
tracked hands receive requests. Leaving focus clears pending sounds.

Open Settings with X. The bottom three rows adjust Effects, Music and
Haptics independently, from Off to 100% in 25% steps. The defaults are
75%, 50% and 75%. Changing Effects previews a hit. Changing Haptics previews
a pulse in the left hand. Save with A or cancel with B. Older six-byte
graphics preferences still load. Graphics presets leave these levels alone.

## Graphics

Start with **High**, the default on a fresh install. Press X or click the
left stick. Move the left stick up or down to select a row, left or right
to preview changes. Center the stick between moves. Press A to save or B to
cancel. X or a second stick click also saves. Preferences live in
`%LOCALAPPDATA%\Overslop\pcvr-v1.bin`. SteamVR controls eye resolution.

| Preset | MSAA | Meadow | Sun shadows | Reflections | Ink outlines | Cloud layers |
| --- | --- | --- | --- | --- | --- | --- |
| Performance | Off | Off | Hard | Sky | Off | 1 |
| Balanced | Off | Near | Soft | Sky | On | 1 |
| High | 4× | Full | Soft | Basin | On | 2 |
| Ultra | 4× | Extended | Soft | Basin | On | 4 |

All six settings can be changed individually. The basin reflection traces
each eye against the static landscape survey. Enemies and moving parts stay
out of that reflection. The VR renderer uses the browser's paint masks,
sun and lamp maps, terrain survey and vegetation. The two renderers share
the particle shapes, strike paths, mist, ground contact shadows and bird
routes. Both eyes use the same effect positions and animation phase.
The wrist HUD and damage vignette are specific to VR. Some prop animations
and surface shading still differ. Later waves, bosses, powers and shop
upgrades are outside this preview.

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

Append a preset to override saved preferences for this launch, for example
`bun vr/run.mjs pcvr ultra`. Save from Settings to keep it.

The launcher bakes the shader and passes the manifest digest to Exact before
building. The separate Cargo workspace pins exact3-vr and redirects its Exact
dependencies to the game's engine, including the Vulkan backend. This keeps
the host, shader baker and game on one version of the shared types.

## Offscreen verification

The Windows Vulkan check renders two 960 x 960 views with 64 mm between eyes.
It moves the head 15 cm to the right and renders again with the same GPU
resources. The fence edge must move left in both comparisons. Inspect
`vr/target/debug/{basin,lean}-{0,1}.png` for the latest results.
The same run renders all eight weapons and a Breacher reload. Input tests
cover held fire, reload timing and cues, retained ammunition, 90 and 120 Hz
walking, snap turns and focus recovery.
The combat checks cover firing after a turn, incoming damage, defeat and
restart. Inspect the wave, flight and attack image pairs in the same folder.
The far fixture checks a drone and its marker 56 metres ahead. Contact
and debris capture an Arc Comet kill and chain hit seven ticks apart.
Radar, clear and down cover the wrist display and both replay prompts.
The verification also checks fixed-world materials, a 1 mm motion over the
pool, animated falls and a paused graphics edit followed by cancellation.
Use `bun vr/run.mjs inspect ultra` to check a particular preset.

The offscreen tests mix the real bank at 44.1 and 48 kHz and check the
OpenXR pulse requests. They do not play sound or vibrate hardware.
A separate ignored test, `silent_output_callback`, opens the Windows
default endpoint and waits for a silent buffer request. In SteamVR, check
that shots reach the headset, hit confirmations reach the left hand
and the dashboard silences playback. Confirm a held trigger stays quiet
when focus returns until you release and press it again.

Run `bun vr/run.mjs bench high` to measure 2048 × 2048 pixels per eye in
the first wave at spawn, beside the pool and during repeated Arc Comet
chains with both hands tracked. Each view warms up for 30 pairs
and measures 120 pairs with animation enabled. Timings include CPU frame
preparation and a GPU drain per pair. They exclude image readback, validation,
OpenXR, the compositor, encoding and streaming.

| Synthetic pose | Left eye | Right eye |
| --- | --- | --- |
| Spawn | ![Left eye at spawn](proof/basin-0.png) | ![Right eye at spawn](proof/basin-1.png) |
| Lean right | ![Left eye after leaning](proof/lean-0.png) | ![Right eye after leaning](proof/lean-1.png) |
| Sidewinder firing | ![Left muzzle](proof/fire-0.png) | ![Right muzzle](proof/fire-1.png) |
| Arc Comet | ![Left rifle](proof/comet-0.png) | ![Right rifle](proof/comet-1.png) |
| Breacher reload | ![Left reload](proof/reload-0.png) | ![Right reload](proof/reload-1.png) |
| Chain hit | ![Left impact](proof/contact-0.png) | ![Right impact](proof/contact-1.png) |
| First wave | ![Left radar](proof/radar-0.png) | ![Right radar](proof/radar-1.png) |
| Pool | ![Left reflection](proof/pool-0.png) | ![Right reflection](proof/pool-1.png) |
| Graphics | ![Left settings](proof/graphics-0.png) | ![Right settings](proof/graphics-1.png) |

These are offscreen Vulkan captures. Steam Frame tracking, optical comfort
and sustained performance still need a live playtest.
