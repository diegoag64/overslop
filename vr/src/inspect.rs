use super::*;
use openxr as xr;
pub fn run(basin: &mut Basin) -> Result<()> {
    let mut gpu = if std::env::var_os("EXACT_VK_VALIDATE").is_some() {
        exact_gpu_vulkan::VulkanDevice::with_validation(Default::default())?
    } else {
        exact_gpu_vulkan::VulkanDevice::new(Default::default())?
    };
    gpu.register_manifest(BUNDLE)?;
    let mut pair = synthetic();
    let original = basin.menu.quality;
    let mut previous: Option<[Vec<u8>; 2]> = None;
    let mut spawn = None;
    for (step, label) in [
        "basin",
        "lean",
        "sidewinder",
        "fire",
        "comet",
        "lost",
        "offset",
        "pool",
        "pool-shift",
        "ready",
        "wave",
        "flight",
        "attack",
        "graphics",
        "preview",
        "controls",
        "cancel",
        "animated",
        "range",
        "contact",
        "debris",
        "radar",
        "far",
        "clear",
        "down",
        "yellowjacket",
        "solar",
        "void",
        "wildfire",
        "fang",
        "breacher",
        "reload",
        "hook-gloves",
        "hook-idle",
        "hook-aim",
        "hook-cast",
        "hook-swing",
        "hook-release",
        "district-west",
        "district-east",
        "district-court",
        "district-return",
    ]
    .into_iter()
    .enumerate()
    {
        pair.time = xr::Time::from_nanos(step as i64 * 16_666_667);
        pair.submissions = [
            SubmissionId(step as u64 * 2 + 1),
            SubmissionId(step as u64 * 2 + 2),
        ];
        if step >= 2 {
            let right = &mut pair.input.hands[1];
            right.active = true;
            right.tracked = step < 5 || matches!(label, "ready" | "wave" | "flight" | "attack");
            if matches!(label, "range" | "contact" | "debris") {
                right.tracked = true;
                if label == "range" {
                    basin.player.combat = Default::default();
                    basin.player.combat.start(&basin.player.body);
                    basin.player.combat.arsenal.select(1);
                    basin.player.combat.horde = Default::default();
                    for (i, b) in basin.player.combat.horde.bots[..2].iter_mut().enumerate() {
                        b.kind = 0;
                        b.x = 0.3 + 2.4 * i as f32;
                        b.y = 18.;
                        b.z = basin.player.body.eye() - 0.24 + 0.099 - b.height() * 0.5;
                        b.hp = 18;
                        b.max_hp = 18;
                    }
                }
                if label == "debris" {
                    for _ in 0..6 {
                        basin.player.combat.step(&basin.player.body);
                    }
                }
            }
            right.grip.position.x = 0.30;
            right.grip.position.y = -0.24;
            right.grip.position.z = -0.43;
            right.stick.y = if label == "comet" { 1. } else { 0. };
            right.buttons = match step {
                _ if label == "contact" => host::input::XrButton::Trigger.bit(),
                3 => host::input::XrButton::Trigger.bit(),
                _ if label == "wave" => host::input::XrButton::Primary.bit(),
                _ => 0,
            };
        }
        if matches!(label, "ready" | "wave") {
            basin.player.body = Default::default();
            pair.input.head.position.x = 0.;
            pair.input.head.position.y = 0.;
            for (v, x) in pair.views.iter_mut().zip([-0.032, 0.032]) {
                v.pose.position.x = x;
                v.pose.position.y = 0.;
            }
        }
        if label == "offset" {
            // Cancel a virtual sidestep with a physical lean. Both eyes must
            // see the same surfaces as "lost", including their painted detail.
            basin.player.body.x += 0.5;
            pair.input.head.position.x -= 0.5;
            for view in &mut pair.views {
                view.pose.position.x -= 0.5;
            }
        }
        if label.starts_with("pool") {
            let body = &mut basin.player.body;
            body.x = -14.;
            body.y = 14.;
            body.z = rogue_shooter_exact::world::water(body.x, body.y).unwrap();
            let shift = if label == "pool" { 0. } else { 0.001 };
            pair.input.head.position.x = shift;
            pair.input.head.position.y = shift;
            for (view, eye) in pair.views.iter_mut().zip([-0.032, 0.032]) {
                view.pose.position.x = eye + shift;
                view.pose.position.y = shift;
            }
        }
        if label == "flight" {
            for _ in 0..900 {
                basin.player.combat.step(&basin.player.body);
                if basin
                    .player
                    .combat
                    .horde
                    .bots
                    .iter()
                    .any(|b| rogue_shooter_exact::vr::flight(b) > 0.25)
                {
                    break;
                }
            }
            if !basin
                .player
                .combat
                .horde
                .bots
                .iter()
                .any(|b| rogue_shooter_exact::vr::flight(b) > 0.25)
            {
                return Err("no incoming fire; fix: check enemy windup timing".into());
            }
        }
        if label == "attack" {
            for _ in 0..900 {
                basin.player.combat.step(&basin.player.body);
                if basin.player.combat.health < 100 {
                    break;
                }
            }
            if basin.player.combat.health == 100 {
                return Err("no incoming damage; fix: check enemy pursuit".into());
            }
        }
        if matches!(label, "graphics" | "preview" | "controls" | "cancel") {
            let left = &mut pair.input.hands[0];
            left.active = true;
            left.tracked = true;
            left.grip.position.x = -0.23;
            left.grip.position.y = -0.48;
            left.grip.position.z = -0.39;
            left.buttons = if label == "graphics" {
                host::input::XrButton::Primary.bit()
            } else {
                0
            };
            pair.input.hands[1].tracked = true;
            pair.input.hands[1].stick.x = 0.;
            pair.input.hands[0].stick.x = 0.;
            if label == "preview" {
                basin.menu.update(&pair.input, true);
                pair.input.hands[0].stick.x = -1.;
            }
            if label == "controls" {
                pair.input.hands[1].stick.x = 1.;
            }
            if label == "cancel" {
                pair.input.hands[1].tracked = true;
                pair.input.hands[1].buttons = host::input::XrButton::Secondary.bit();
            }
        }
        if label == "radar" || label == "far" {
            let left = &mut pair.input.hands[0];
            left.active = true;
            left.tracked = label == "radar";
            left.grip.position.x = -0.23;
            left.grip.position.y = -0.28;
            left.grip.position.z = -0.49;
            basin.player.combat = Default::default();
            basin.player.combat.start(&basin.player.body);
            if label == "far" {
                basin.player.combat.horde = Default::default();
                let b = &mut basin.player.combat.horde.bots[0];
                b.hp = 20;
                b.max_hp = 20;
                b.kind = 0;
                b.y = 56.;
                b.z = 19.;
            }
        }
        if label == "clear" {
            basin.player.combat.horde = Default::default();
        }
        if label == "down" {
            basin.player.combat.health = 0;
        }
        let extra = match label {
            "yellowjacket" => Some(0),
            "solar" => Some(2),
            "void" => Some(3),
            "wildfire" => Some(5),
            "fang" => Some(6),
            "breacher" => Some(7),
            _ => None,
        };
        if extra.is_some() || label == "reload" {
            let right = &mut pair.input.hands[1];
            right.tracked = true;
            right.grip.position.x = 0.155;
            right.grip.position.y = -0.19;
            right.grip.position.z = -0.50;
            if let Some(id) = extra {
                basin.player.combat = Default::default();
                basin.player.combat.arsenal.select(id);
                if matches!(id, 2 | 3 | 5 | 6 | 7) {
                    right.buttons = host::input::XrButton::Trigger.bit();
                }
            } else {
                // Continue the Breacher shot through its actual reload sequence.
                let combat = &mut basin.player.combat;
                if combat.arsenal.ammo() != 5 {
                    return Err("missed Breacher shot; fix: check trigger input".into());
                }
                combat.pending_reload = true;
                for _ in 0..58 {
                    combat.step(&basin.player.body);
                }
                if combat.arsenal.reload() == 0 {
                    return Err("missing reload; fix: advance the reload clock".into());
                }
            }
        }
        if label.starts_with("hook-") {
            let left = &mut pair.input.hands[0];
            cliff_pose(left);
            basin.menu.gloves = label == "hook-gloves";
            left.buttons = if matches!(
                label,
                "hook-gloves" | "hook-idle" | "hook-cast" | "hook-swing"
            ) {
                host::input::XrButton::Trigger.bit()
            } else {
                0
            };
            if matches!(label, "hook-gloves" | "hook-idle") {
                basin.player = Default::default();
            }
            if label == "hook-swing" {
                // Keep desktop-sized frame gaps out of the XR focus reset path.
                let base = pair.time.as_nanos();
                for i in 0..8 {
                    basin
                        .player
                        .update(&pair.input, true, pair.focus_epoch, base + i * 16_666_667);
                }
            }
            if matches!(label, "hook-swing" | "hook-release") {
                pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 8 * 16_666_667);
            }
            pair.input.hands[1].tracked = true;
            pair.input.hands[1].grip.position.x = 0.19;
            pair.input.hands[1].grip.position.z = -0.48;
        }
        if label.starts_with("district-") {
            // Move the same resident scene to distant gameplay sites, then
            // return to the starting pose without rebuilding the geometry.
            let sites = rogue_shooter_exact::world::STARTS;
            let [x, y] = match label {
                "district-west" => sites[1],
                "district-east" => sites[5],
                "district-court" => [0., 651.],
                _ => sites[0],
            };
            basin.player = Default::default();
            let body = &mut basin.player.body;
            body.x = x;
            body.y = y;
            body.z = rogue_shooter_exact::world::floor(x, y);
            pair.input.hands = Default::default();
            basin.inspection_time = 0.;
            pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 8 * 16_666_667);
        }
        if label == "animated" {
            basin.inspection_time = 1.5;
        }
        let paused = basin.player.combat.paint();
        let frames = basin.frames(&pair, true)?;
        if label.starts_with("hook-") {
            let attached = matches!(label, "hook-cast" | "hook-swing");
            if basin.player.body.tether.is_some() != attached {
                return Err(
                    "incorrect hook state; fix: check left trigger edges and cliff contact".into(),
                );
            }
        }
        if matches!(label, "fire" | "contact" | "lost" | "graphics") {
            let feedback = &basin.player.feedback;
            let mut pulses = Vec::new();
            feedback.vibrate(&pair.input, basin.menu.levels[2], |s| {
                pulses.push(s.to_owned())
            });
            let cues: Vec<_> = feedback.sounds.iter().map(|s| s.name).collect();
            let valid = match label {
                "fire" => cues.contains(&"sidewinder") && pulses.len() == 1,
                "contact" => {
                    cues.contains(&"arc")
                        && cues.contains(&"hit")
                        && cues.contains(&"break")
                        && pulses.len() == 2
                }
                _ => cues.is_empty() && pulses.is_empty(),
            };
            println!(
                "{label} feedback: {cues:?}, {} haptic requests",
                pulses.len()
            );
            if !valid {
                return Err(format!("unexpected feedback at {label}; fix: emit one set of tracked cues per stereo pair").into());
            }
        }
        if label == "comet" && basin.player.combat.arsenal.id() != 1 {
            return Err(
                "wrong weapon after stick flick; fix: select Arc Comet on right stick up".into(),
            );
        }
        if matches!(label, "graphics" | "preview" | "controls" | "cancel") {
            let changed = basin.menu.quality != original;
            if changed != matches!(label, "preview" | "controls")
                || basin.menu.open != (label != "cancel")
                || basin.player.combat.paint() != paused
            {
                return Err("invalid graphics preview; fix: pause combat during edits and restore settings on B".into());
            }
        }
        if label == "contact" && basin.player.combat.horde.remaining() != 1 {
            return Err("missed scripted drone; fix: align range fixture to barrel".into());
        }
        for (id, frame) in pair.submissions.into_iter().zip(&frames) {
            gpu.submit(id, frame);
        }
        gpu.drain_images()?;
        let mut images = [vec![], vec![]];
        for reply in gpu.poll() {
            match reply.body {
                ReplyBody::Readback {
                    id,
                    width,
                    height,
                    bytes,
                    ..
                } => {
                    let path = std::env::current_exe()?.with_file_name(format!("{label}-{id}.png"));
                    let mut png = png::Encoder::new(std::fs::File::create(&path)?, width, height);
                    png.set_color(png::ColorType::Rgba);
                    png.write_header()?.write_image_data(&bytes)?;
                    println!("{}", path.display());
                    images[id as usize] = bytes;
                }
                ReplyBody::Refused(r) => return Err(r.reason.into()),
                ReplyBody::Fault { reason, .. } => return Err(reason.into()),
                _ => {}
            }
        }
        if extra.is_none()
            && !label.starts_with("hook-")
            && !label.starts_with("district-")
            && label != "reload"
            && !label.starts_with("pool")
            && !matches!(
                label,
                "flight"
                    | "attack"
                    | "graphics"
                    | "preview"
                    | "controls"
                    | "cancel"
                    | "animated"
                    | "range"
                    | "contact"
                    | "debris"
                    | "radar"
                    | "far"
                    | "clear"
                    | "down"
            )
        {
            check(&images[0], &images[1], 2..=10)?;
        }
        if label == "basin" {
            spawn = Some(images.clone());
        } else if label == "district-return" && spawn.as_ref() != Some(&images) {
            return Err("spawn changed after district travel; fix: restore the original visible scenery in both eyes".into());
        }
        if let Some(last) = previous.take() {
            for (a, b) in last.iter().zip(&images) {
                if label == "hook-idle" {
                    // Same pose, first with gloves and then with equipment.
                    // Both controller silhouettes must change in each eye.
                    for range in [55..350, 580..935] {
                        let mut changed = 0;
                        for y in 600..920 {
                            for x in range.clone() {
                                let i = 4 * (y * 960 + x);
                                if (0..3).any(|k| a[i + k].abs_diff(b[i + k]) > 48) {
                                    changed += 1;
                                }
                            }
                        }
                        if changed < 2000 {
                            return Err("unchanged hand silhouette; fix: switch both gloves and outlines with the equipment setting".into());
                        }
                    }
                } else if label == "hook-aim" {
                    // Only the sight appears on release after tracking resumes.
                    // The cliff contact is behind the animated waterfall sheet.
                    let mut changed = 0;
                    for y in 190..355 {
                        for x in 190..330 {
                            let i = 4 * (y * 960 + x);
                            if (0..3).any(|k| a[i + k].abs_diff(b[i + k]) > 48) {
                                changed += 1;
                            }
                        }
                    }
                    println!("hook-aim: {changed} marker pixels");
                    if changed < 65 {
                        return Err("invisible grapple marker; fix: keep the cliff sight visible over the waterfall".into());
                    }
                } else if label == "pool-shift" {
                    check_pool(a, b)?;
                } else if step == 1 {
                    check(a, b, 6..=22)?;
                } else if label == "offset" {
                    check_surfaces(a, b)?;
                } else if label == "far" || label == "wave" {
                    let (x, y, w, h) = if label == "wave" {
                        (515, 423, 45, 48)
                    } else {
                        (452, 287, 56, 48)
                    };
                    if label == "far" {
                        // The previous shot has the same sky without the far
                        // drone. Count its chassis below the red marker.
                        let mut body = 0;
                        for row in 314..324 {
                            for col in 467..493 {
                                let i = (row * 960 + col) * 4;
                                if a[i + 2].abs_diff(b[i + 2]) > 45 {
                                    body += 1;
                                }
                            }
                        }
                        println!("far: {body} drone pixels");
                        if body < 12 {
                            return Err("distant drone body missing; fix: draw live meshes beyond the walking radius".into());
                        }
                    }
                    let mut red = 0;
                    for row in y..y + h {
                        for col in x..x + w {
                            let i = (row * 960 + col) * 4;
                            if b[i] > 210 && b[i + 1] < 90 && b[i + 2] < 90 {
                                red += 1;
                            }
                        }
                    }
                    println!("{label}: {red} marker pixels");
                    if red < 8 {
                        return Err("missing distant enemy; fix: preserve long-range silhouettes and markers in both eyes".into());
                    }
                } else if label == "contact" || label == "debris" {
                    let mut sparks = 0;
                    for y in 409..518 {
                        for x in 398..610 {
                            let i = (y * 960 + x) * 4;
                            if b[i + 2] > 220
                                && b[i + 1] > 164
                                && b[i + 2] > b[i].saturating_add(16)
                            {
                                sparks += 1;
                            }
                        }
                    }
                    println!("{label}: {sparks} electric pixels");
                    if sparks < 40 {
                        return Err("missing arc burst; fix: render the recorded impact after the target dies".into());
                    }
                } else if label == "animated" {
                    let mut changed = 0;
                    for row in 245..340 {
                        for col in 193..267 {
                            let i = (row * 960 + col) * 4;
                            if a[i].abs_diff(b[i]) > 25 {
                                changed += 1;
                            }
                        }
                    }
                    if changed < 500 {
                        return Err(
                            "waterfall did not advance; fix: drive both eyes with the frame clock"
                                .into(),
                        );
                    }
                } else if a == b {
                    return Err(format!(
                        "no change at {label}; fix: check right controller tracking and actions"
                    )
                    .into());
                }
            }
        }
        previous = Some(images);
        if step == 0 {
            pair.input.head.position.x += 0.15;
            for view in &mut pair.views {
                view.pose.position.x += 0.15;
            }
        }
    }
    let messages = gpu.close_with_validation_messages()?;
    if !messages.is_empty() {
        return Err(format!("{messages:?}; fix: resolve Vulkan validation messages").into());
    }
    Ok(())
}

fn check_pool(a: &[u8], b: &[u8]) -> Result<()> {
    let mut flashes = 0;
    for y in 600..840 {
        for x in 320..640 {
            let i = (y * 960 + x) * 4;
            if a[i].abs_diff(b[i]) > 48 {
                flashes += 1;
            }
        }
    }
    println!("Pool pixels changing by over 48 red levels: {flashes}");
    if flashes > 76 {
        return Err("pool flicker under 1 mm head motion; fix: check water material selection and filtering".into());
    }
    Ok(())
}

fn check_surfaces(a: &[u8], b: &[u8]) -> Result<()> {
    // Interior patches avoid the silhouette edges and the weapon.
    let mut worst = 0.0_f64;
    for (name, x, y) in [("ground", 430, 720), ("waterfall", 190, 240)] {
        let mut error = 0u64;
        for row in y..y + 96 {
            let start = (row * 960 + x) * 4;
            for i in start..start + 80 * 4 {
                error += u64::from(a[i].abs_diff(b[i]));
            }
        }
        let mean = error as f64 / (80. * 96. * 3.);
        println!("{name} mean RGB difference: {mean:.4}");
        worst = worst.max(mean);
    }
    if worst > 0.5 {
        return Err(
            "surface drift at fixed viewpoint; fix: sample terrain and water in basin coordinates"
                .into(),
        );
    }
    Ok(())
}
fn check(a: &[u8], b: &[u8], expected: std::ops::RangeInclusive<usize>) -> Result<()> {
    let changed = a
        .chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(l, r)| l != r)
        .count();
    println!("{changed} changed pixels");
    if a.len() != 960 * 960 * 4 || b.len() != a.len() || changed < 1000 {
        return Err(
            "missing stereo or head motion; fix: inspect eye matrices and basin readbacks".into(),
        );
    }
    // Restrict the search to the fence, excluding the red flowers beyond
    // the water. Its right edge must
    // move left for both the 64 mm eye separation and the 150 mm head lean.
    let fence = |rgba: &[u8]| {
        let row = &rgba[530 * 960 * 4..][..208 * 4];
        (8..208).rfind(|&x| {
            row[(x - 7) * 4..(x + 1) * 4]
                .chunks_exact(4)
                .all(|p| p[0] > 60 && p[0] as u16 > p[1] as u16 * 3 / 2)
        })
    };
    let (Some(left), Some(right)) = (fence(a), fence(b)) else {
        return Err("missing fence; fix: inspect the spawn geometry".into());
    };
    println!("Fence edge moved from {left} to {right}");
    if !expected.contains(&left.saturating_sub(right)) {
        return Err("incorrect disparity; fix: check eye order and metre scale".into());
    }
    Ok(())
}

pub fn cliff_pose(left: &mut host::input::XrController) {
    left.active = true;
    left.tracked = true;
    left.grip.position.x = -0.23;
    left.grip.position.y = -0.19;
    left.grip.position.z = -0.43;
    // Aim 0.41 radians left and 0.37 up toward the waterfall.
    let (s, c) = 0.205_f32.sin_cos();
    let (u, v) = 0.185_f32.sin_cos();
    let q = &mut left.aim.rotation;
    q.x = c * u;
    q.y = s * v;
    q.z = -s * u;
    q.w = c * v;
}

fn synthetic() -> StereoFrame {
    let mut pair = StereoFrame {
        focus_epoch: 1,
        focused: true,
        input: Default::default(),
        time: xr::Time::from_nanos(0),
        period: xr::Duration::from_nanos(11_111_111),
        display_hz: None,
        views: [-0.032, 0.032].map(|x| {
            let mut pose = xr::Posef::IDENTITY;
            pose.position.x = x;
            xr::View {
                pose,
                fov: xr::Fovf {
                    angle_left: -0.75,
                    angle_right: 0.75,
                    angle_down: -0.75,
                    angle_up: 0.75,
                },
            }
        }),
        sizes: [Size {
            width: 960,
            height: 960,
        }; 2],
        submissions: [SubmissionId(1), SubmissionId(2)],
        replies: vec![],
    };
    pair.input.head_tracked = true;
    pair
}

// Synchronous CPU submission plus GPU completion. No PNG transfers or compositor.
pub fn bench(basin: &mut Basin) -> Result<()> {
    let mut gpu = exact_gpu_vulkan::VulkanDevice::new(Default::default())?;
    gpu.register_manifest(BUNDLE)?;
    let mut pair = synthetic();
    pair.sizes = [Size {
        width: 2048,
        height: 2048,
    }; 2];
    pair.input.hands[1].tracked = true;
    pair.input.hands[1].active = true;
    pair.input.hands[1].grip.position.x = 0.2;
    pair.input.hands[1].grip.position.y = -0.24;
    pair.input.hands[1].grip.position.z = -0.43;
    basin.player.combat.start(&basin.player.body);
    for (index, label) in ["spawn", "pool", "combat", "swing"].into_iter().enumerate() {
        if index == 1 {
            let body = &mut basin.player.body;
            body.x = -14.;
            body.y = 14.;
            body.z = rogue_shooter_exact::world::water(body.x, body.y).unwrap();
        }
        if label == "combat" {
            basin.player.body = Default::default();
            basin.player.combat = Default::default();
            basin.player.combat.start(&basin.player.body);
            let left = &mut pair.input.hands[0];
            left.active = true;
            left.tracked = true;
            left.grip.position.x = -0.23;
            left.grip.position.y = -0.28;
            left.grip.position.z = -0.49;
        }
        if label == "swing" {
            basin.player = Default::default();
            basin.player.combat.start(&basin.player.body);
            cliff_pose(&mut pair.input.hands[0]);
            pair.input.hands[1].buttons = 0;
        }
        let mut samples = Vec::new();
        for frame in 0..150 {
            let i = index as i64 * 150 + frame;
            pair.time = xr::Time::from_nanos(i * 11_111_111);
            pair.submissions = [
                SubmissionId(i as u64 * 2 + 1),
                SubmissionId(i as u64 * 2 + 2),
            ];
            if label == "combat" {
                // Repeat the point-blank chain, without resetting earlier debris.
                pair.input.hands[1].stick.y = if frame == 0 { 1. } else { 0. };
                pair.input.hands[1].buttons = if frame % 12 == 3 {
                    for (j, b) in basin.player.combat.horde.bots[..3].iter_mut().enumerate() {
                        b.kind = 0;
                        b.x = 0.2 + j as f32 * 1.5;
                        b.y = 8.;
                        b.z = basin.player.body.eye() - 0.24 + 0.099 - b.height() * 0.5;
                        b.hp = if j == 0 { 18 } else { 8 };
                        b.max_hp = 18;
                    }
                    host::input::XrButton::Trigger.bit()
                } else {
                    0
                };
            }
            if label == "swing" && frame == 30 {
                pair.input.hands[0].buttons = host::input::XrButton::Trigger.bit();
            }
            let start = std::time::Instant::now();
            let frames = basin.frames(&pair, false)?;
            if label == "swing" && frame == 60 && basin.player.body.tether.is_none() {
                return Err("no swing in benchmark; fix: check the scripted cliff cast".into());
            }
            for (id, frame) in pair.submissions.into_iter().zip(&frames) {
                gpu.submit(id, frame);
            }
            gpu.drain_images()?;
            for reply in gpu.poll() {
                match reply.body {
                    ReplyBody::Refused(r) => return Err(r.reason.into()),
                    ReplyBody::Fault { reason, .. } => return Err(reason.into()),
                    _ => {}
                }
            }
            if frame >= 30 {
                samples.push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
        if label == "combat"
            && !basin
                .scene
                .fx
                .chunks_exact(44)
                .any(|v| v[28..32] == 301f32.to_le_bytes())
        {
            return Err(
                "missing combat workload; fix: keep the firing benchmark aimed at the drones"
                    .into(),
            );
        }
        samples.sort_by(f64::total_cmp);
        println!("{label} offscreen stereo, 2048x2048 per eye, 30 warmup + 120 pairs, validation off: median {:.2} ms, p95 {:.2} ms",samples[59],samples[113]);
    }
    gpu.close_with_validation_messages()?;
    Ok(())
}
