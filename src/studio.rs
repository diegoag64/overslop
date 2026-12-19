//! The VFX Studio worker advances the scenery clock and follows the editor's
//! camera. It never starts a match, the network, or the runner simulation.
use super::*;
pub(crate) mod placements;
use placements::Placements;

/// The host-side preview entry point also compiles in the regular game tests.
#[cfg(not(target_arch = "wasm32"))]
pub fn preview_schema() {
    crate::landscape::studio::export_basin()
        .expect("Basin export failed. fix: check the assets and target/levels permissions");
    exact_game_web::schema::Bridge::new(&[])
        .message_in(CAMERA)
        .message_in(WINTER)
        .message_in(placements::INPUT)
        .print::<Preview>(SEED);
}

const TOPIC: &str = "studio.camera";
pub const CAMERA: Publication<CameraView> = Publication::named(TOPIC);

#[derive(Clone, Copy, PartialEq, Data)]
pub struct CameraView {
    pub level: u32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
}

impl CameraView {
    pub fn latest(input: &Input) -> Option<Self> {
        input.messages().iter().rev().find_map(|m| {
            if m.topic != TOPIC {
                return None;
            }
            let v = m.value::<Self>().ok()?;
            (v.level <= 1
                && v.x.is_finite()
                && v.y.is_finite()
                && v.z.is_finite()
                && v.yaw.is_finite()
                && v.pitch.is_finite()
                && v.fov > 0.
                && v.fov < std::f32::consts::PI)
                .then_some(v)
        })
    }
}

// Optional Crosswind art direction. Only the preview registers this input.
const WINTER_TOPIC: &str = "studio.crosswind.winter";
#[cfg(not(target_arch = "wasm32"))]
const WINTER: Publication<Winter> = Publication::named(WINTER_TOPIC);

#[derive(Clone, Copy, Default, PartialEq, Data)]
pub(crate) struct Winter {
    pub enabled: bool,
    pub twilight: f32,
    pub fog: f32,
    pub snow: f32,
    pub cover: f32,
    pub lit: f32,
    pub seed: u32,
    pub rows: u32,
    pub glow: f32,
}
components! { resources: [Winter, Placements] }

impl Winter {
    fn valid(self) -> bool {
        self.rows <= 6
            && self.seed <= 9999
            && [
                self.twilight,
                self.fog,
                self.snow,
                self.cover,
                self.lit,
                self.glow,
            ]
            .iter()
            .all(|v| (0.0..=1.0).contains(v))
    }
}

pub struct Preview;

impl Game for Preview {
    type Args = Args;

    fn registration() -> Registration {
        Registration::new()
            .hz(60)
            .list(crate::list())
            .list(list())
            .list(exact_game_post::scene_scale_list())
            .list(exact_game_render_core::list())
    }

    fn setup(w: &mut World, _: &Args) {
        let mut run = State::default();
        run.prefs.detail = 2;
        w.insert_resource(run);
        w.insert_resource(Winter::default());
        w.insert_resource(Placements::default());
    }

    fn tick(w: &mut World, input: &Input, _: &Args) {
        if let Some(value) = input
            .messages()
            .iter()
            .rev()
            .filter(|m| m.topic == WINTER_TOPIC)
            .find_map(|m| m.value::<Winter>().ok().filter(|v| v.valid()))
        {
            *w.resource_mut::<Winter>() = value;
        }
        for message in input
            .messages()
            .iter()
            .filter(|m| m.topic == placements::TOPIC)
        {
            if let Ok(mut value) = message.value::<Placements>() {
                if value.resolve(&w.resource::<Placements>()) {
                    *w.resource_mut::<Placements>() = value;
                }
            }
        }
        let mut run = w.resource_mut::<State>();
        run.time = run.time.wrapping_add(1);
        if let Some(v) = CameraView::latest(input) {
            // Overslop is Z-up, facing +Y at yaw zero. Its FOV is an
            // additive offset from the player's vertical preference.
            run.entry = v.level;
            run.body.x = v.x;
            run.body.y = -v.z;
            run.body.z = v.y - run.body.height;
            run.yaw = -v.yaw;
            run.pitch = v.pitch;
            run.body.fov = v.fov - f32::from(run.prefs.fov).to_radians();
        }
    }

    fn present(_: &Read, _: &mut Present, _: &Settings) {}

    fn view(w: &Read, v: &mut ViewTick) {
        v.camera(Camera::new(Pose::IDENTITY, Lens::orthographic(2.0)));
        #[cfg(target_arch = "wasm32")]
        exact_game_post::scene_scale(v, 100);
        let pixels = v.size_pixels();
        v.instance("overslop").look(Scene {
            coop_epoch: None,
            arena: None,
            team: None,
            run: *w.resource::<State>(),
            opening: false,
            preview: true,
            #[cfg(studio_preview)]
            winter: *w.resource::<Winter>(),
            #[cfg(studio_preview)]
            placements: (*w.resource::<Placements>()).clone(),
            pixels,
            picture: Picture::default(),
        });
    }
}

impl WebGame for Preview {
    #[cfg(target_arch = "wasm32")]
    fn renderer(caps: exact_game_web::Capabilities, generation: u32, lifetime: u64) -> Renderer {
        TheGame::renderer(caps, generation, lifetime)
    }
    fn producers(renderer: &mut Renderer) {
        TheGame::producers(renderer);
    }
    fn identity() -> Identity {
        Identity {
            logic: 0x7374_7564_696f_0003,
            ..IDENTITY
        }
    }
}

#[cfg(test)]
#[test]
fn preview_tracks_the_last_valid_pose_without_playing() {
    let mut sim = Sim::new::<Preview>(Args::default(), SEED, Preview::identity()).unwrap();
    let view = CameraView {
        level: 1,
        x: 3.,
        y: 11.,
        z: 22.,
        yaw: 0.5,
        pitch: -0.27,
        fov: 1.1,
    };
    sim.send(TOPIC, CameraView { level: 0, ..view }).unwrap();
    sim.send(TOPIC, view).unwrap();
    sim.send(TOPIC, CameraView { level: 2, ..view }).unwrap();
    sim.send(
        TOPIC,
        CameraView {
            x: 42.,
            fov: 0.,
            ..view
        },
    )
    .unwrap();
    sim.send(TOPIC, 0u8).unwrap();
    sim.step(120);
    let run = *sim.world().resource::<State>();
    assert_eq!(run.entry, 1);
    assert_eq!(run.eye(), [3., -22., 11.]);
    assert_eq!((run.yaw, run.pitch), (-0.5, -0.27));
    assert!((run.body.fov + f32::from(run.prefs.fov).to_radians() - 1.1).abs() < 1e-6);
    assert_eq!((run.time, run.wave, run.wait), (120, 0, 60));
    sim.send(
        TOPIC,
        CameraView {
            level: 0,
            y: 41.,
            ..view
        },
    )
    .unwrap();
    sim.step(1);
    let run = *sim.world().resource::<State>();
    assert_eq!((run.entry, run.body.eye()), (0, 41.));
}

#[test]
fn winter_edits_are_validated_and_independent_of_the_camera() {
    let mut sim = Sim::new::<Preview>(Args::default(), SEED, Preview::identity()).unwrap();
    let view = Winter {
        enabled: true,
        rows: 4,
        lit: 0.65,
        seed: 912,
        ..Default::default()
    };
    sim.send(WINTER_TOPIC, view).unwrap();
    sim.send(WINTER_TOPIC, Winter { rows: 9, ..view }).unwrap();
    sim.send(WINTER_TOPIC, Winter { snow: -1., ..view })
        .unwrap();
    sim.step(2);
    assert!(*sim.world().resource::<Winter>() == view);
    sim.send(WINTER_TOPIC, Winter::default()).unwrap();
    sim.step(1);
    assert!(!sim.world().resource::<Winter>().enabled);
}
