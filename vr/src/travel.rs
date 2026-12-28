//! Controller casts across the map, using the live placement and motion paths.
use rogue_shooter_exact::{
    motion::{Control, Motion},
    vr, world,
};

#[test]
fn cable_cars_keep_the_slope_of_their_track() {
    let mut cars = Vec::new();
    for [x, y] in world::STARTS {
        let mut body = Motion::default();
        body.x = x;
        body.y = y;
        vr::scenery_instances(&body, 0, |_, item, _| {
            if item[7] == 80. && !cars.contains(&item) {
                cars.push(item);
            }
        });
    }
    assert!(!cars.is_empty());
    assert!(cars.iter().all(|c| c[10].abs() > 1.));
    assert!(
        cars.iter().any(|c| c[8].abs() > 0.1),
        "missing cable rise: {cars:?}"
    );
}

#[test]
fn grapple_reaches_moving_airships_on_both_sides() {
    let mut ships = Vec::new();
    for [x, y] in world::STARTS {
        let mut body = Motion::default();
        body.x = x;
        body.y = y;
        vr::scenery_instances(&body, 23, |_, item, _| {
            if item[7] == 74. && !ships.contains(&item) {
                ships.push(item);
            }
        });
    }
    assert_eq!(ships.len(), 3);
    for [x, y, z, yaw, k, ..] in ships {
        let (s, c) = yaw.sin_cos();
        for side in [-1., 1.] {
            let mut body = Motion::default();
            body.x = x + s * side * k * 16.;
            body.y = y + c * side * k * 16.;
            body.z = z - body.eye() + body.z;
            body.grounded = false;
            let from = [body.x, body.y, z];
            let ray = [-s * side, -c * side, 0.];
            let cast = body.hand_cast(from, ray, 23);
            let first = cast.point().expect("airship grip");
            for tick in 23..=60 {
                body.step_with_cast(
                    Control {
                        tick,
                        grapple: true,
                        ..Default::default()
                    },
                    (tick == 23).then_some(cast),
                );
                assert!(body.tether.is_some());
            }
            assert_ne!(body.tether, Some(first));
        }
    }
}

#[test]
fn grapple_sweep_across_all_districts() {
    for [x, y] in world::STARTS {
        let mut body = Motion::default();
        body.x = x;
        body.y = y;
        body.z = world::floor(x, y);
        let mut hits = 0;
        let mut blocked = 0;
        for index in 0..24 {
            let yaw = std::f32::consts::TAU * index as f32 / 24.;
            let (s, c) = yaw.sin_cos();
            for pitch in [-0.32_f32, 0., 0.35] {
                let (rise, run) = pitch.sin_cos();
                let ray = [s * run, c * run, rise];
                let from = [
                    x + s * 0.44 - c * 0.23,
                    y + c * 0.44 + s * 0.23,
                    body.eye() - 0.18,
                ];
                let mut p = body;
                let cast = p.hand_cast(from, ray, 0);
                if cast.point().is_none() {
                    assert!(
                        world::anchor(from[0], from[1], from[2], ray).is_none(),
                        "lost a direct target from {from:?} along {ray:?}"
                    );
                    continue;
                }
                hits += 1;
                for tick in 0..100 {
                    p.step_with_cast(
                        Control {
                            tick,
                            grapple: tick == 0 || tick < 54 && p.tether.is_some(),
                            ..Default::default()
                        },
                        (tick == 0).then_some(cast),
                    );
                    assert!(p.z.is_finite() && p.z >= world::ground(p.x, p.y) - 0.001);
                }
                if (x - p.x).hypot(y - p.y) < 0.25 {
                    blocked += 1;
                }
            }
        }
        println!("district {x},{y}: {hits} grips, {blocked} stalled");
        assert!(hits >= 20 && blocked == 0);
    }
}
