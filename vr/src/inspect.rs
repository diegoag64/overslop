use super::*;
use openxr as xr;
pub fn run(basin: &mut Basin) -> Result<()> {
    let mut gpu = if std::env::var_os("EXACT_VK_VALIDATE").is_some() {
        exact_gpu_vulkan::VulkanDevice::with_validation(Default::default())?
    } else {
        exact_gpu_vulkan::VulkanDevice::new(Default::default())?
    };
    gpu.register_manifest(BUNDLE)?;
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
    let mut previous: Option<[Vec<u8>; 2]> = None;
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
            right.grip.position.x = 0.30;
            right.grip.position.y = -0.24;
            right.grip.position.z = -0.43;
            right.buttons = match step {
                3 => host::input::XrButton::Trigger.bit(),
                4 => host::input::XrButton::Secondary.bit(),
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
        let frames = basin.frames(&pair, true)?;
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
        if !label.starts_with("pool") && !matches!(label, "flight" | "attack") {
            check(&images[0], &images[1], 2..=10)?;
        }
        if let Some(last) = previous.take() {
            for (a, b) in last.iter().zip(&images) {
                if label == "pool-shift" {
                    check_pool(a, b)?;
                } else if step == 1 {
                    check(a, b, 6..=22)?;
                } else if label == "offset" {
                    check_surfaces(a, b)?;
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
    // The foreground fence ends against the cyan pool. Its right edge must
    // move left for both the 64 mm eye separation and the 150 mm head lean.
    let fence = |rgba: &[u8]| {
        let row = &rgba[555 * 960 * 4..][..240 * 4];
        row.chunks_exact(4)
            .rposition(|p| p[0] > 60 && p[0] as u16 > p[1] as u16 * 3 / 2)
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
