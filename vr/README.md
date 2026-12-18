# OVERSLOP on Steam Frame

This Windows x64 preview puts you at the runner's spawn in the basin. Look around
and lean to inspect the waterfall, waterwheel and storefront. The first tracked
head position sets the origin. A runtime recenter sets it again. Exit through SteamVR.

## Controls

| Input | Action |
| --- | --- |
| Left stick | Walk relative to head direction, up to 2.52 m/s on level ground |
| Left stick click while moving | Sprint up to 6.24 m/s. Click again or center the stick to walk |
| X | Jump. Tap for a short hop or hold for more height |
| Left trigger | Aim with the left hand, hold to grapple, release to coast |
| Right stick left or right | Turn 30 degrees, then center the stick before turning again |
| Right controller | Position the grip and aim the barrel |
| A | Start the first wave or replay it after victory or defeat |
| Right trigger | Fire along the barrel or sweep with Fang. Hold to repeat |
| Right stick up / down | Next / previous weapon. Center the stick between selections |
| Right stick click | Reload a partially used magazine |
| D-pad down or View | Open Settings and pause the fight |

Center the sticks and release the buttons after returning from the dashboard.
Traversal uses the game's 60 Hz movement and collision code across the
kilometre-wide basin. Scenery follows the player through all eight districts.
The map perimeter and the closed gates of the Hollow Court still block travel.

The default **Equipment** view shows a floating weapon on the right and a
mechanical grapple launcher on the left. To restore the original gloves,
press D-pad down, change **Hands** to **Gloves** and press A. This preference is
independent of the graphics preset and leaves the controls unchanged.

Press A to fight the nine bots in wave one. Raise the launcher to see
the radar and kill count above it. The top of the radar follows your gaze. Red
chevrons mark distant targets. They turn gold during a windup. Wounded
bots show a health bar. The enemy director uses the tracked head pose.

The segmented strip by your right hand tracks your 100 HP. Incoming damage
flashes at the edge of your vision. Press A after victory or defeat to
restore health and refill all magazines at your current position.

### Change bindings

Press D-pad down, then flick the right stick sideways to switch between
**Settings** and **Controls**. Move the left stick up or down to choose an
action and left or right to change its binding. Center the stick between moves.
Jump, sprint, next weapon, previous weapon and reload can use X, either
stick click, either grip, or right stick up or down. Choosing an occupied
input swaps the two actions. Move sideways on **Reset bindings** to restore
the defaults. Press A to save or X to cancel edits on both pages.

The Steam Frame profile in the pinned host groups X, Y and B together by
default. OVERSLOP requests the X-only binding. B and Y remain unassigned.
On Touch, left X opens Settings and right B takes the place of Frame X.

## Grappling

Point your left hand at the cliff near the top of the waterfall. A cyan
sight marks a reachable surface up to 88 metres away. The launcher's rear
lights brighten when a surface is in reach. Hold the left trigger to
latch. The sight and lights turn gold and the controller gives a firm
pulse. A light tap means the cast missed. Release before trying again.

Steer with the left stick while the winch pulls you in. The cable follows
the launcher and stays attached to the original spot as you look around.
The drum turns as cable pays out or winds back in.
You can fire and reload with your right hand throughout the swing.
Release to keep your momentum. The wrist radar returns as the cable
retracts. The camera follows your head without adding the desktop roll
or changing the field of view.

Opening Settings, recentering, losing focus or losing left-hand tracking
cuts the line. Release the trigger before casting again. If your controller
clips through a wall, point away from it to cast from your side of the
wall. You can also grapple moving airships and cranes. The cable follows
the moving attachment point.

## Weapons and reloads

You start with Sidewinder. All eight weapons are available at base tier,
including before you start a wave. Flick the right stick up to cycle in
the order below or down to go back. Both directions wrap around and
each weapon keeps its own rounds when you switch.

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
bursts stay at the impact as you turn, move or swap guns. The weapon
recoils without moving the camera or changing the shot.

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

Open Settings with D-pad down. The bottom three rows adjust Effects, Music and
Haptics independently, from Off to 100% in 25% steps. The defaults are
75%, 50% and 75%. Changing Effects previews a hit. Changing Haptics previews
a pulse in the left hand. Save with A or cancel with X. Older six-byte
graphics preferences still load. Graphics presets leave these levels alone.

## Graphics

Start with **High**, the default on a fresh install. Press D-pad down.
Move the left stick up or down to select a row, left or right to preview
changes. Center the stick between moves. Press A to save or X to
cancel. Pressing D-pad down again also saves. Preferences live in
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
The hook sequence checks both controller silhouettes when changing from
Gloves to Equipment. It compares the cliff sight against the same pose with the
trigger held through tracking recovery. Both eyes must show the marker
over the waterfall. The next frames cover a cast, swing and release.
The district sequence visits the west, east and Hollow Court gates, then
checks that both eyes reproduce the original spawn view on return.
The verification also checks fixed-world materials, a 1 mm motion over the
pool, animated falls and both settings pages during a paused edit.
Controller tests cover a jump tap between ticks, sprinting at 90 and
120 Hz, cycling in both directions, remapping and tracking recovery.
Use `bun vr/run.mjs inspect ultra` to check a particular preset.

The offscreen tests mix the real bank at 44.1 and 48 kHz and check the
OpenXR pulse requests. They do not play sound or vibrate hardware.
A separate ignored test, `silent_output_callback`, opens the Windows
default endpoint and waits for a silent buffer request. In SteamVR, check
that shots reach the headset, hit confirmations reach the left hand
and the dashboard silences playback. Confirm a held trigger stays quiet
when focus returns until you release and press it again.

Run `bun vr/run.mjs bench high` to measure 2048 × 2048 pixels per eye in
the first wave at spawn, beside the pool, during repeated Arc Comet
chains and on a swing toward the cliff. Each view warms up for 30 pairs
and measures 120 pairs with animation enabled. Timings include CPU frame
preparation and a GPU drain per pair. They exclude image readback, validation,
OpenXR, the compositor, encoding and streaming.

## PR evidence

Download the artifact from the latest successful **PCVR evidence** run
on the pull request. Extract it and open `index.html` locally. The gallery
pairs left and right eye views and includes both desktop comparison shots.
`report.json` records the commit, test results, image checks and timings.
Check the commit against the PR head. Live headset observations belong in
the PR description and are separate from these offscreen results.

On Windows, run `bun vr/evidence.mjs` at a clean commit to build a local
archive in `vr/target/`. Install the Vulkan validation layer and use the
engine's pinned Bun for desktop inspection (set `EXACT_GAME_BUN` to its
executable if needed). The script includes only files emitted by that
inspection and selected diagnostics. New poses are included automatically.

For the fork's `overslop-vr` branch, use `bun vr/evidence.mjs --stage`
before pushing. This requires the GitHub CLI authenticated to the fork.
It transfers the archive in a commit-specific unpublished draft. Push the
same commit with `git push fork overslop-vr`. The workflow verifies the
commit and checksums, uploads the artifact and removes the transfer draft.
If the push arrived first, stage the matching commit and rerun the job.
