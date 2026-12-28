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
    let mut desktop = spectator::Renderer::new(
        std::env::var_os("EXACT_VK_VALIDATE").is_some(),
        spectator::SIZE,
    )?;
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
        "graphics-lean",
        "preview",
        "controls",
        "comfort",
        "aim-settings",
        "cancel",
        "resume",
        "animated",
        "arrival",
        "range",
        "contact",
        "debris",
        "radar",
        "combo-links",
        "combo-active",
        "combo-wave",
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
        "district-car",
        "district-moving",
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
        "map-open",
        "map-aim",
        "map-pin",
        "map-route",
        "solo-title",
        "solo-roam",
        "solo-ready",
        "solo-arsenal",
        "solo-dpad",
        "solo-owned",
        "solo-results",
        "solo-retry",
        "crosswind-menu",
        "crosswind-countdown",
        "crosswind-teams",
        "crosswind-duel",
        "crosswind-scores",
        "crosswind-ffa",
        "crosswind-finish",
        "punch-ready",
        "punch-impact",
        "punch-follow",
        "melee-fang",
        "defense-ready",
        "defense-recovery",
        "defense-tactical",
        "defense-guard",
        "comfort-clear",
        "comfort-motion",
        "comfort-left",
        "aim-yellowjacket",
        "aim-comet",
        "aim-solar",
        "aim-prism",
        "aim-sidewinder",
        "aim-wildfire",
        "aim-breacher",
        "aim-left",
        "aim-laser",
        "aim-hit",
        "gear-wheel",
        "gear-locked",
        "gear-eject",
        "gear-carry",
        "gear-seat",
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
            if matches!(label, "arrival" | "range" | "contact" | "debris") {
                right.tracked = true;
                if matches!(label, "arrival" | "range") {
                    basin.player.combat = Default::default();
                    basin.player.combat.start(&basin.player.body);
                    basin.player.combat.round_age = if label == "arrival" { 7 } else { 24 };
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
                "graphics"
                    | "graphics-lean"
                    | "preview"
                    | "controls"
                    | "comfort"
                    | "aim-settings"
                    | "cancel"
                    | "resume"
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
                    "graphics" => 369.,
                    "pause-restart" => 582.,
                    _ => 440.,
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
            if matches!(label, "graphics-lean" | "preview") {
                let shift = if label == "graphics-lean" { 0.18 } else { 0. };
                pair.input.head.position.x = shift;
                for (view, eye) in pair.views.iter_mut().zip([-0.032, 0.032]) {
                    view.pose.position.x = eye + shift;
                }
            }
            if label == "controls" {
                pair.input.hands[1].stick.x = 1.;
            }
            if matches!(label, "comfort" | "aim-settings") {
                edge(&mut pair.input, 0);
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
                // This fixture checks the distant chassis after the spawn sweep.
                basin.player.combat.round_age = 24;
                basin.player.combat.horde = Default::default();
                let b = &mut basin.player.combat.horde.bots[0];
                b.hp = 20;
                b.max_hp = 20;
                b.kind = 0;
                b.y = 56.;
                b.z = 19.;
            }
        }
        if label.starts_with("combo-") {
            // Hold the radar and camera still while the simulation scores
            // a slide, running jump and air dodge, then settles a nearby KO.
            use rogue_shooter_exact::motion::Control;
            let run = &mut basin.player.combat;
            let mut body = basin.player.body;
            if label == "combo-links" {
                body.vy = 8.;
                for (slide, jump) in [(true, false), (false, true)] {
                    body.step(Control {
                        forward: 1.,
                        slide,
                        jump,
                        ..Default::default()
                    });
                    run.step(&body);
                }
                if run.drive.links() != 2 {
                    return Err(
                        "missing slide-jump links; fix: preserve movement events in VR".into(),
                    );
                }
            } else if label == "combo-active" {
                body.step(Control {
                    forward: 1.,
                    dodge: true,
                    ..Default::default()
                });
                run.step(&body);
                if run.drive.active == 0 {
                    return Err("missing combo; fix: score the third distinct move".into());
                }
                for _ in 0..5 {
                    run.step(&body);
                }
            } else {
                let b = &mut run.horde.bots[0];
                b.x = body.x;
                b.y = body.y + 8.;
                b.z = rogue_shooter_exact::world::floor(b.x, b.y);
                let before = run.horde;
                run.horde.bots[0].hp = 0;
                run.arsenal.finish(&before, 0);
                for _ in 0..6 {
                    run.step(&body);
                }
                if run.drive.pulse == 0 {
                    return Err("missing KO wave; fix: settle kills during OVERSLOP".into());
                }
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
                "district-car" | "district-moving" => [188.45, 541.3],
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
            if matches!(label, "district-car" | "district-moving") {
                // Watch the eastern hopper pass through its track midpoint.
                body.z = 29.;
                basin.inspection_time = 3.65 + if label == "district-moving" { 1.25 } else { 0. };
            }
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
                        let [_, titan, sweep, _] = run.arsenal.fields();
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
        if label.starts_with("map-") {
            use host::input::XrButton as Button;
            let base = pair.time.as_nanos();
            if label == "map-open" {
                basin.player = Default::default();
                basin.player.combat.start(&basin.player.body);
                pair.input.hands = Default::default();
                wrist_pose(&mut pair, false);
                basin.frames(&pair, true)?;
                wrist_pose(&mut pair, true);
                for n in 1..=7 {
                    pair.time = xr::Time::from_nanos(base + n * 50_000_000);
                    basin.frames(&pair, true)?;
                }
            }
            pair.time = xr::Time::from_nanos(base + 400_000_000);
            wrist_pose(&mut pair, true);
            if label == "map-route" {
                pair.input.hands[1].buttons = Button::Secondary.bit();
                basin.frames(&pair, true)?;
                pair.input.hands[1].buttons = 0;
                pair.input.hands[1].aim = Default::default();
                wrist_pose(&mut pair, false);
            } else if label != "map-open" {
                aim_board(&mut pair.input.hands[1], 496., 492.);
                if label == "map-pin" {
                    pair.input.hands[1].buttons = Button::Trigger.bit();
                }
            }
        }
        if label.starts_with("solo-") {
            solo_pose(basin, &mut pair, label)?;
        }
        if label.starts_with("crosswind-") {
            crosswind_pose(basin, &mut pair, label)?;
        }
        if label.starts_with("punch-") || label == "melee-fang" {
            melee_pose(basin, &mut pair, label)?;
        }
        if label.starts_with("defense-") {
            defense_pose(basin, &mut pair, label)?;
        }
        if label.starts_with("comfort-") {
            let submissions = pair.submissions;
            pair = synthetic();
            pair.submissions = submissions;
            for h in &mut pair.input.hands {
                h.active = true;
                h.tracked = true;
            }
            use exact_game_core::math::Vec3;
            pair.input.hands[0].grip.position = Vec3::new(-0.23, -0.27, -0.49);
            pair.input.hands[1].grip.position = Vec3::new(0.23, -0.27, -0.49);
            basin.player = Default::default();
            basin.menu.comfort = Default::default();
            if label == "comfort-motion" {
                basin.menu.comfort.change(4, -1);
            }
            if label == "comfort-left" {
                basin.menu.comfort.change(5, 1);
            }
            for i in 0..=22 {
                pair.time = xr::Time::from_nanos(basin.previous.unwrap_or_default() + 11_111_111);
                pair.input.hands[0].stick.y = f32::from(i > 0);
                if i < 22 {
                    basin.frames(&pair, true)?;
                }
            }
        }
        if label.starts_with("aim-") && label != "aim-settings" {
            use exact_game_core::math::{Quat, Vec3};
            let submissions = pair.submissions;
            pair = synthetic();
            pair.submissions = submissions;
            basin.player = Default::default();
            basin.menu.comfort = Default::default();
            basin.menu.aiming = Default::default();
            let id = match label {
                "aim-yellowjacket" => 0,
                "aim-comet" | "aim-left" => 1,
                "aim-solar" => 2,
                "aim-prism" => 3,
                "aim-wildfire" => 5,
                "aim-breacher" => 7,
                _ => 4,
            };
            let left = label == "aim-left";
            if left {
                basin.menu.comfort.change(5, 1);
            }
            let laser = matches!(label, "aim-laser" | "aim-hit");
            if laser {
                basin.menu.aiming.change(1, -1);
            }
            basin.menu.aiming.change(5, if laser { 1 } else { 2 });
            basin.player.combat.arsenal.select(id);
            let range = crate::aim::Range {
                distance: basin.menu.aiming.distance(),
                last: None,
            };
            let [_, d, h] = range.center();
            let mount = crate::aim::mount(id, true);
            let eye = basin.player.body.eye();
            let gun = &mut pair.input.hands[usize::from(!left)];
            gun.active = true;
            gun.tracked = true;
            let pitch = (h - eye).atan2(d);
            gun.aim.rotation = Quat::from_axis_angle(Vec3::X, pitch);
            gun.grip.position = gun.aim.forward() * 0.38 - gun.aim.up() * mount.sight
                + Vec3::X * if left { -0.032 } else { 0.032 };
            if laser {
                gun.grip.position = Vec3::new(0.20, -0.25, -0.46);
                let aim = Vec3::new(0., h - eye, -d) - gun.grip.position;
                let lift = aim.y.atan2(aim.x.hypot(aim.z)) - (mount.bore / aim.length()).asin();
                gun.aim.rotation = Quat::from_axis_angle(Vec3::Y, (-aim.x).atan2(-aim.z))
                    * Quat::from_axis_angle(Vec3::X, lift);
            }
            let last = if label == "aim-hit" { 26 } else { 5 };
            for i in 0..=last {
                pair.time = xr::Time::from_nanos(basin.previous.unwrap_or_default() + 16_666_667);
                if label == "aim-hit" && i == 2 {
                    pair.input.hands[1].buttons = host::input::XrButton::Trigger.bit();
                }
                if i == 3 {
                    pair.input.hands[1].buttons = 0;
                }
                if i < last {
                    basin.frames(&pair, true)?;
                }
            }
        }
        if label.starts_with("gear-") {
            use exact_game_core::math::Vec3;
            use host::input::XrButton::*;
            let submissions = pair.submissions;
            pair = synthetic();
            pair.submissions = submissions;
            basin.player = Default::default();
            basin.menu.aiming = Default::default();
            basin.menu.aiming.change(6, 2);
            basin.dpad = Default::default();
            for hand in &mut pair.input.hands {
                hand.active = true;
                hand.tracked = true;
            }
            let wheel = matches!(label, "gear-wheel" | "gear-locked");
            if label == "gear-locked" {
                basin.player.combat = combat::Combat::solo(1, 0);
            } else {
                basin.player.combat.arsenal.select(1);
                basin.player.combat.ammo = 6;
            }
            let last = match label {
                "gear-eject" => 9,
                "gear-carry" => 32,
                "gear-seat" => 42,
                _ => 18,
            };
            for i in 0..=last {
                pair.time = xr::Time::from_nanos(basin.previous.unwrap_or_default() + 16_666_667);
                let [support, gun] = &mut pair.input.hands;
                gun.grip.position = Vec3::new(0.14, -0.16, -0.43);
                if wheel && i >= 2 {
                    support.buttons = DpadLeft.bit();
                    gun.stick.x = 1.;
                } else if !wheel {
                    gun.buttons = if i == 2 { Stick.bit() } else { 0 };
                    support.buttons = if i >= 12 { Squeeze.bit() } else { 0 };
                    support.grip.position = match i {
                        0..=14 => Vec3::new(-0.22, -0.58, -0.21),
                        15..=33 => Vec3::new(-0.14, -0.25, -0.46),
                        _ => Vec3::new(0.14, -0.30, -0.56),
                    };
                }
                if i < last {
                    basin.frames(&pair, true)?;
                }
            }
        }
        let paused = basin.player.combat.paint();
        let frames = basin.frames(&pair, true)?;
        if label.starts_with("gear-") {
            let view = basin.last_view.unwrap().0;
            let ok = match label {
                "gear-wheel" | "gear-locked" => view.wheel.is_some_and(|w| {
                    w.hover == Some(2) && w.contains(2) == (label == "gear-wheel")
                }),
                "gear-seat" => view.magazine.is_none() && basin.player.combat.ammo == 16,
                _ => view
                    .magazine
                    .is_some_and(|m| m.carrying == (label == "gear-carry")),
            };
            if !ok {
                return Err(format!("unexpected weapon state at {label}. fix: check wheel routing and magazine contacts").into());
            }
        }
        if label.starts_with("defense-") {
            let p = &basin.player;
            let ok = match label {
                "defense-ready" => p.combat.barrier == 0,
                "defense-recovery" => p.combat.health == 30 && p.combat.barrier == 22,
                "defense-tactical" => {
                    p.body.mode() == "TAC SPRINT" && basin.last_view.unwrap().0.tactical
                }
                _ => p.combat.barrier == p.combat.stored_shield() + 8,
            };
            if !ok {
                return Err(format!(
                    "unexpected state at {label}. fix: check sprint taps, shield and guard timers"
                )
                .into());
            }
        }
        if label.starts_with("punch-") {
            let c = &basin.player.combat;
            let expect = if label == "punch-ready" { 100 } else { 58 };
            if c.horde.bots[0].hp != expect || c.reload == 0 || c.shots != 0 {
                return Err(format!(
                    "unexpected {label} result. fix: check left-hand contacts during reload"
                )
                .into());
            }
        }
        if label == "melee-fang"
            && (basin.player.combat.shots != 1 || basin.player.combat.horde.bots[0].hp >= 100)
        {
            return Err(
                "Fang sweep missed or repeated. fix: check right-hand movement and sweep contact"
                    .into(),
            );
        }
        if label == "crosswind-duel" && basin.player.combat.hit_age != 0 {
            return Err("tracked shot missed the practice courier. fix: check muzzle alignment and match contacts".into());
        }
        if label.starts_with("solo-") {
            let run = &basin.player.combat;
            let ok = match label {
                "solo-title" | "solo-roam" => basin.pause.at_home(),
                "solo-ready" => run.solo && run.inventory == 1 && run.wait > 0,
                "solo-arsenal" => run.choosing && run.shop.tab == 1 && run.inventory == 1,
                "solo-dpad" => {
                    run.choosing && run.shop.cursor == [193., 351.] && run.credits == 100
                }
                "solo-owned" => run.choosing && run.inventory == 3 && run.credits == 10,
                "solo-results" => basin.pause.board.pause.is_some_and(|s| {
                    s.ready() && s.page == rogue_shooter_exact::vr::PausePage::Results
                }),
                _ => run.solo && run.entry == 3 && run.inventory == 1 && run.credits == 100,
            };
            if !ok {
                return Err(format!(
                    "unexpected state at {label}. fix: check title picking, purchases and retry"
                )
                .into());
            }
        }
        if matches!(
            label,
            "fire"
                | "pause"
                | "graphics"
                | "hook-swing"
                | "shop-arsenal"
                | "round-warning"
                | "map-pin"
                | "map-route"
                | "crosswind-duel"
                | "punch-impact"
                | "defense-tactical"
                | "comfort-motion"
                | "aim-laser"
        ) {
            let shot = spectator::Snapshot::capture(basin, &pair);
            let mut pixels = desktop.render(shot, spectator::SIZE)?.to_vec();
            if label == "fire" {
                let shot = spectator::Snapshot::capture(basin, &pair);
                let half = spectator::SIZE.map(|n| n / 2);
                check_preview(&pixels, desktop.render(shot, half)?)?;
            }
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
        if label.starts_with("map-") {
            let chart = basin
                .pause
                .board
                .pause
                .is_some_and(|s| s.page == rogue_shooter_exact::vr::PausePage::Map);
            let marked = basin
                .pause
                .waypoint()
                .is_some_and(|[x, y]| (x - 92.48).abs() < 0.1 && (y - 266.74).abs() < 0.1);
            if (label != "map-route" && (!chart || basin.player.combat.paint() != paused))
                || (label == "map-route" && basin.pause.open)
                || marked != matches!(label, "map-pin" | "map-route")
            {
                return Err(format!("unexpected chart state at {label}; fix: check wrist tracking and chart projection").into());
            }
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
        if matches!(
            label,
            "graphics"
                | "graphics-lean"
                | "preview"
                | "controls"
                | "comfort"
                | "aim-settings"
                | "cancel"
        ) {
            let changed = basin.menu.quality != original;
            if changed != matches!(label, "preview" | "controls" | "comfort" | "aim-settings")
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
        if matches!(label, "gear-wheel" | "gear-carry") {
            for (eye, image) in images.iter().enumerate() {
                // Gold Solar Flare wedge or the four cyan bars on the cell.
                let wheel = label == "gear-wheel";
                let (x, y, w, h) = if wheel {
                    (587, 418, 128, 124)
                } else {
                    (236, 708, 166, 130)
                };
                let count = (y..y + h)
                    .flat_map(|j| (x..x + w).map(move |i| 4 * (j * 960 + i)))
                    .filter(|&i: &usize| {
                        if wheel {
                            image[i] > 224 && image[i + 1] > 150 && image[i + 2] < 80
                        } else {
                            image[i] < 135 && image[i + 1] > 210 && image[i + 2] > 212
                        }
                    })
                    .count();
                println!("{label}: {count} accent pixels in eye {eye}");
                if count < if wheel { 1800 } else { 180 } {
                    return Err(format!("missing equipment in {label} eye {eye}. fix: check wheel projection and cell pose").into());
                }
            }
        }
        if label.starts_with("aim-") && !matches!(label, "aim-settings" | "aim-laser" | "aim-hit") {
            // Only the eye behind the sight sees the red core. Check its
            // position against the actual collision, including parallax.
            let view = basin.last_view.unwrap().0;
            let (_, Some([_, depth, z])) = basin.player.combat.sight(&view) else {
                return Err(
                    "no predicted contact. fix: align the sight fixture with the plate".into(),
                );
            };
            let y = 480. - 480. / 0.75f32.tan() * (z - view.origin[2]) / depth;
            for (eye, pixels) in images.iter().enumerate() {
                let mut red = 0;
                for row in y.round() as usize - 3..=y.round() as usize + 3 {
                    for col in 477..483 {
                        let i = (row * 960 + col) * 4;
                        if pixels[i] > 185 && pixels[i + 1] < 120 && pixels[i + 2] < 105 {
                            red += 1;
                        }
                    }
                }
                println!("{label}: {red} marker pixels in eye {eye}");
                if (red >= 2) != (eye == usize::from(label != "aim-left")) {
                    return Err(format!("reticle mismatch at {label} eye {eye}. fix: project the shot through the lens from each eye").into());
                }
            }
        }
        if label == "aim-hit" && basin.player.combat.range.last.is_none() {
            return Err("range shot missed. fix: check muzzle, target plane and collision".into());
        }
        if matches!(label, "solo-title" | "solo-roam") {
            // Gold masthead and highlight on opposite buttons, in both eyes.
            for (eye, pixels) in images.iter().enumerate() {
                let gold = |x: usize, y: usize, w: usize, h: usize| {
                    (y..y + h)
                        .flat_map(|j| (x..x + w).map(move |i| 4 * (j * 960 + i)))
                        .filter(|&p| pixels[p] > 225 && pixels[p + 1] > 125 && pixels[p + 2] < 120)
                        .count()
                };
                let logo = gold(240, 230, 480, 90);
                let play = gold(255, 537, 155, 40);
                let roam = gold(550, 537, 155, 40);
                let (selected, other) = if label == "solo-title" {
                    (play, roam)
                } else {
                    (roam, play)
                };
                println!("{label}: {logo} logo pixels, {selected} selected pixels in eye {eye}");
                if logo < 7500 || selected < 2100 || other > 500 {
                    return Err(format!("missing title or wrong selection in {label} eye {eye}. fix: check logo and button projection").into());
                }
            }
        }
        if label.starts_with("defense-") {
            for (eye, pixels) in images.iter().enumerate() {
                // Fixed hand pose, two projections. Sample only the shield
                // and module row, clear of the cyan OVERSLOP strip below.
                let x = if eye == 0 { 138 } else { 71 };
                let count = |width: usize, top: usize, lit: fn(u8, u8, u8) -> bool| {
                    (top..top + 22)
                        .flat_map(|y| (x..x + width).map(move |x| 4 * (y * 960 + x)))
                        .filter(|&i| lit(pixels[i], pixels[i + 1], pixels[i + 2]))
                        .count()
                };
                let gold = |r, g, b| r > 210 && g > 140 && b < 100;
                let guard = count(265, 390, gold);
                let tac = count(36, 457, gold);
                let heal = count(265, 390, |r, g, b| {
                    g > 170 && g.saturating_sub(b) > 45 && g.saturating_sub(r) > 50
                });
                let shield = count(265, 390, |r, g, b| g > 174 && b > 184 && r < 160);
                let ok = match label {
                    "defense-tactical" => heal > 600 && tac > 300,
                    "defense-guard" => shield > 700 && guard > 350 && tac < 100,
                    _ => heal > 300 && shield > 600 && guard < 100 && tac < 100,
                };
                println!("{label}: {} marker pixels in eye {eye} (health {heal}, shield {shield}, guard {guard}, tactical {tac})",heal+shield+guard+tac);
                if !ok {
                    return Err(format!("missing {label} indicators in eye {eye}. fix: check the tracked defense row and tactical badge").into());
                }
            }
        }
        if label == "map-route" {
            // At the scripted destination the gold diamond is just above
            // the right-hand shopfront. Count the core, excluding the label.
            for (eye, pixels) in images.iter().enumerate() {
                let gold = (380..406)
                    .flat_map(|y| (642..673).map(move |x| 4 * (960 * y + x)))
                    .filter(|&i| {
                        pixels[i] > 225
                            && (151..=221).contains(&pixels[i + 1])
                            && pixels[i + 2] < 85
                    })
                    .count();
                println!("map-route: {gold} marker pixels in eye {eye}");
                if gold < 65 {
                    return Err(format!(
                        "missing waypoint in eye {eye}; fix: check the gold marker projection"
                    )
                    .into());
                }
            }
        }
        if extra.is_none()
            && !label.starts_with("solo-")
            && !label.starts_with("crosswind-")
            && !label.starts_with("punch-")
            && label != "melee-fang"
            && !label.starts_with("aim-")
            && !label.starts_with("gear-")
            && !label.starts_with("comfort")
            && !label.starts_with("defense-")
            && !label.starts_with("combo-")
            && !label.starts_with("map-")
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
                    | "graphics-lean"
                    | "preview"
                    | "controls"
                    | "cancel"
                    | "animated"
                    | "arrival"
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
                if label == "comfort-motion" {
                    let mut darker = 0;
                    for (idx, (old, new)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
                        let dx = (idx % 960).abs_diff(480);
                        let dy = (idx / 960).abs_diff(480);
                        if dx.max(dy) < 100 && old != new {
                            return Err(
                                "vignette covers sights. fix: keep central rays clear".into()
                            );
                        }
                        if dx.max(dy) > 410 && old[1].saturating_sub(new[1]) > 30 {
                            darker += 1;
                        }
                    }
                    println!("comfort-motion: {darker} changed pixels at periphery");
                    if darker < 75000 {
                        return Err(
                            "motion mask missing. fix: shade peripheral rays in both eyes".into(),
                        );
                    }
                } else if label == "graphics-lean" {
                    // At 1.45 m the 18 cm sidestep projects 64 px left in
                    // each eye. Compare rows inside the opaque settings panel.
                    let error = |shift: usize| {
                        (310..640)
                            .flat_map(|y| (250..710).map(move |x| 4 * (960 * y + x)))
                            .map(|i| u64::from(a[i].abs_diff(b[i - 4 * shift])))
                            .sum::<u64>()
                    };
                    if error(64) * 3 >= error(0) {
                        return Err("settings moved with the headset. fix: project Options from the fixed menu board".into());
                    }
                } else if label == "hook-idle" {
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
                } else if label.starts_with("combo-") {
                    // The same framing throughout isolates the cells, gold
                    // activation plate and expanding front across the road.
                    let (cols, rows, min) = match label {
                        "combo-links" => (170..300, 420..440, 110),
                        "combo-active" => (65..410, 417..448, 800),
                        _ => (365..625, 620..680, 120),
                    };
                    let mut count = 0;
                    for y in rows {
                        for x in cols.clone() {
                            let i = 4 * (y * 960 + x);
                            let lit = match label {
                                "combo-links" => b[i + 1] > 185 && b[i + 2] > 185,
                                "combo-active" => b[i] > 220 && b[i + 1] > 145 && b[i + 2] < 100,
                                _ => b[i] < 135 && b[i + 1] > 180 && b[i + 2] > 210,
                            };
                            if lit && (0..3).any(|k| a[i + k].abs_diff(b[i + k]) > 55) {
                                count += 1;
                            }
                        }
                    }
                    println!("{label}: {count} marker pixels");
                    if count < min {
                        return Err(format!("missing {label} pixels; fix: check the wrist strip and KO ring in both eyes").into());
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
                } else if label == "range" {
                    // Same drones and viewpoint, first mid-sweep and then fully present.
                    let changed = (462..515)
                        .flat_map(|y| (460..586).map(move |x| (y * 960 + x) * 4))
                        .filter(|&i| a[i].abs_diff(b[i]) > 50)
                        .count();
                    println!("arrival: {changed} changed pixels");
                    if changed < 200 {
                        return Err("missing drone arrival. fix: pass round age to the body and outline shaders".into());
                    }
                } else if label == "district-moving" {
                    let changed = (365..575)
                        .flat_map(|y| (404..556).map(move |x| (y * 960 + x) * 4))
                        .filter(|&i| a[i].abs_diff(b[i]) > 55)
                        .count();
                    println!("district-moving: {changed} changed pixels");
                    if changed < 2000 {
                        return Err("stationary hopper. fix: check the cable car pose and instance parameters".into());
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

#[test]
fn smooth_locomotion_between_ticks_keeps_tracking_live() {
    let mut b = Basin::free_roam().unwrap();
    let mut pair = synthetic();
    for h in &mut pair.input.hands {
        h.active = true;
        h.tracked = true;
    }
    for hz in [90i64, 120] {
        b.player = Default::default();
        pair.period = xr::Duration::from_nanos(1_000_000_000 / hz);
        let mut last = 0.;
        for i in 0..=hz {
            pair.time = xr::Time::from_nanos(i * 1_000_000_000 / hz);
            pair.input.hands[0].stick.y = if i == 0 { 0. } else { 1. };
            pair.input.hands[1].grip.position.x = i as f32 * 0.001;
            b.frames(&pair, false).unwrap();
            let view = b.last_view.unwrap().0;
            assert_eq!(view.gun[3][0], pair.input.hands[1].grip.position.x);
            if i > hz / 2 {
                assert!(
                    ((view.origin[1] - last) * hz as f32 - 2.52).abs() < 0.1,
                    "{hz} Hz repeats or skips a position"
                );
            }
            last = view.origin[1];
        }
        assert_eq!(b.player.tick, 60);
    }
}

fn defense_pose(b: &mut Basin, pair: &mut StereoFrame, label: &str) -> Result<()> {
    use exact_game_core::math::Vec3;
    use host::input::XrButton;
    use rogue_shooter_exact::build::defense::*;
    let submissions = pair.submissions;
    *pair = synthetic();
    pair.submissions = submissions;
    for hand in &mut pair.input.hands {
        hand.active = true;
        hand.tracked = true;
    }
    pair.input.hands[0].grip.position = Vec3::new(-0.23, -0.28, -0.49);
    pair.input.hands[1].grip.position = Vec3::new(0.27, -0.25, -0.44);
    b.player = Default::default();
    let p = &mut b.player;
    p.combat.start(&p.body);
    let (slots, last) = match label {
        "defense-tactical" => ([PACEMAKER, SIPHON], 65),
        "defense-guard" => ([DYNAMO, BACKFEED], 15),
        _ => ([MEND, FAILSAFE], 3),
    };
    for slot in slots {
        p.combat.defense.rank[slot] = 1;
    }
    if label == "defense-recovery" {
        p.combat.health = 40;
        p.combat.arsenal.state_mut().hurt = 30;
        let before = p.combat.horde;
        p.combat.arsenal.finish(&before, 10);
        for _ in 0..95 {
            p.combat.step(&p.body);
        }
    } else if label == "defense-guard" {
        p.combat.perks |= 1 << 4;
        p.combat.power = 2;
        p.combat.barrier = 14;
    }
    for i in 0..=last {
        pair.time = xr::Time::from_nanos(b.previous.unwrap_or_default() + 11_111_111);
        if label == "defense-tactical" {
            pair.input.hands[0].stick.y = f32::from(i > 0);
            pair.input.hands[0].buttons = if matches!(i, 2 | 14) {
                XrButton::Stick.bit()
            } else {
                0
            };
        }
        if label == "defense-guard" {
            pair.input.hands[1].buttons = if i == 4 { XrButton::Squeeze.bit() } else { 0 };
        }
        if i < last {
            b.frames(pair, true)?;
        }
    }
    Ok(())
}

fn melee_pose(b: &mut Basin, pair: &mut StereoFrame, label: &str) -> Result<()> {
    use exact_game_core::math::Vec3;
    let submissions = pair.submissions;
    *pair = synthetic();
    pair.submissions = submissions;
    for hand in &mut pair.input.hands {
        hand.active = true;
        hand.tracked = true;
    }
    pair.input.hands[1].grip.position = Vec3::new(0.26, -0.23, -0.46);
    let fang = label == "melee-fang";
    let frames = match label {
        "punch-ready" | "melee-fang" => {
            b.pause = Default::default();
            b.player = Default::default();
            let p = &mut b.player;
            p.combat.arsenal.select(if fang {
                rogue_shooter_exact::arsenal::FANG
            } else {
                0
            });
            p.combat.start(&p.body);
            p.combat.horde = Default::default();
            p.combat.round_age = 50;
            if !fang {
                p.combat.reload = 20;
            }
            let bot = &mut p.combat.horde.bots[0];
            bot.kind = 2;
            bot.hp = 100;
            bot.max_hp = 100;
            bot.x = p.body.x - 0.15;
            bot.y = p.body.y + 1.92;
            bot.z = p.body.z;
            bot.yaw = std::f32::consts::PI;
            0..=if fang { 13 } else { 4 }
        }
        "punch-impact" => 5..=12,
        _ => 13..=21,
    };
    let last = *frames.end();
    for i in frames {
        pair.time = xr::Time::from_nanos(b.previous.unwrap_or_default() + 11_111_111);
        let d = (i as f32 - 4.).clamp(0., 11.) - (i as f32 - 15.).max(0.);
        if fang {
            pair.input.hands[0].grip.position = Vec3::new(-0.29, -0.42, -0.23);
            pair.input.hands[1].grip.position.x = 0.37 - 0.027 * d;
        } else {
            pair.input.hands[0].grip.position = Vec3::new(-0.19, -0.17, -0.26 - 0.027 * d);
        }
        if i < last {
            b.frames(pair, true)?;
        }
    }
    Ok(())
}

fn crosswind_pose(b: &mut Basin, pair: &mut StereoFrame, label: &str) -> Result<()> {
    use exact_game_core::math::Vec3;
    use host::input::XrButton::*;
    use rogue_shooter_exact::crosswind::session::PracticeInput;
    let submissions = pair.submissions;
    *pair = synthetic();
    pair.submissions = submissions;
    pair.time = xr::Time::from_nanos(b.previous.unwrap_or_default() + 16_666_667);
    for (i, hand) in pair.input.hands.iter_mut().enumerate() {
        hand.active = true;
        hand.tracked = true;
        hand.grip.position = Vec3::new(if i == 0 { -0.27 } else { 0.24 }, -0.26, -0.45);
        hand.aim.position = hand.grip.position;
    }
    if matches!(label, "crosswind-menu" | "crosswind-ffa") {
        b.pause = pause::Pause::home();
        b.player = Default::default();
    }
    let mut step = |buttons, y| -> Result<()> {
        aim_board(&mut pair.input.hands[1], 640., y);
        pair.input.hands[1].buttons = buttons;
        b.frames(pair, true)?;
        pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 16_666_667);
        Ok(())
    };
    match label {
        "crosswind-menu" => {
            step(0, 750.)?;
            step(Trigger.bit(), 750.)?;
            pair.input.hands[1].buttons = 0;
            aim_board(&mut pair.input.hands[1], 640., 300.);
        }
        "crosswind-countdown" | "crosswind-ffa" => {
            let y = if label == "crosswind-ffa" { 395. } else { 300. };
            if label == "crosswind-ffa" {
                step(0, 750.)?;
                step(Trigger.bit(), 750.)?;
            }
            step(0, y)?;
            step(Trigger.bit(), y)?;
            pair.input.hands[1].buttons = 0;
            pair.input.hands[1].aim.rotation = exact_game_core::math::Quat::IDENTITY;
        }
        "crosswind-scores" => pair.input.hands[1].buttons = Primary.bit(),
        _ => {}
    }
    if label == "crosswind-menu" {
        return Ok(());
    }
    let Some(mut session) = b.player.combat.practice.take() else {
        return Err(format!("missing match at {label}. fix: check Crosswind menu input").into());
    };
    let ticks = match label {
        "crosswind-teams" => 380,
        "crosswind-ffa" => 410,
        "crosswind-finish" => 30_000,
        _ => 0,
    };
    for t in 0..ticks {
        if session.live.winner.is_some() {
            break;
        }
        session.practice_tick(PracticeInput {
            movement: if t < 338 { [0., 0.73] } else { [0.; 2] },
            ..Default::default()
        });
    }
    if (label == "crosswind-finish" && session.live.winner.is_none())
        || (label == "crosswind-ffa"
            && session.live.mode != rogue_shooter_exact::crosswind::Mode::FreeForAll)
    {
        return Err("wrong practice result. fix: check bot simulation and mode selection".into());
    }
    if label == "crosswind-duel" {
        // Place two couriers in the spawn lane, then fire with the tracked gun.
        let m = &mut session.live;
        let player = rogue_shooter_exact::crosswind::Match::new(m.mode, 8)
            .unwrap()
            .players[0];
        m.players[0] = player;
        for (i, x, y) in [(1, 0.22, 3.9), (2, -0.74, 5.8)] {
            m.players[i].pawn = player.pawn;
            m.players[i].pawn.pos += Vec3::new(x, y, 0.);
            m.players[i].pawn.yaw = std::f32::consts::PI;
            m.players[i].hp = 100;
            m.players[i].respawn = 0;
            m.players[i].shield = 0;
        }
        pair.input.hands[1].buttons = Trigger.bit();
    }
    b.inspection_time = session.live.tick as f32 / 60.;
    b.player.sync_match(&session.live);
    b.player.combat.practice = Some(session);
    Ok(())
}

fn solo_pose(basin: &mut Basin, pair: &mut StereoFrame, label: &str) -> Result<()> {
    use host::input::XrButton as Button;
    if label == "solo-title" {
        basin.player = Default::default();
        basin.pause = pause::Pause::home();
        basin.inspection_time = 0.;
        let submissions = pair.submissions;
        *pair = synthetic();
        pair.submissions = submissions;
    }
    pair.time = xr::Time::from_nanos(basin.previous.unwrap_or_default() + 16_666_667);
    pair.input.hands[0].active = true;
    pair.input.hands[0].tracked = true;
    pair.input.hands[0].buttons = 0;
    let hand = &mut pair.input.hands[1];
    hand.active = true;
    hand.tracked = true;
    hand.buttons = 0;
    hand.grip.position.x = 0.22;
    hand.grip.position.y = -0.24;
    hand.grip.position.z = -0.46;
    let click = Button::Trigger.bit();
    let mut step = |buttons, x, y| -> Result<()> {
        aim_board(&mut pair.input.hands[1], x, y);
        pair.input.hands[1].buttons = buttons;
        basin.frames(pair, true)?;
        pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 16_666_667);
        Ok(())
    };
    match label {
        "solo-title" => aim_board(&mut pair.input.hands[1], 640., 870.),
        "solo-roam" => {
            aim_board(&mut pair.input.hands[1], 430., 560.);
            pair.input.hands[0].buttons = Button::DpadRight.bit();
        }
        "solo-ready" => {
            step(0, 855., 560.)?;
            step(click, 430., 560.)?;
            pair.input.hands[1].buttons = 0;
        }
        "solo-arsenal" => {
            step(Button::Primary.bit(), 640., 185.)?;
            step(0, 640., 185.)?;
            pair.input.hands[1].buttons = click;
        }
        "solo-dpad" => {
            for buttons in [0, Button::DpadDown.bit(), 0] {
                pair.input.hands[0].buttons = buttons;
                basin.frames(pair, true)?;
                pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 16_666_667);
            }
            pair.input.hands[0].buttons = Button::DpadLeft.bit();
        }
        "solo-owned" => pair.input.hands[1].buttons = Button::Primary.bit(),
        "solo-results" => {
            step(Button::Secondary.bit(), 640., 450.)?;
            pair.input.hands[1].buttons = 0;
            // Let the first wave actually defeat the stationary player so the
            // results reflect an elapsed run, including the purchased weapon.
            for _ in 0..3600 {
                basin.player.combat.step(&basin.player.body);
                if basin.player.combat.health == 0 {
                    break;
                }
            }
            if basin.player.combat.health > 0 || basin.player.combat.wave != 1 {
                return Err(
                    "missing solo defeat. fix: verify the first wave and combat clock".into(),
                );
            }
            for _ in 0..10 {
                basin.frames(pair, true)?;
                pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 100_000_000);
            }
            aim_board(&mut pair.input.hands[1], 430., 665.);
        }
        _ => {
            step(click, 430., 665.)?;
            pair.input.hands[1].buttons = 0;
        }
    }
    Ok(())
}

// At half size each pixel should average the corresponding four source
// texels in linear light. Check the center where fine detail was aliasing.
fn check_preview(full: &[u8], half: &[u8]) -> Result<()> {
    let [w, h] = spectator::SIZE.map(|v| v as usize / 2);
    if half.len() != w * h * 4 {
        return Err("unexpected preview dimensions; fix: match the readback to the window".into());
    }
    let linear: [f32; 256] = std::array::from_fn(|v| {
        let c = v as f32 / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    let mut error = 0.;
    let mut count = 0;
    for y in h / 4..3 * h / 4 {
        for x in w / 4..3 * w / 4 {
            for c in 0..3 {
                let i = (y * 2 * w * 2 + x * 2) * 4 + c;
                let expected = [0, 4, w * 8, w * 8 + 4]
                    .map(|d| linear[full[i + d] as usize])
                    .iter()
                    .sum::<f32>()
                    / 4.;
                error += (expected - linear[half[(y * w + x) * 4 + c] as usize]).abs();
                count += 1;
            }
        }
    }
    let mean = error / count as f32;
    println!("Spectator half-size mean linear error {mean:.6}");
    if mean > 0.003 {
        return Err(
            "spectator resize lost detail; fix: use filtered GPU presentation before readback"
                .into(),
        );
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
fn crosswind_dpad_difficulty_restart_and_leave() {
    use host::input::XrButton::*;
    use rogue_shooter_exact::crosswind::{Difficulty, Mode};
    let mut b = Basin::new().unwrap();
    let mut pair = synthetic();
    for hand in &mut pair.input.hands {
        hand.active = true;
        hand.tracked = true;
    }
    aim_board(&mut pair.input.hands[1], 640., 870.);
    let mut tap = |b: &mut Basin, button: host::input::XrButton| {
        let hand = usize::from(button == Primary);
        for state in [0, button.bit(), 0] {
            pair.input.hands[hand].buttons = state;
            pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 11_111_111);
            b.frames(&pair, false).unwrap();
        }
    };
    for key in [
        DpadDown, DpadDown, Primary, DpadDown, DpadDown, Primary, DpadUp, Primary,
    ] {
        tap(&mut b, key);
    }
    assert_eq!(
        b.pause.practice(),
        Some((Mode::FreeForAll, Difficulty::Veteran))
    );
    for key in [
        DpadDown, DpadDown, DpadDown, DpadDown, Primary, DpadRight, Primary,
    ] {
        tap(&mut b, key);
    }
    assert!(!b.pause.open);
    assert_eq!(
        b.player.combat.practice.as_ref().unwrap().difficulty,
        Difficulty::Veteran
    );
    for key in [DpadDown, DpadUp, Primary, DpadRight, Primary] {
        tap(&mut b, key);
    }
    assert!(b.pause.at_home() && b.player.combat.practice.is_none());
}

#[test]
fn crosswind_scores_respawn_and_rematch() {
    use host::input::XrButton::*;
    use rogue_shooter_exact::{
        crosswind::{Difficulty, Mode},
        vr::PausePage,
    };
    let mut b = Basin::new().unwrap();
    let mut pair = synthetic();
    for label in [
        "crosswind-menu",
        "crosswind-countdown",
        "crosswind-teams",
        "crosswind-duel",
        "crosswind-scores",
    ] {
        crosswind_pose(&mut b, &mut pair, label).unwrap();
        b.frames(&pair, true).unwrap();
        if label == "crosswind-duel" {
            assert_eq!(b.player.combat.hit_age, 0);
            assert!(b.player.feedback.pulses[1].is_some());
        }
    }
    assert_eq!(b.pause.board.pause.unwrap().page, PausePage::Standings);
    let tick = b.player.tick;
    let mut tap = |b: &mut Basin, button| {
        for press in [0, button] {
            pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 16_666_667);
            pair.input.hands[1].buttons = press;
            b.frames(&pair, true).unwrap();
        }
    };
    tap(&mut b, Primary.bit());
    assert!(!b.pause.open);
    assert_eq!(b.player.tick, tick);
    let p = &mut b.player.combat.practice.as_mut().unwrap().live.players[0];
    p.hp = 0;
    p.respawn = 2;
    tap(&mut b, 0);
    assert_eq!(b.player.combat.health, 100);
    assert!(b.player.combat.practice.as_ref().unwrap().live.players[0].shield > 0);
    for label in ["crosswind-ffa", "crosswind-finish"] {
        crosswind_pose(&mut b, &mut pair, label).unwrap();
        b.frames(&pair, true).unwrap();
    }
    assert_eq!(b.pause.board.pause.unwrap().page, PausePage::Finish);
    for press in [0, Primary.bit()] {
        pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 16_666_667);
        pair.input.hands[1].buttons = press;
        b.frames(&pair, true).unwrap();
    }
    assert!(!b.pause.open);
    assert_eq!(
        b.pause.practice(),
        Some((Mode::FreeForAll, Difficulty::Standard))
    );
    assert_eq!(b.player.tick, 0);
}

#[test]
fn crosswind_entry_and_cancel() {
    use host::input::XrButton::*;
    let mut b = Basin::new().unwrap();
    let mut pair = synthetic();
    for hand in &mut pair.input.hands {
        hand.active = true;
        hand.tracked = true;
    }
    let mut tick = |b: &mut Basin, y, button| {
        aim_board(&mut pair.input.hands[1], 640., y);
        pair.input.hands[1].buttons = button;
        pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 16_666_667);
        b.frames(&pair, false).unwrap();
    };
    tick(&mut b, 750., 0);
    tick(&mut b, 750., Trigger.bit());
    assert!(
        !b.pause.at_home(),
        "Crosswind must open the local mode chooser"
    );
    tick(&mut b, 750., 0);
    tick(&mut b, 750., Secondary.bit());
    assert!(b.pause.at_home() && !b.player.combat.started);
}

#[test]
fn aim_range_dpad_cycles_once_and_stays_out_of_combat() {
    use host::input::XrButton::*;
    let mut b = Basin::free_roam().unwrap();
    let mut pair = synthetic();
    for h in &mut pair.input.hands {
        h.active = true;
        h.tracked = true;
    }
    let mut step = |b: &mut Basin, buttons| {
        pair.input.hands[0].buttons = buttons;
        pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 11_111_111);
        b.frames(&pair, false).unwrap();
        b.player.combat.range.distance
    };
    assert_eq!(step(&mut b, 0), 0);
    for distance in [5, 10, 25, 50, 0] {
        assert_eq!(step(&mut b, DpadRight.bit()), distance);
        assert_eq!(step(&mut b, DpadRight.bit()), distance);
        step(&mut b, 0);
    }
    assert_eq!(step(&mut b, DpadLeft.bit()), 0);
    assert_eq!(step(&mut b, 0), 50);
    b.player.combat.start(&b.player.body);
    step(&mut b, 0);
    assert_eq!(step(&mut b, DpadRight.bit()), 0);
    assert_eq!(b.menu.aiming.distance(), 50);
}

#[test]
fn wheel_hold_routes_stick_and_cancels_on_focus_loss() {
    use host::input::XrButton::*;
    let mut b = Basin::free_roam().unwrap();
    let mut pair = synthetic();
    for h in &mut pair.input.hands {
        h.active = true;
        h.tracked = true;
    }
    let mut step = |buttons, x, focused| {
        pair.input.hands[0].buttons = buttons;
        pair.input.hands[1].stick.x = x;
        pair.focused = focused;
        pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 16_666_667);
        b.frames(&pair, false).unwrap();
        assert_eq!(b.player.combat.range.distance, 0);
        assert_eq!(b.last_view.unwrap().0.origin[3], 0.);
        b.player.combat.arsenal.id()
    };
    step(0, 0., true);
    for _ in 0..16 {
        assert_eq!(step(DpadLeft.bit(), 1., true), 4);
    }
    step(DpadLeft.bit(), 1., false);
    assert_eq!(step(0, 1., true), 4);
    step(0, 0., true);
    for _ in 0..16 {
        step(DpadLeft.bit(), 1., true);
    }
    assert_eq!(step(0, 1., true), 2);
    assert_eq!(step(0, 1., true), 2);
}

#[test]
fn frame_dpad_navigates_without_leaking_into_play() {
    use host::input::XrButton::*;
    let mut basin = Basin::new().unwrap();
    let mut pair = synthetic();
    for hand in &mut pair.input.hands {
        hand.active = true;
        hand.tracked = true;
    }
    aim_board(&mut pair.input.hands[1], 640., 870.);
    let mut frame = |b: &mut Basin, l: u32, r: u32, focused: bool| {
        pair.input.hands[0].buttons = l;
        pair.input.hands[1].buttons = r;
        pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 11_111_111);
        pair.focused = focused;
        b.frames(&pair, false).unwrap();
    };
    let mut tap = |b: &mut Basin, l, r| {
        frame(b, 0, 0, true);
        frame(b, l, r, true);
    };
    let a = Primary.bit();
    let back = Secondary.bit();
    let row = |b: &Basin| b.pause.board.pause.unwrap().row;
    tap(&mut basin, DpadRight.bit(), 0);
    assert_eq!(row(&basin), 1);
    tap(&mut basin, DpadDown.bit(), 0);
    assert_eq!(row(&basin), 3);
    tap(&mut basin, 0, a);
    assert!(basin.menu.open);
    let bindings = basin.menu.bindings;
    tap(&mut basin, DpadUp.bit(), 0);
    tap(&mut basin, DpadRight.bit(), 0);
    assert_ne!(bindings, basin.menu.bindings);
    tap(&mut basin, DpadUp.bit(), 0);
    tap(&mut basin, DpadRight.bit(), 0);
    assert!(basin.menu.comfort.smooth());
    tap(&mut basin, DpadUp.bit(), 0);
    tap(&mut basin, DpadLeft.bit(), 0);
    assert!(!basin.menu.aiming.holo());
    tap(&mut basin, DpadUp.bit(), 0);
    let original = basin.menu.quality;
    tap(&mut basin, DpadDown.bit(), 0);
    tap(&mut basin, DpadLeft.bit(), 0);
    assert!(basin.menu.open && basin.menu.quality != original);
    tap(&mut basin, 0, back);
    assert_eq!(basin.menu.quality, original);
    assert_eq!(basin.menu.bindings, bindings);
    assert!(!basin.menu.comfort.smooth());
    assert!(basin.menu.aiming.holo());
    tap(&mut basin, DpadUp.bit(), 0);
    tap(&mut basin, DpadLeft.bit(), 0);
    assert_eq!(row(&basin), 0);
    tap(&mut basin, 0, a);
    assert!(basin.player.combat.solo);
    tap(&mut basin, DpadDown.bit(), 0);
    assert!(basin.pause.open);
    for _ in 0..5 {
        frame(&mut basin, DpadDown.bit(), 0, true);
    }
    assert_eq!(row(&basin), 0);
    frame(&mut basin, 0, 0, true);
    for focused in [true, true, false, true, true] {
        frame(&mut basin, DpadDown.bit(), 0, focused);
    }
    assert_eq!(row(&basin), 1);
    frame(&mut basin, 0, back, true);
    assert!(!basin.pause.open);
    assert!(!basin.player.combat.pending_power);
}

#[test]
fn frame_dpad_build_buys_only_the_highlighted_card_once() {
    use host::input::XrButton::*;
    let mut b = Basin::new().unwrap();
    let mut pair = synthetic();
    for hand in &mut pair.input.hands {
        hand.active = true;
        hand.tracked = true;
    }
    aim_board(&mut pair.input.hands[1], 980., 305.);
    let mut tap = |b: &mut Basin, l, r| {
        for (left, right) in [(0, 0), (l, r), (l, r)] {
            pair.input.hands[0].buttons = left;
            pair.input.hands[1].buttons = right;
            pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 11_111_111);
            b.frames(&pair, false).unwrap();
        }
    };
    tap(&mut b, 0, Primary.bit());
    tap(&mut b, 0, Primary.bit());
    assert!(b.player.combat.choosing);
    tap(&mut b, DpadRight.bit(), 0);
    tap(&mut b, 0, Primary.bit());
    assert_eq!(b.player.combat.shop.tab, 1);
    tap(&mut b, DpadDown.bit(), 0);
    assert!(!b.pause.open);
    tap(&mut b, DpadLeft.bit(), 0);
    assert_eq!(b.player.combat.shop.cursor, [193., 351.]);
    tap(&mut b, 0, Primary.bit());
    let run = &b.player.combat;
    assert!(run.choosing && run.credits == 10 && run.inventory == 3);
    tap(&mut b, 0, Secondary.bit());
    assert!(!b.player.combat.choosing);
}

#[test]
fn title_play_purchases_and_retries_use_the_solo_inventory() {
    use host::input::XrButton as Button;
    let mut basin = Basin::new().unwrap();
    let mut pair = synthetic();
    for hand in &mut pair.input.hands {
        hand.active = true;
        hand.tracked = true;
    }
    let mut frame = |b: &mut Basin, buttons, stick, x, y| {
        let hand = &mut pair.input.hands[1];
        hand.buttons = buttons;
        hand.stick.y = stick;
        aim_board(hand, x, y);
        pair.time = xr::Time::from_nanos(pair.time.as_nanos() + 16_666_667);
        b.frames(&pair, false).unwrap();
    };
    let a = Button::Primary.bit();
    let trigger = Button::Trigger.bit();
    frame(&mut basin, a, 0., 440., 560.);
    assert!(basin.pause.open, "start on the main menu even if A is held");
    frame(&mut basin, 0, 0., 440., 560.);
    frame(&mut basin, trigger, 0., 440., 560.);
    assert!(!basin.pause.open);
    let run = &basin.player.combat;
    assert!(run.started);
    assert_eq!(
        (run.wave, run.wait, run.credits, run.inventory, run.weapon),
        (0, 60, 100, 1, 0)
    );
    let entry = run.entry;
    let ammo = run.ammo;
    frame(&mut basin, trigger, 1., 440., 560.);
    assert_eq!(basin.player.combat.ammo, ammo);
    assert!(!basin.player.combat.arsenal.select(4));
    frame(&mut basin, 0, 0., 440., 560.);
    frame(&mut basin, 0, -1., 440., 560.);
    assert_eq!(basin.player.combat.weapon, 0);
    frame(&mut basin, a, 0., 640., 185.);
    frame(&mut basin, 0, 0., 640., 185.);
    let wait = basin.player.combat.wait;
    for x in [640., 180.] {
        let y = if x == 640. { 185. } else { 360. };
        frame(&mut basin, 0, 0., x, y);
        frame(&mut basin, trigger, 0., x, y);
    }
    let run = &basin.player.combat;
    assert_eq!(
        (run.wait, run.inventory, run.weapon, run.credits),
        (wait, 3, 1, 10)
    );
    frame(&mut basin, a, 0., 640., 450.);
    for (stick, id) in [(1., 0), (-1., 1)] {
        frame(&mut basin, 0, 0., 640., 450.);
        frame(&mut basin, 0, stick, 640., 450.);
        assert_eq!(basin.player.combat.weapon, id);
    }
    for _ in 0..60 {
        frame(&mut basin, 0, 0., 640., 450.);
    }
    assert_eq!(basin.player.combat.horde.remaining(), 9);
    basin.player.combat.health = 0;
    for _ in 0..70 {
        frame(&mut basin, a, 0., 430., 665.);
    }
    assert_eq!(basin.player.combat.health, 0);
    frame(&mut basin, 0, 0., 430., 665.);
    frame(&mut basin, a, 0., 430., 665.);
    let run = &basin.player.combat;
    assert_eq!(
        (run.inventory, run.weapon, run.credits, run.health),
        (1, 0, 100, 100)
    );
    assert_eq!(run.entry, entry.wrapping_add(3));
    // A second defeat must start a new reveal after the first retry.
    basin.player.combat.health = 0;
    frame(&mut basin, 0, 0., 850., 665.);
    assert!(basin.pause.open);
    assert!(!basin.pause.board.pause.unwrap().ready());
    for _ in 0..55 {
        frame(&mut basin, 0, 0., 850., 665.);
    }
    frame(&mut basin, trigger, 0., 850., 665.);
    assert!(basin.pause.at_home());
    frame(&mut basin, trigger, 0., 850., 560.);
    assert!(basin.pause.at_home());
    frame(&mut basin, 0, 0., 850., 560.);
    frame(&mut basin, trigger, 0., 850., 560.);
    assert!(!basin.pause.open);
    let roam = &basin.player.combat;
    assert!(!roam.started && !roam.solo);
    assert_eq!((roam.inventory, roam.weapon), (255, 4));
}

#[test]
fn pause_does_not_open_options_or_erase_momentum() {
    use host::input::XrButton as Button;
    let mut basin = Basin::free_roam().unwrap();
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
    let mut basin = Basin::free_roam().unwrap();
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
    for (y, page) in [(582., PausePage::Restart), (653., PausePage::End)] {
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
        assert_eq!(basin.pause.at_home(), page == PausePage::End);
        assert_eq!(basin.pause.open, page == PausePage::End);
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
    let mut basin = Basin::free_roam().unwrap();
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

fn wrist_pose(pair: &mut StereoFrame, flipped: bool) {
    let left = &mut pair.input.hands[0];
    left.active = true;
    left.tracked = true;
    left.grip.position.x = -0.23;
    left.grip.position.y = -0.20;
    left.grip.position.z = -0.44;
    left.aim.rotation = exact_game_core::math::Quat::from_axis_angle(
        exact_game_core::math::Vec3::Z,
        if flipped { 1.45 } else { 0. },
    );
    pair.input.hands[1].active = true;
    pair.input.hands[1].tracked = true;
}

#[test]
fn comfort_map_follows_right_launcher_and_mirrors_roll() {
    use exact_game_core::math::{Quat, Vec3};
    let mut b = Basin::free_roam().unwrap();
    b.menu.comfort.change(5, 1);
    let mut pair = synthetic();
    wrist_pose(&mut pair, true);
    let mut pos = pair.input.hands[0].grip.position;
    pos.x = -pos.x;
    pair.input.hands[1].grip.position = pos;
    for i in 0..20 {
        pair.time = xr::Time::from_nanos(i * 50_000_000);
        if i == 10 {
            pair.input.hands[1].aim.rotation = Quat::from_axis_angle(Vec3::Z, -1.45);
        }
        b.frames(&pair, false).unwrap();
        assert_eq!(b.pause.open, i >= 17);
    }
}

#[test]
fn wrist_map_requires_deliberate_roll_and_fresh_trigger() {
    use host::input::XrButton as Button;
    let mut b = Basin::free_roam().unwrap();
    let mut p = synthetic();
    let step = |b: &mut Basin, p: &mut StereoFrame| {
        p.time = xr::Time::from_nanos(p.time.as_nanos() + 50_000_000);
        b.frames(p, false).unwrap();
    };
    wrist_pose(&mut p, false);
    step(&mut b, &mut p);
    wrist_pose(&mut p, true);
    for _ in 0..5 {
        step(&mut b, &mut p);
    }
    assert!(!b.pause.open);
    for _ in 0..5 {
        step(&mut b, &mut p);
    }
    assert!(b.pause.open, "a sustained palm-up pose should open the map");
    let frozen = (b.player.tick, b.scene_time);
    aim_board(&mut p.input.hands[1], 430., 420.);
    step(&mut b, &mut p);
    p.input.hands[1].buttons = Button::Trigger.bit();
    step(&mut b, &mut p);
    let target = b.pause.waypoint().unwrap();
    assert!((target[0] + 10.97).abs() < 0.1 && (target[1] - 379.59).abs() < 0.1);
    // Moving a held ray or regaining focus must not move the pin.
    aim_board(&mut p.input.hands[1], 550., 670.);
    for focused in [true, false, true, true] {
        p.focused = focused;
        step(&mut b, &mut p);
        assert_eq!(b.pause.waypoint(), Some(target));
    }
    assert_eq!(frozen, (b.player.tick, b.scene_time));
    p.input.hands[1].buttons |= Button::Secondary.bit();
    step(&mut b, &mut p);
    assert!(!b.pause.open);
    let ammo = b.player.combat.arsenal.ammo();
    p.input.hands[1].buttons = Button::Trigger.bit();
    for _ in 0..12 {
        step(&mut b, &mut p);
    }
    assert!(!b.pause.open);
    assert_eq!(ammo, b.player.combat.arsenal.ammo());
    assert_eq!(b.last_view.unwrap().0.waypoint, Some(target));
    // The pause-menu entry works without a gesture and goes back to Pause.
    wrist_pose(&mut p, false);
    p.input.hands[1].buttons = 0;
    p.input.hands[0].buttons = Button::Menu.bit();
    step(&mut b, &mut p);
    p.input.hands[0].buttons = 0;
    aim_board(&mut p.input.hands[1], 290., 511.);
    step(&mut b, &mut p);
    p.input.hands[1].buttons = Button::Trigger.bit();
    step(&mut b, &mut p);
    assert_eq!(
        b.pause.board.pause.unwrap().page,
        rogue_shooter_exact::vr::PausePage::Map
    );
    p.input.hands[1].buttons = 0;
    step(&mut b, &mut p);
    p.input.hands[1].buttons = Button::Primary.bit();
    step(&mut b, &mut p);
    assert_eq!(b.pause.waypoint(), None);
    p.input.hands[1].buttons = 0;
    step(&mut b, &mut p);
    p.input.hands[0].buttons = Button::DpadRight.bit();
    step(&mut b, &mut p);
    let cursor = b.pause.board.pause.unwrap().pointer.unwrap();
    assert!(cursor[0] > 437.);
    p.input.hands[0].buttons = 0;
    p.input.hands[1].buttons = Button::Trigger.bit();
    step(&mut b, &mut p);
    assert_eq!(b.pause.waypoint(), Some([50., 360.]));
    p.input.hands[1].buttons = 0;
    step(&mut b, &mut p);
    p.input.hands[1].buttons = Button::Secondary.bit();
    step(&mut b, &mut p);
    assert_eq!(
        b.pause.board.pause.unwrap().page,
        rogue_shooter_exact::vr::PausePage::Run
    );
}

#[test]
fn map_targets_cover_the_survey_without_picking_the_journal() {
    use rogue_shooter_exact::vr::MapTarget::{self, *};
    assert_eq!(MapTarget::at([118., 113.5]), Some(Place([-500., 860.])));
    assert_eq!(MapTarget::at([756., 751.5]), Some(Place([500., -140.])));
    assert_eq!(MapTarget::at([437., 432.5]), Some(Place([0., 360.])));
    assert_eq!(MapTarget::at([970., 400.]), None);
    assert_eq!(MapTarget::at([1069., 70.]), Some(Close));
    assert_eq!(MapTarget::at([960., 835.]), Some(Clear));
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
        &[
            "spawn",
            "pool",
            "combat",
            "swing",
            "horde",
            "build",
            "map",
            "crosswind",
        ]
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
        if label == "crosswind" {
            use rogue_shooter_exact::crosswind::{session::PracticeInput, Difficulty, Mode};
            basin.pause = Default::default();
            basin.player = player::Player::practice(Mode::Teams, Difficulty::Standard);
            let mut session = basin.player.combat.practice.take().unwrap();
            for _ in 0..355 {
                session.practice_tick(PracticeInput {
                    movement: [0., 0.65],
                    ..Default::default()
                });
            }
            basin.player.sync_match(&session.live);
            basin.player.combat.practice = Some(session);
            pair.input = synthetic().input;
            for (i, h) in pair.input.hands.iter_mut().enumerate() {
                h.active = true;
                h.tracked = true;
                h.grip.position = exact_game_core::math::Vec3::new(
                    if i == 0 { -0.25 } else { 0.25 },
                    -0.26,
                    -0.47,
                );
            }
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
            if label == "crosswind" && frame > 1 {
                pair.input.hands[0].stick.y = 1.;
                pair.input.hands[1].buttons = host::input::XrButton::Trigger.bit();
            }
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
            if label == "map" {
                use host::input::XrButton as Button;
                wrist_pose(&mut pair, false);
                pair.input.hands[0].buttons = if frame == 1 { Button::Menu.bit() } else { 0 };
                let right = &mut pair.input.hands[1];
                if frame < 5 {
                    aim_board(right, 290., 511.);
                } else {
                    aim_board(right, 496., 492.);
                }
                right.buttons = if matches!(frame, 4 | 7) {
                    Button::Trigger.bit()
                } else {
                    0
                };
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
        if label == "map"
            && (!basin
                .pause
                .board
                .pause
                .is_some_and(|p| p.page == rogue_shooter_exact::vr::PausePage::Map)
                || basin.pause.waypoint().is_none())
        {
            return Err("missing navigation workload; fix: open the map and pin a destination before measuring".into());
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
