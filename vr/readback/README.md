# Filtered Windows spectator readback, 18 December 2026

**Keep the custom target on this pin.** With the filtered preview, Exact's cached queue matches High throughput and trails by one Ultra draw in 18 seconds. Neither path exceeded the stereo budget in 3,240 measured pairs each. Cached readback still cost 1.50 ms more worker CPU per draw on High and 1.28 ms more on Ultra. Revisit when migrating the engine, especially if Exact adds reusable reply storage or a filtered readback command. The default queue remains unsuitable for continuous capture.

## Matched playback

The scene stays at **2560 x 1440**. The fitted Windows client measured **2272 x 1278** on this PC. All three paths now sample the resolved scene on the GPU in linear light, encode BGRA sRGB, then transfer the client-sized image. At this size the filter removes 21.23% of the readback bytes. Timings count successful Windows draws. These are synthetic desktop runs without SteamVR, a headset, OBS, streaming or validation. They do not measure scanout or compositor performance.

| Preset | Path | Desktop FPS | Draws | Gap p50 / p95 / p99 ms | Stereo p50 / p95 / p99 ms | Over 11.11 ms | Off p50 / p95 / p99 ms | Off over |
|---|---|---:|---:|---|---|---:|---|---:|
| High | A custom | 60.00 | 1080 | 16.60 / 20.19 / 21.08 | 6.04 / 8.35 / 8.90 | 0/1620 | 4.81 / 5.53 / 5.90 | 0 |
| High | B default | 3.19 | 115 | 331.22 / 392.29 / 395.71 | 4.96 / 5.86 / 8.03 | 0/3240 | 4.92 / 5.75 / 6.11 | 0 |
| High | C cached | 60.00 | 1080 | 16.68 / 20.35 / 21.09 | 6.10 / 8.63 / 9.17 | 0/1620 | 4.75 / 5.55 / 5.99 | 0 |
| Ultra | A custom | 60.00 | 1080 | 16.61 / 20.63 / 21.66 | 6.14 / 8.61 / 9.27 | 0/1620 | 4.88 / 5.61 / 6.02 | 0 |
| Ultra | B default | 3.69 | 133 | 245.05 / 370.05 / 381.22 | 5.09 / 6.07 / 8.95 | 1/3240 | 4.97 / 5.73 / 6.17 | 0 |
| Ultra | C cached | 59.94 | 1079 | 16.68 / 20.34 / 21.17 | 6.20 / 8.63 / 9.07 | 0/1620 | 4.98 / 5.73 / 6.05 | 0 |

No gap exceeded 25 ms on A or C. Their individual six-second windows counted 359 to 361 draws. A single draw can land on either side of a measurement boundary. All B gaps exceeded 25 ms.

[Individual passes and pooled results](results.csv) include a spectator-off control in each process. Every phase warms for 120 stereo pairs. A and C then measure 540 pairs (6 s). B measures 1080 (12 s) to obtain more desktop samples and therefore includes a longer scene tail. The three rounds rotate ABC, BCA and CAB for each preset. Excluded and repeated passes overlapping another OVERSLOP process. The default path occupies the worker with CPU reads, leaving more time for stereo between desktop submissions.

The test runs the first wave at spawn with the synthetic tracked hand. Both eyes are 2048 square, paced at 90 Hz. The worker uses the same snapshot feed, camera, stabilization, 60 Hz cap, Win32 window and repaint logic throughout. Stereo time covers CPU preparation, snapshot handoff, both submissions, drain and poll before the pacing sleep. Over counts pairs taking more than 1000/90 ms. Gap measures consecutive draw completions within each pass. Percentiles use nearest ranks on pooled samples.

| Preset | Path | Submit through pixels p50 / p95 ms | Show p50 ms | Total worker p50 / p95 ms | CPU mean ms per draw | GPU % / MiB |
|---|---|---|---:|---|---:|---|
| High | A | 4.67 / 6.51 | 2.07 | 7.70 / 9.85 | 3.29 | 71 / 3711 |
| High | B | 334.53 / 390.49 | 1.54 | 337.72 / 393.82 | 304.97 | 50 / 3757 |
| High | C | 6.83 / 9.23 | 1.61 | 9.14 / 12.22 | 4.79 | 71 / 3712 |
| Ultra | A | 4.44 / 6.77 | 2.03 | 7.53 / 10.31 | 3.53 | 71 / 3710 |
| Ultra | B | 242.96 / 366.38 | 1.49 | 245.04 / 369.85 | 262.14 | 51 / 3750 |
| Ultra | C | 6.58 / 9.17 | 1.50 | 8.89 / 11.80 | 4.81 | 70 / 3710 |

Submit includes GPU drawing, filtering, transfer, synchronization and poll. A copies mapped bytes during Show. B/C copy during retirement. Total includes preparation through Show and excludes idle time. CPU is the worker's GetThreadTimes delta divided by draw intervals, with coarse Windows accounting. GPU figures are approximate whole-adapter nvidia-smi medians over the final 5 or 11 samples at roughly 1 Hz, including other applications. No isolated DMA timestamps or per-process VRAM attribution.

## How the filter changes the comparison

| Preset | Path | Previous / filtered FPS | Previous / filtered median worker ms | Previous / filtered CPU ms per draw |
|---|---|---:|---:|---:|
| High | A | 60.00 / 60.00 | 12.78 / 7.70 | 7.98 / 3.29 |
| High | C | 59.55 / 60.00 | 14.10 / 9.14 | 9.22 / 4.79 |
| Ultra | A | 60.00 / 60.00 | 11.82 / 7.53 | 6.86 / 3.53 |
| Ultra | C | 59.55 / 59.94 | 14.33 / 8.89 | 9.63 / 4.81 |

The previous experiment used OVERSLOP 40e22be. It transferred 14,745,600 bytes per frame and relied on GDI to resize. The new build transfers 11,614,464 bytes and normally draws 1:1. GDI HALFTONE handles a repaint while a resized frame is pending. The game base also changed and background load varied, so these before/after observations cannot isolate the filter's effect by itself.

- **A** uses Exact's borrowed presentation pass and a persistent coherent host-cached buffer. It copies the mapped slice into the reused repaint vector.
- **B and C** keep the same RGBA sRGB scene. ReadTexture cannot request a scaled view. A fullscreen triangle with a clamp-to-edge linear sampler writes a separate BGRA sRGB attachment. The worker replaces the attachment and texture view on resize, reads the result and moves the owned reply into the window. The stereo device stays on its normal queue.
- **C** changes only the spectator constructor from VulkanDevice::new to VulkanDevice::for_readback. gpu-allocator 0.28 prefers coherent cached host memory for GpuToCpu and coherent device-local host memory for CpuToGpu. Both can fall back to coherent host-visible memory. The preference applies to uploads too. Actual heap flags were not traced.
- All paths perform one image-to-buffer transfer and one application-side full-frame CPU copy, excluding GDI internals. Exact's belt rounds the filtered payload to a 16 MiB staging chunk. No new staging allocations were recorded between the first and last measured draws of any pass. Uploads averaged about 167 kB per draw on High and 180 kB on Ultra. Belt::finish still calls to_vec for each reply. At 60 Hz this creates about 665 MiB/s of CPU allocation traffic in B and C. This is a source-derived count of pixel payloads only.

The [clear-only probe](clear.rs) isolates pixel transfer at the original 2560 x 1440 size without the game scene, resize, GDI or pacing. It checks a red BGRA pixel and the byte count. After ten warmups the median / p95 times in run order were A 2.047 / 2.862 ms, D 3.665 / 4.668 ms, C 3.593 / 4.324 ms and B 408.439 / 470.647 ms (300 samples each, 30 for B). D changes only A's reused CPU destination to a fresh to_vec. Its 1.618 ms median increase supports a cost for allocation and first touch. B versus C isolates the staging preference. This probe cannot attribute the entire filtered preview difference to allocation.

## Compatibility

- Game base `cf0486181c1d9b76b2bd904a56e88e03da783a8e`, production Exact `0c76390c64aa561f51d0dba0ddfca777a05f0c57`, trial Exact `23af2f25e953615cd00b27aacacdd36a6fa76a34`, exact3-vr `3af1183aa7bf75a17f2deb49d76eabca8e203a34`. The trial keeps the same upstream Exact revision as the original comparison.
- Windows x64, RTX 4080 SUPER, driver 617.42, development profile (opt-level 1, line tables), Bun 1.4.5, SPIRV-Tools 2025.1. The separate VR workspace uses locked metadata and builds. Upstream removed game/net, so the scratch game uses the production networking source against upstream core. No engine checkout or production pin edits. Full game migration, networking compatibility and native/wasm proof remain unqualified.
- The new vertex entry generates its triangle from the vertex index. The experimental baker registers both the existing scene vertex layout and an empty layout. Re-bake and register the matching manifest. SHA-256 of basin.vk was `de9ed456e5964a0da1704ec16fa2a92c886c8eb55dde65f0993f881d23f40d67` in production and `7e4f7a29a3359827646981cbea75945865f6ad57a5a54b8bdc4ea7958b2125c8` in the trial.
- The [candidate patch](cached.patch) removes the 219-line unsafe target and direct ash dependency. It adds the preview pipeline, shader, readback handling and capture checks. Across nine files it adds 192 lines and deletes 256, saving **64 lines** overall, down from 213 in the old experiment. ash stays transitive. The host and drain_images still need borrowed-presentation. Exact's with_validation uses default staging, so C is checked with the Khronos layer enabled externally.

## Stock-length checks

The initial production runs used the documented Bun launcher. The repeat and standalone patch used the same executable arguments after inspection. Each off and on phase used 120 warmups and 270 measured pairs, without instrumentation. Use the matched matrix above to isolate the capture path because these shorter checks span two engine revisions.

| Build | Preset | FPS | Off p50 / p95 ms | On p50 / p95 ms |
|---|---|---:|---|---|
| Production initial | High | 60.0 | 5.05 / 5.72 | 6.24 / 9.33 |
| Production initial | Ultra | 60.0 | 5.21 / 6.02 | 6.32 / 8.75 |
| Production repeat | High | 60.0 | 4.68 / 5.31 | 5.76 / 7.92 |
| Production repeat | Ultra | 60.0 | 4.66 / 5.34 | 5.73 / 7.20 |
| Standalone cached | High | 60.0 | 4.54 / 5.24 | 5.75 / 8.70 |
| Standalone cached | Ultra | 60.0 | 4.67 / 5.32 | 6.14 / 7.56 |

## Correctness

Both the measurement and standalone candidate builds passed 51 VR tests. The silent audio endpoint test remained ignored. A and B passed Exact's built-in validation. For C and the standalone candidate, the loader confirmed the Khronos layer on both devices and the inspection logs showed no validation error or VUID. These external runs use no Exact validation callback on the cached device.

All ten High PNGs were byte-identical across A, B, C and the standalone candidate. The stock production inspector produced the same eight full-size PNGs. The two additional comparisons capture the fire pose at 2272 x 1278 and 1280 x 720. The half-size test compares the central area in linear light to the mean of each corresponding 2 x 2 source block. Every path reported 0.000709 mean absolute error against a 0.003 limit. The gallery includes the map pin and wrist route. [Image SHA-256 list](images.sha256). No optical or Ultra image checks.

The separate [Win32 probe](window.py) matched the window to the benchmark PID, resized it, minimized for 550 ms, restored it and checked destruction at exit. A, B and C all reported 2272 x 1278 before resize and 836 x 470 after. The automated repaint test covers HALFTONE scaling of the previous frame during resize.

## Reproduce

Use a dedicated Windows checkout with a clean production engine as described in the [VR guide](../README.md), Rust, Bun 1.4.5, Python 3, Git, NVIDIA tools and SPIRV_VAL pointing to spirv-val 2025.1. Keep the desktop visible. Start with CARGO_TARGET_DIR and validation flags unset. The preparation script exports the fixed game base, clones the trial engine under vr/target and applies the selected patch. The default preview dimensions depend on your monitor. The additional inspection captures use fixed 1280 x 720 and 2272 x 1278 sizes.

```powershell
bun vr/run.mjs bench high --spectator
bun vr/run.mjs bench ultra --spectator
$tools = (Resolve-Path vr/readback).Path
& "$tools/prepare.ps1" measure
Push-Location vr/target/readback-measure
$env:CAPTURE = 'A'
bun vr/run.mjs bench high --spectator
# Keep the checked build fixed for the matrix. Exclude the build run.
& "$tools/passes.ps1"
Push-Location vr/target/passes
python "$tools/summary.py"
Pop-Location
cargo run --locked --manifest-path vr/Cargo.toml --example clear
$env:CAPTURE = 'A'
$env:EXACT_VK_VALIDATE = '1'
bun vr/run.mjs inspect high
Get-FileHash vr/target/debug/spectator-*.png
$env:CAPTURE = 'B'
vr/target/debug/overslop-vr.exe --inspect high
Get-FileHash vr/target/debug/spectator-*.png
$env:EXACT_VK_VALIDATE = $null
$env:VK_LOADER_LAYERS_ENABLE = 'VK_LAYER_KHRONOS_validation'
$env:VK_LOADER_DEBUG = 'layer'
$env:CAPTURE = 'C'
vr/target/debug/overslop-vr.exe --inspect high
Get-FileHash vr/target/debug/spectator-*.png
$env:VK_LOADER_LAYERS_ENABLE = $null
$env:VK_LOADER_DEBUG = $null
foreach ($mode in 'A','B','C') {
    $env:CAPTURE = $mode
    python "$tools/window.py" vr/target/debug/overslop-vr.exe
}
$env:CAPTURE = $null
Pop-Location
& "$tools/prepare.ps1" cached
Push-Location vr/target/readback-cached
bun vr/run.mjs inspect high
bun vr/run.mjs bench high --spectator
bun vr/run.mjs bench ultra --spectator
Pop-Location
```

Set VK_LAYER_PATH to the directory containing the layer JSON for a custom installation. The [measurement patch](measure.patch) emits S lines with phase, starting counter, delivered count, elapsed seconds and sorted stereo ms. Each D line records draw completion, renderer duration, submit-through-pixels duration, show duration (all microseconds), cumulative staging allocations, upload bytes, cumulative worker CPU microseconds, width and height. The summary slices D by the S counters to exclude warmup and teardown. Use this instrumentation only for bounded desktop tests.

## Possible upstream issue, not filed

**Allow reuse of an owned CPU destination for repeated Vulkan texture readbacks**

On Windows with Exact 23af2f25 and an RTX 4080 SUPER, the cached belt addresses the dominant CPU read stall. Belt::finish still copies 11,614,464 bytes into a new Vec for each 2272 x 1278 filtered reply. Could the device accept a returned Vec for reuse after the application releases the previous reply? Preserve ordinary owned replies, bounds checks, ordering and behavior on device loss. Compare steady allocation counts and latency with the included clear probe. This concerns CPU readback and is independent of native Win32 presentation in expo/exact #6272.
