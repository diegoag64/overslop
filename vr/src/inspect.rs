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
    let mut desktop = spectator::Renderer::new(std::env::var_os("EXACT_VK_VALIDATE").is_some())?;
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
        "pause",
        "pause-aim",
        "pause-guide",
        "pause-restart",
        "graphics",
        "preview",
        "controls",
        "cancel",
        "resume",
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
        "shop-mods",
        "shop-arsenal",
        "shop-aim",
        "shop-powers",
        "shop-hover",
        "shop-sale",
        "cast-gravity",
        "cast-fire",
        "cast-storm",
        "round-5",
        "round-20",
        "round-21",
        "round-30",
        "round-warning",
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
        if label.starts_with("pause")
            || matches!(
                label,
                "graphics" | "preview" | "controls" | "cancel" | "resume"
            )
        {
            use host::input::XrButton as Button;
            let left = &mut pair.input.hands[0];
            left.active = true;
            left.tracked = true;
            left.grip.position.x = -0.23;
            left.grip.position.y = -0.48;
            left.grip.position.z = -0.39;
            left.buttons = 0;
            pair.input.hands[1].tracked = true;
            pair.input.hands[1].stick.x = 0.;
            pair.input.hands[0].stick.x = 0.;
            let mut edge = |input: &mut host::input::XrInput, button| {
                input.hands[1].buttons = button;
                basin
                    .pause
                    .update(input, true, pair.focus_epoch, true, &mut basin.menu);
                input.hands[1].buttons = 0;
            };
            if label == "pause" {
                edge(&mut pair.input, 0);
                pair.input.hands[0].buttons = Button::Primary.bit();
            }
            if matches!(label, "pause-restart" | "graphics") {
                edge(&mut pair.input, 0);
                edge(&mut pair.input, Button::Secondary.bit());
                edge(&mut pair.input, 0);
            }
            if matches!(
                label,
                "pause-aim" | "pause-guide" | "pause-restart" | "graphics"
            ) {
                let y = match label {
                    "graphics" => 390.,
                    "pause-restart" => 562.,
                    _ => 476.,
                };
                aim_board(&mut pair.input.hands[1], 236., y);
                if label != "pause-aim" {
                    pair.input.hands[1].buttons = Button::Trigger.bit();
                }
            }
            if label == "resume" {
                edge(&mut pair.input, 0);
                pair.input.hands[1].buttons = Button::Secondary.bit();
                pair.input.hands[1].aim = Default::default();
            }
            if label == "preview" {
                edge(&mut pair.input, 0);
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
            let run = &mut basin.player.combat;
            let before = run.horde;
            run.horde.bots[0].hp = 0;
            if !run.arsenal.finish(&before, 0) || run.round_pay != 39 {
                return Err(
                    "missing round rewards; fix: settle the last kill before the clear prompt"
                        .into(),
                );
            }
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
        if label.starts_with("shop-") {
            use host::input::XrButton;
            pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 8 * 16_666_667);
            let right = &mut pair.input.hands[1];
            right.tracked = true;
            right.active = true;
            if label == "shop-mods" {
                basin.player.combat.start(&basin.player.body);
                basin
                    .player
                    .update(&pair.input, true, pair.focus_epoch, pair.time.as_nanos());
            }
            let right = &mut pair.input.hands[1];
            let (x, y, buttons) = match label {
                "shop-mods" => (640., 450., XrButton::Primary.bit()),
                "shop-arsenal" => (640., 185., XrButton::Trigger.bit()),
                "shop-aim" => (1030., 185., 0),
                "shop-powers" => (1030., 185., XrButton::Trigger.bit()),
                "shop-hover" => (640., 600., 0),
                _ => (640., 600., XrButton::Trigger.bit()),
            };
            aim_board(right, x, y);
            right.buttons = buttons;
        }
        if label.starts_with("cast-") || label.starts_with("round-") {
            basin.player = Default::default();
            pair.input.hands = Default::default();
            let body = &mut basin.player.body;
            let run = &mut basin.player.combat;
            run.start(body);
            if let Some(n) = label.strip_prefix("round-") {
                let wave: u32 = if n == "warning" { 5 } else { n.parse()? };
                run.horde = Default::default();
                run.wave = wave - 1;
                run.wait = 1;
                run.step(body);
                if let Some(target) = run.transfer.take() {
                    *body = target;
                }
                for _ in 0..35 {
                    run.step(body);
                }
                if n == "warning" {
                    for _ in 0..600 {
                        run.step(body);
                        let [_, titan, sweep] = run.arsenal.fields();
                        if titan[3] != 0. && sweep[3] >= -26. {
                            break;
                        }
                    }
                    if run.arsenal.fields()[1][3] == 0. {
                        return Err(
                            "missing titan warning; fix: advance through the first windup".into(),
                        );
                    }
                }
                if run.wave != wave || !run.active() || (wave == 21 && run.horde.remaining() != 24)
                {
                    return Err(
                        "wrong wave roster; fix: check shared activation and Court transfer".into(),
                    );
                }
            } else {
                let id = match label {
                    "cast-gravity" => 1,
                    "cast-fire" => 2,
                    _ => 3,
                };
                run.power = id;
                run.power_tier[id as usize] = 1;
                run.pending_power = true;
                run.launcher = Some(([-0.25, 0.5, body.eye() - 0.15], [0., 0.973, -0.23]));
                for _ in 0..100 {
                    run.step(body);
                    if run.cast.impact == if id == 3 { 4 } else { 16 } {
                        break;
                    }
                }
                if run.cast.impact == 0 {
                    return Err("missing power field; fix: release the equipped power".into());
                }
            }
        }
        let paused = basin.player.combat.paint();
        let frames = basin.frames(&pair, true)?;
        if matches!(
            label,
            "fire" | "pause" | "graphics" | "hook-swing" | "shop-arsenal" | "round-warning"
        ) {
            let shot = spectator::Snapshot::capture(basin, &pair);
            let mut pixels = desktop.render(shot)?.to_vec();
            // The desktop attachment is BGRA, PNG expects RGBA.
            for pixel in pixels.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
            let [width, height] = spectator::SIZE;
            let path = std::env::current_exe()?.with_file_name(format!("spectator-{label}.png"));
            let mut png = png::Encoder::new(std::fs::File::create(&path)?, width, height);
            png.set_color(png::ColorType::Rgba);
            png.write_header()?.write_image_data(&pixels)?;
            println!("{}", path.display());
        }
        if label.starts_with("shop-") {
            let run = &basin.player.combat;
            if !run.choosing
                || run.paint() != paused
                || (label == "shop-sale" && (run.power != 2 || run.credits != 15))
            {
                return Err("incorrect Build transaction; fix: check pause, laser picking and trigger edges".into());
            }
        }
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
                "graphics" => cues.contains(&"sleeve") && pulses.len() == 1,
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
        if label.starts_with("pause") || matches!(label, "cancel" | "resume") {
            use rogue_shooter_exact::vr::PausePage;
            let page = match label {
                "pause-guide" => PausePage::Guide,
                "pause-restart" => PausePage::Restart,
                _ => PausePage::Run,
            };
            let sheet = basin.pause.board.pause;
            if basin.pause.open != (label != "resume")
                || basin.player.combat.paint() != paused
                || (label != "resume" && !sheet.is_some_and(|s| s.page == page))
                || (label == "pause-aim" && !sheet.is_some_and(|s| s.hit() == Some(2)))
            {
                return Err(format!(
                    "bad pause action at {label}; fix: verify menu edges and controller picking"
                )
                .into());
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
            && !label.starts_with("pause")
            && label != "resume"
            && !label.starts_with("hook-")
            && !label.starts_with("district-")
            && !label.starts_with("shop-")
            && !label.starts_with("cast-")
            && !label.starts_with("round-")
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
    desktop.close()?;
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

#[test]
fn pause_does_not_open_options_or_erase_momentum() {
    use host::input::XrButton as Button;
    let mut basin = Basin::new().unwrap();
    let mut pair = synthetic();
    for h in &mut pair.input.hands {
        h.active = true;
        h.tracked = true;
    }
    basin.frames(&pair, false).unwrap();
    basin.player.combat.start(&basin.player.body);
    basin.player.body.vx = 3.;
    pair.input.hands[0].buttons = Button::Primary.bit();
    let tick = basin.player.tick;
    for n in 1..=3 {
        pair.time = xr::Time::from_nanos(n * 16_666_667);
        basin.frames(&pair, false).unwrap();
        pair.input.hands[0].buttons = 0;
        assert!(
            !basin.menu.open,
            "pause must open the run menu before options"
        );
        assert_eq!(basin.player.tick, tick);
        assert_eq!(basin.player.body.vx, 3.);
    }
    pair.input.hands[1].buttons = Button::Primary.bit();
    basin.frames(&pair, false).unwrap();
    pair.time = xr::Time::from_nanos(66_666_668);
    basin.frames(&pair, false).unwrap();
    assert!(!basin.player.combat.choosing);
    assert!(basin.player.tick > tick);
}

#[test]
fn restart_and_end_require_a_fresh_confirmation_and_keep_preferences() {
    use host::input::XrButton as Button;
    use rogue_shooter_exact::vr::PausePage;
    let mut basin = Basin::new().unwrap();
    let mut pair = synthetic();
    for h in &mut pair.input.hands {
        h.active = true;
        h.tracked = true;
    }
    basin.menu.gloves = true;
    basin.menu.bindings.change(0, 1, Default::default());
    let bindings = basin.menu.bindings;
    let mut frame = |b: &mut Basin, left, right, x, y, focus| {
        pair.input.hands[0].buttons = left;
        pair.input.hands[1].buttons = right;
        aim_board(&mut pair.input.hands[1], x, y);
        pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 11_111_111);
        pair.focused = focus;
        b.frames(&pair, false).unwrap();
    };
    let trigger = Button::Trigger.bit();
    let menu = Button::Menu.bit();
    basin.player.combat.start(&basin.player.body);
    for (y, page) in [(562., PausePage::Restart), (648., PausePage::End)] {
        frame(&mut basin, 0, 0, 640., 450., true);
        basin.player.body.x = 42.;
        basin.player.combat.wave = 13;
        basin.player.combat.credits = 513;
        basin.player.combat.power = 2;
        basin.player.combat.health = 31;
        frame(&mut basin, menu, 0, 340., y, true);
        frame(&mut basin, 0, 0, 340., y, true);
        frame(&mut basin, 0, trigger, 340., y, true);
        assert_eq!(basin.pause.board.pause.unwrap().page, page);
        // Sweeping over Confirm or recovering focus while held cannot erase a run.
        for focused in [true, false, true, true] {
            frame(&mut basin, 0, trigger, 851., 566., focused);
            assert!(basin.pause.open);
            assert_eq!(basin.player.combat.credits, 513);
        }
        frame(&mut basin, 0, 0, 851., 566., true);
        frame(&mut basin, 0, trigger, 851., 566., true);
        assert!(!basin.pause.open);
        assert_eq!(
            basin.player.body.x,
            rogue_shooter_exact::motion::Motion::default().x
        );
        assert_eq!(basin.player.combat.started, page == PausePage::Restart);
        assert_eq!(basin.player.combat.health, 100);
        assert_eq!(basin.player.combat.power, 0);
        assert_eq!(
            basin.player.combat.credits,
            rogue_shooter_exact::State::default().credits
        );
        assert!(basin.menu.gloves);
        assert_eq!(basin.player.controls.bindings, bindings);
        if page == PausePage::Restart {
            assert_eq!(basin.player.combat.wave, 1);
            assert_eq!(basin.player.combat.horde.remaining(), 9);
            let ammo = basin.player.combat.arsenal.ammo();
            frame(&mut basin, 0, trigger, 851., 566., true);
            assert_eq!(basin.player.combat.arsenal.ammo(), ammo);
        }
    }
}

#[test]
fn pause_from_build_preserves_the_tab_and_consumes_the_resume_trigger() {
    use host::input::XrButton as Button;
    let mut basin = Basin::new().unwrap();
    let mut pair = synthetic();
    for h in &mut pair.input.hands {
        h.active = true;
        h.tracked = true;
    }
    basin.player.combat.start(&basin.player.body);
    let mut tick = |b: &mut Basin, l, r| {
        pair.input.hands[0].buttons = l;
        pair.input.hands[1].buttons = r;
        aim_board(&mut pair.input.hands[1], 324., 304.);
        pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 11_111_111);
        b.frames(&pair, false).unwrap();
    };
    tick(&mut basin, 0, 0);
    tick(&mut basin, 0, Button::Primary.bit());
    assert!(basin.player.combat.choosing);
    basin.player.combat.shop.tab = 2;
    tick(&mut basin, Button::Menu.bit(), 0);
    assert!(basin.pause.open);
    tick(&mut basin, 0, 0);
    tick(&mut basin, 0, Button::Trigger.bit());
    assert!(!basin.pause.open);
    tick(&mut basin, 0, Button::Trigger.bit());
    assert!(basin.player.combat.choosing);
    assert_eq!(basin.player.combat.shop.tab, 2);
    assert_eq!(basin.player.combat.credits, 100);
    assert_eq!(basin.player.combat.power, 0);
}

fn aim_board(right: &mut host::input::XrController, x: f32, y: f32) {
    // Point from one natural grip position. A tilted ray must hit
    // the same card in both eyes, including the outer tabs.
    right.aim.position.x = 0.24;
    right.aim.position.y = -0.22;
    right.aim.position.z = -0.32;
    let dx: f32 = (x - 640.) * 2.5 / 1280. - 0.24;
    let dy: f32 = (450. - y) * 2.5 / 1280. + 0.22;
    let (s, c) = (-0.5 * dx.atan2(1.13)).sin_cos();
    let (u, v) = (0.5 * dy.atan2(dx.hypot(1.13))).sin_cos();
    let q = &mut right.aim.rotation;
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
    let compare = std::env::args().nth(3).as_deref() == Some("--spectator");
    let scenes: &[&str] = if compare {
        &["off", "on"]
    } else {
        &["spawn", "pool", "combat", "swing", "horde", "build"]
    };
    let (warmup, count) = if compare { (120, 270) } else { (30, 120) };
    let mut output = spectator::Output::default();
    for (index, &label) in scenes.iter().enumerate() {
        if compare {
            basin.player = Default::default();
            basin.player.combat.start(&basin.player.body);
            basin.menu.spectator = label == "on";
            basin.previous = None;
            basin.scene_time = 0;
        }
        if label == "pool" {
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
        if label == "horde" {
            basin.player = Default::default();
            let run = &mut basin.player.combat;
            run.start(&basin.player.body);
            run.wave = 20;
            run.wait = 1;
            run.step(&basin.player.body);
            pair.input = synthetic().input;
            pair.input.hands[1].active = true;
            pair.input.hands[1].tracked = true;
        }
        if label == "build" {
            pair.input.hands[1].buttons = host::input::XrButton::Primary.bit();
        }
        let mut samples = Vec::new();
        let mut begin = std::time::Instant::now();
        let mut presented = 0;
        let total = warmup + count;
        for frame in 0..total {
            let i = index as i64 * total + frame;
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
            if frame == warmup {
                begin = start;
                presented = output.presented();
            }
            let frames = basin.frames(&pair, false)?;
            if compare {
                output.update(basin, &pair);
            }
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
            if frame >= warmup {
                samples.push(start.elapsed().as_secs_f64() * 1000.);
            }
            if compare {
                let period = std::time::Duration::from_nanos(11_111_111);
                let n = if frame < warmup {
                    frame + 1
                } else {
                    frame - warmup + 1
                };
                std::thread::sleep(
                    (begin + period * n as u32)
                        .saturating_duration_since(std::time::Instant::now()),
                );
            }
        }
        if label == "build" && !basin.player.combat.choosing {
            return Err("Build is closed; fix: open Build before measuring the sheet".into());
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
        if compare {
            let seconds = begin.elapsed().as_secs_f64();
            let delivered = output.presented().saturating_sub(presented);
            if (label == "on") != (delivered > 0) || delivered as f64 > seconds * 60. + 2. {
                return Err(
                    "unexpected desktop cadence; fix: check spectator toggle, window and frame cap"
                        .into(),
                );
            }
            println!(
                "Spectator {label}, {:.1} fps desktop, {} stereo pairs over {seconds:.2} s",
                delivered as f64 / seconds,
                count
            );
        }
        println!("{label} offscreen stereo, 2048x2048 per eye, {warmup} warmup + {count} pairs, validation off: median {:.2} ms, p95 {:.2} ms",samples[samples.len()/2-1],samples[(samples.len()*95).div_ceil(100)-1]);
    }
    gpu.close_with_validation_messages()?;
    Ok(())
}
