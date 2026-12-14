//! Drawing: the renderer's upload, the presentation switches (layout, screens, effects, text speed)
//! and the frame the window presents.

use super::App;
use super::fight;
use super::status;
use crate::gpu::Gpu;
use crate::hud::HudInfo;
use crate::hud::time_label;
use crate::screens;
use crate::screens::Layout;
use crate::screens::ScreenMode;
use crate::talk::Talk;
use dq9_core::cutscene::TexelOp;
use dq9_core::field;
use dq9_core::movement::Hero;
use dq9_core::party::Party;
use dq9_core::state::{WINGED_TINT, hero_winged};
use dq9_formats::font::{Font, FontId};
use dq9_formats::{Gpc2, Table};
use dq9_render::AnimatedScene;
use dq9_render::Camera;
use dq9_render::CameraMode;
use dq9_render::EnhancedOptions;
use dq9_render::Panel;
use dq9_render::Renderer;
#[cfg(not(target_arch = "wasm32"))]
use dq9_render::Scene;
use dq9_render::TexelTint;
use dq9_render::Viewport;
use dq9_render::map_screen;
use dq9_render::map_screen::{Content, Layers, MapScreen, Mode, View};
use dq9_render::ui::{Atlas, Quad};
use glam::Vec3;

/// How the frame is presented: where the DS screens go, the enhanced effects and the bottom
/// screen's placeholder.
pub(super) struct Presentation {
    /// Where the field and its message window are drawn (`--screens`, the page's "Screens"
    /// select, `?screens=`): the port's own assignment or the original's. Not in [`Options`]
    /// because the headless drivers and their tests never draw a frame.
    pub(super) screens: ScreenMode,
    /// The enhanced presentation's switches (`--fx`/`--no-fx`, the page's checkboxes): every
    /// effect of the 16:9 and reactive layouts except the opt-in contact shadows
    /// ([`EnhancedOptions::DEFAULT`]). Not in [`Options`] because the headless drivers never
    /// draw a frame.
    pub(super) fx: EnhancedOptions,
    /// Placeholder of the bottom DS screen, created with the surface format.
    pub(super) panel: Option<Panel>,
    /// The original's map screen (its pipeline), created with the surface format on the first
    /// field drawn in `original` mode.
    pub(super) map_screen: Option<MapScreen>,
    /// The map screen's two textures for the loaded map.
    pub(super) map_layers: Option<Layers>,
    /// The decoded map screen of the loaded map, kept until the map changes.
    pub(super) map_data: Option<MapScreenData>,
    /// The map the map screen failed for, with the reason the status line gave: the
    /// placeholder stays and the failure is not retried every frame.
    pub(super) map_error: Option<(u16, String)>,
}

impl Presentation {
    pub(super) fn new() -> Self {
        Self {
            screens: ScreenMode::default(),
            fx: EnhancedOptions::DEFAULT,
            panel: None,
            map_screen: None,
            map_layers: None,
            map_data: None,
            map_error: None,
        }
    }
}

/// The map screen's data for one map, decoded once per map load (`dq9_render::map_screen`).
pub(super) struct MapScreenData {
    /// `MapEntry::id` of the map the data was decoded for.
    id: u16,
    content: Content,
    /// The draw mode's state across frames: mode 0's scroll, mode 3's pan.
    view: View,
}

impl App {
    /// Decodes and uploads the original's map screen for the loaded map, once per map, when
    /// `--screens original` draws the field on the bottom LCD and the top one gets the map
    /// (`re/bottom-screen.md` § 2.1). A map whose data is missing leaves the placeholder and
    /// prints the reason once (the failure is remembered for that map).
    fn prepare_map_screen(&mut self) {
        if self.presentation.screens != ScreenMode::Original {
            return;
        }
        let Some((entry, _)) = &self.current else {
            return;
        };
        let (id, code) = (entry.id, entry.code.clone());
        if self
            .presentation
            .map_data
            .as_ref()
            .is_some_and(|data| data.id == id)
        {
            return;
        }
        if self
            .presentation
            .map_error
            .as_ref()
            .is_some_and(|(failed, _)| *failed == id)
        {
            return;
        }
        let (Some(rom), Some(gpu)) = (&self.rom, &self.gpu) else {
            return;
        };
        match load_map_screen(rom, &code, id) {
            Ok(content) => {
                let screen = self
                    .presentation
                    .map_screen
                    .get_or_insert_with(|| MapScreen::new(&gpu.device, gpu.config.format));
                self.presentation.map_layers =
                    Some(screen.layers(&gpu.device, &gpu.queue, &content));
                // The mode-0 loader's draw mode comes from the map kind (`0x02021578`): kind 0
                // is mode 3 (vertical pan) and kind 7 mode 1 (fixed picture); every other kind
                // is mode 0 and starts with the leader on the anchor (`0x0202445c`).
                let leader = self.hero.as_ref().map_or((0.0, 0.0), |hero| {
                    let position = hero.position();
                    (position.x, position.z)
                });
                let view = View::new(Mode::of_kind(entry.byte_c & 0xf), &content, leader);
                self.presentation.map_data = Some(MapScreenData { id, content, view });
                self.presentation.map_error = None;
            }
            Err(e) => {
                status(&format!("map screen ({code}): {e}"));
                self.presentation.map_data = None;
                self.presentation.map_layers = None;
                self.presentation.map_error = Some((id, e));
            }
        }
    }

    /// The hero's Celestrian form in the field: while [`hero_winged`] holds for the map and the
    /// story point, his models' palettes get [`WINGED_TINT`] added, the operation the game
    /// applies with trigger action `0x97(1)` (`ov_017::021bdb78`, `0218fcf8`, `0218fd34`: the
    /// same palette operation as native 238, so the cutscenes' hero and the field's look alike),
    /// and he wears his wings and halo ([`WingedForm`]). An event leaves the hero's colours and
    /// attachments to its script (its end puts them back, and this puts the form back with
    /// them); rebuilding the hero (equipment) drops the tint and this restores it. The first time
    /// the form is wanted its two models join the scene, which rebuilds the renderer once.
    /// Draw-only: nothing of the logic reads it.
    pub(super) fn sync_winged(&mut self) {
        let track = &self.state.tracks[self.state.track];
        let winged = self.current.as_ref().is_some_and(|(entry, _)| {
            hero_winged(entry.id, i32::from(track.chapter), i32::from(track.step))
        });
        let pose = match (&self.hero, self.events.hero_hidden()) {
            (Some(hero), false) => Some((hero.position(), field::angle_of_yaw(hero.yaw()))),
            _ => None,
        };
        let (Some(runtime), Some(instance)) = (self.runtime.as_mut(), self.hero_instance) else {
            return;
        };
        let scripted = self.events.is_active();
        match Self::winged_in_scene(
            runtime,
            instance,
            (winged, scripted),
            pose,
            self.rom.as_deref(),
        ) {
            Ok(true) => self.upload(),
            Ok(false) => {}
            Err(e) => status(&format!("winged form: {e:#}")),
        }
    }

    /// [`App::sync_winged`] on a scene: the hero's tint and his wings and halo for `winged`
    /// (the gate) unless a script runs (`scripted`: it owns both). `pose` is the hero's position
    /// and object angle, `None` while he is hidden. Also what `--screenshot` draws. Returns
    /// whether the scene gained geometry and the renderer must be built again.
    pub(crate) fn winged_in_scene(
        runtime: &mut AnimatedScene,
        hero_instance: usize,
        (winged, scripted): (bool, bool),
        pose: Option<(Vec3, f32)>,
        rom: Option<&[u8]>,
    ) -> anyhow::Result<bool> {
        if !scripted {
            tint_hero_model(runtime, hero_instance, winged_tint(winged));
        }
        show_winged_form(runtime, winged && !scripted, pose, rom)
    }

    pub(super) fn upload(&mut self) {
        let Some(gpu) = &self.gpu else {
            return;
        };
        let (scene, environment) = match (&self.encounter.battle, &self.runtime) {
            (Some(battle), _) => (&battle.runtime().scene, battle.environment.clone()),
            (None, Some(runtime)) => (&runtime.scene, self.environment.clone()),
            (None, None) => return,
        };
        self.renderer = Some(Renderer::new_with(
            &gpu.device,
            &gpu.queue,
            gpu.config.format,
            scene,
            self.enhanced(),
        ));
        if let Some(renderer) = &mut self.renderer {
            renderer.set_reactive(self.options.layout.is_reactive());
            renderer.environment = environment;
            renderer.environment.cover = (self.encounter.battle_cover > 0.0).then_some([
                0.0,
                0.0,
                0.0,
                self.encounter.battle_cover,
            ]);
        }
    }

    /// The enhanced presentation's switches, when the layout shows its single field.
    fn enhanced(&self) -> Option<EnhancedOptions> {
        self.options
            .layout
            .fills_window()
            .then_some(self.presentation.fx)
    }

    /// Switches effects of the enhanced presentation (`--fx`/`--no-fx`, the page's
    /// checkboxes). The post pass reads the mask every frame, so no texture or pipeline is
    /// rebuilt.
    pub fn set_fx(&mut self, fx: EnhancedOptions) {
        self.presentation.fx = fx;
        let enhanced = self.enhanced();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_enhanced(enhanced);
        }
    }

    pub(super) fn update_title(&self) {
        let (Some(window), Some((entry, label))) = (&self.window, &self.current) else {
            return;
        };
        let mode = match self.view.camera.mode {
            CameraMode::Orbit => "orbit",
            CameraMode::Fly => "fly",
        };
        window.set_title(&format!(
            "DQ9 Rust: {} {} ({label}), time {}, {mode}",
            entry.id, entry.code, self.time
        ));
    }

    /// Changes the presentation; entering or leaving the enhanced layouts rebuilds the
    /// renderer because the enhanced mode changes texture filtering and adds the post pass.
    pub(super) fn set_layout(&mut self, layout: Layout) {
        if layout == self.options.layout {
            return;
        }
        let rebuild = layout.fills_window() != self.options.layout.fills_window();
        self.options.layout = layout;
        if rebuild {
            self.upload();
        }
        if let Some(renderer) = &mut self.renderer {
            renderer.set_reactive(layout.is_reactive());
        }
    }

    /// Picks where the field and its message window are drawn (`--screens`, the page's
    /// "Screens" select, `?screens=`); a battle keeps the port's assignment.
    pub fn set_screens(&mut self, screens: ScreenMode) {
        self.presentation.screens = screens;
    }

    /// Sets how fast dialogue text types (`--text-speed`, `?textspeed=`); `Normal` is the
    /// original's rate (`docs/re/dialogue.md`).
    pub fn set_text_speed(&mut self, speed: dq9_core::talk::TextSpeed) {
        self.talk.set_text_speed(speed);
    }

    pub(super) fn redraw(&mut self) {
        self.update();
        if !self.session_renders() {
            return;
        }
        // The title and the creation screen's pages draw their own frame; the creation
        // preview page draws the created hero with a scene of its own (`ov_009::02187b34`,
        // `app/character.rs::model_preview`), which `App::creation_quads` then overlays.
        #[cfg(not(target_arch = "wasm32"))]
        if self.creation.is_some() {
            let model = self
                .creation
                .as_ref()
                .and_then(|creation| creation.preview_model())
                .is_some();
            let quads = self
                .talk
                .with_ui(|atlas, font| self.creation_quads(atlas, font));
            if model {
                self.draw_creation_model(quads);
            } else {
                self.draw_placeholder(quads, "creation");
            }
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.title.is_some() {
            let quads = self
                .talk
                .with_ui(|atlas, font| self.title_quads(atlas, font));
            self.draw_placeholder(quads, "title");
            return;
        }
        // The ending's staff roll takes the screen the field would use, with the port's
        // quads (`app/credits.rs`); the world keeps stepping behind it.
        #[cfg(not(target_arch = "wasm32"))]
        if self.credits.is_some() {
            let quads = self.talk.with_ui(|atlas, font| {
                self.credits
                    .as_ref()
                    .map(|credits| credits.quads(atlas, font))
            });
            self.draw_placeholder(quads.flatten(), "credits");
            return;
        }
        if self.battle().is_some() {
            let camera = self.draw_battle();
            self.present_frame(&camera, false, false);
            return;
        }
        // The encounter's swirl over the field: posed at the clock's model frame and pinned in
        // front of the rolling, narrowing field camera (`docs/re/battle-transition.md`).
        self.draw_swirl(self.swirl_clock());
        self.sync_winged();
        if let (Some(runtime), Some(gpu), Some(renderer)) =
            (&mut self.runtime, &self.gpu, &mut self.renderer)
            && let Err(e) = runtime
                .face_camera(&self.view.camera)
                .and_then(|()| runtime.upload(renderer, &gpu.device, &gpu.queue))
        {
            status(&format!("animation upload failed: {e}"));
            self.runtime = None;
            self.renderer = None;
            return;
        }
        if let (Some(gpu), Some(renderer), Some(runtime)) =
            (&self.gpu, &mut self.renderer, &self.runtime)
        {
            // Instances an event moved.
            for index in self.events.take_dirty() {
                if let Some(instance) = runtime.scene.instances.get(index) {
                    renderer.update_instance_world(&gpu.queue, index, instance.world);
                }
            }
            // The roaming monsters move each field step (at most twelve instances).
            for (index, world) in self.roaming.instance_worlds(runtime) {
                renderer.update_instance_world(&gpu.queue, index, world);
            }
            // The hero's wings and halo follow his bones each frame.
            if let Some(form) = WingedForm::find(runtime) {
                for index in [form.wings, form.halo] {
                    renderer.update_instance_world(
                        &gpu.queue,
                        index,
                        runtime.scene.instances[index].world,
                    );
                }
            }
        }
        if let (Some(gpu), Some(renderer), Some(runtime), Some(hero), Some(index)) = (
            &self.gpu,
            &mut self.renderer,
            &self.runtime,
            &self.hero,
            self.hero_instance,
        ) {
            let world = if self.events.hero_hidden() {
                glam::Mat4::from_scale(Vec3::ZERO)
            } else {
                runtime.hero_world(hero.position(), field::angle_of_yaw(hero.yaw()))
            };
            if !renderer.update_instance_world(&gpu.queue, index, world) {
                status("hero instance is unavailable");
            }
        }
        let camera = self.view.camera;
        let swapped = self.events.screen_swapped();
        self.present_frame(&camera, swapped, true);
    }

    /// Presents one frame of a screen that is only the port's own quads (the title, the
    /// creation screen): the placeholder panel fills the window and the quads are drawn on
    /// the screen the field would use. No scene or renderer is involved, so the app can boot
    /// without a map (`docs/app/title.md`, `docs/app/character-creation.md`).
    #[cfg(not(target_arch = "wasm32"))]
    fn draw_placeholder(&mut self, quads: Option<Vec<Quad>>, label: &'static str) {
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gpu.surface.configure(&gpu.device, &gpu.config);
                return;
            }
            _ => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let (w, h) = (gpu.config.width, gpu.config.height);
        let field =
            screens::screens(self.options.layout, w, h).field_for(self.presentation.screens, false);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(label) });
        let panel = self
            .presentation
            .panel
            .get_or_insert_with(|| Panel::new(&gpu.device, gpu.config.format));
        panel.draw(&mut encoder, &view, Viewport::full(w.max(1), h.max(1)));
        if let Some(quads) = quads {
            self.talk.draw_screens(
                &gpu.device,
                &gpu.queue,
                gpu.config.format,
                &mut encoder,
                &view,
                &[(field, quads)],
            );
        }
        gpu.queue.submit([encoder.finish()]);
        gpu.queue.present(frame);
    }

    /// Presents the creation screen's preview page: the hero's rig from the page's own scene
    /// (`app/character.rs::model_preview`) on the screen the field would use, the placeholder
    /// panel where the field is not, then the page's text bands. No map, no field scene: the
    /// model is the whole picture (`ov_009::02187b34` draws the created hero alone).
    #[cfg(not(target_arch = "wasm32"))]
    fn draw_creation_model(&mut self, quads: Option<Vec<Quad>>) {
        let Some(model) = self
            .creation
            .as_mut()
            .and_then(|creation| creation.preview_model_mut())
        else {
            return;
        };
        let camera = frame_hero(&model.runtime.scene);
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gpu.surface.configure(&gpu.device, &gpu.config);
                return;
            }
            _ => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let (w, h) = (gpu.config.width, gpu.config.height);
        let field =
            screens::screens(self.options.layout, w, h).field_for(self.presentation.screens, false);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("creation preview"),
            });
        model.renderer.render(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            (&view, (w, h)),
            field,
            &camera,
        );
        // No placeholder panel: the renderer's pass clears the whole window and paints the
        // page's background, and the bands are drawn over the field's viewport.
        if let Some(quads) = quads {
            self.talk.draw_screens(
                &gpu.device,
                &gpu.queue,
                gpu.config.format,
                &mut encoder,
                &view,
                &[(field, quads)],
            );
        }
        gpu.queue.submit([encoder.finish()]);
        gpu.queue.present(frame);
    }

    /// Presents one frame of the active scene: the 3D screen, the panel that fills the freed
    /// screen, and the message window when the field draws one. `swapped` is the script's
    /// screen swap (natives 109/110); the battle keeps the default layout.
    fn present_frame(&mut self, camera: &Camera, swapped: bool, messages: bool) {
        // The balloon over a speaker is projected with the camera this frame draws the field
        // with (`func_0202ec84` of the original, `docs/re/dialogue.md` § Balloons).
        self.talk
            .set_view(camera, self.options.layout.is_reactive());
        // The original's map screen is decoded and uploaded before the frame's GPU state is
        // borrowed (once per map).
        self.prepare_map_screen();
        let (Some(gpu), Some(renderer)) = (&mut self.gpu, &mut self.renderer) else {
            return;
        };
        #[cfg(target_arch = "wasm32")]
        gpu.sync_canvas_size();
        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gpu.surface.configure(&gpu.device, &gpu.config);
                return;
            }
            _ => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let (w, h) = (gpu.config.width, gpu.config.height);
        let screens = screens::screens(self.options.layout, w, h);
        // 109/110 (`POWCNT1` bit 15) and `--screens` decide where the field and the message
        // window go. A fight keeps the port's assignment, which is the original's for a battle
        // (`re/bottom-screen.md` § 3), so the battle scene is never moved by `--screens`.
        let mode = if self.encounter.battle.is_some() {
            ScreenMode::Port
        } else {
            self.presentation.screens
        };
        let field = screens.field_for(mode, swapped);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        renderer.render(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            (&view, (w, h)),
            field,
            camera,
        );
        if let Some(overlay) = screens.overlay_for(mode, swapped) {
            // The original's map screen fills the top LCD while the field shows (free control
            // and field cutscenes, `re/bottom-screen.md` § 2.1); the placeholder only when its
            // data is missing, which the status line named when the map loaded.
            let mut drawn = false;
            if mode == ScreenMode::Original && self.encounter.battle.is_none() {
                drawn = draw_map_screen(
                    self.presentation.map_screen.as_ref(),
                    self.presentation.map_layers.as_ref(),
                    self.presentation.map_data.as_mut(),
                    &self.party,
                    self.hero.as_ref(),
                    &mut self.talk,
                    gpu,
                    &mut encoder,
                    &view,
                    overlay,
                );
            }
            if !drawn {
                let panel = self
                    .presentation
                    .panel
                    .get_or_insert_with(|| Panel::new(&gpu.device, gpu.config.format));
                panel.draw(&mut encoder, &view, overlay);
            }
        }
        if messages && self.options.layout.fills_window() {
            if let Some((entry, label)) = &self.current {
                let info = HudInfo {
                    title: label,
                    code: &entry.code,
                    time: time_label(self.day.phase()),
                    party: Some(&self.party),
                    glass: self.presentation.fx.glass,
                };
                // The 16:9 layout keeps its 960 × 540 canvas; the reactive one lays the
                // interface out over the whole window, at the window's own aspect.
                let canvas = if self.options.layout.is_reactive() {
                    crate::hud::Canvas::for_window(field.width, field.height)
                } else {
                    crate::hud::Canvas::ENHANCED
                };
                self.talk.draw_hud(
                    &gpu.device,
                    &gpu.queue,
                    gpu.config.format,
                    &mut encoder,
                    &view,
                    field,
                    canvas,
                    &info,
                );
            }
        } else if messages {
            self.talk.draw(
                &gpu.device,
                &gpu.queue,
                gpu.config.format,
                &mut encoder,
                &view,
                field,
            );
        }
        if messages
            && self.services.is_open()
            && let Some(quads) = self
                .talk
                .with_ui(|atlas, font| self.services.quads(atlas, font, &self.party))
                .flatten()
        {
            // The menu takes the screen the field does not use; a one-screen layout lays it
            // over the field so that it stays visible. The Confession is the exception: the DS
            // draws its windows over the field's own lower screen, so it takes the field's
            // region (`Services::draws_over_field`).
            let region = if self.services.draws_over_field() {
                field
            } else {
                screens.overlay_for(mode, swapped).unwrap_or(screens.top)
            };
            self.talk.draw_screens(
                &gpu.device,
                &gpu.queue,
                gpu.config.format,
                &mut encoder,
                &view,
                &[(region, quads)],
            );
        }
        if self.encounter.battle_cover <= 0.0
            && let (Some(fight), Some(scene)) = (&self.combat.fight, &self.encounter.battle)
        {
            fight::draw_ui(
                &mut self.talk,
                fight,
                scene,
                gpu,
                &mut encoder,
                &view,
                &screens,
                self.tick as u32,
            );
        }
        gpu.queue.submit([encoder.finish()]);
        gpu.queue.present(frame);
    }
}

/// The box the scene draws: [`Scene::bounds`] when the models carry one, else the vertices of
/// its drawn instances. The hero's rig model records no box (`HeroRig::build` merges the parts
/// into a model of its own), so the fallback is what the preview page frames.
#[cfg(not(target_arch = "wasm32"))]
fn hero_bounds(scene: &Scene) -> Option<[Vec3; 2]> {
    if let Some(bounds) = scene.bounds() {
        return Some(bounds);
    }
    let mut out: Option<[Vec3; 2]> = None;
    for instance in scene.instances.iter().filter(|instance| instance.drawn()) {
        let Some(model) = scene.models.get(instance.model) else {
            continue;
        };
        for vertex in &model.vertices {
            let point = instance
                .world
                .transform_point3(Vec3::from_array(vertex.position));
            out = Some(out.map_or([point, point], |[lo, hi]| [lo.min(point), hi.max(point)]));
        }
    }
    out
}

/// Frames the creation preview's hero: the scene's own box, seen front-on (the rig faces +z;
/// the camera looks down -z from +z), filling about three quarters of the frame's height.
///
/// The original moves two 3D view objects to the constant vectors `(0, 0xf800, 0x42ccc)` and
/// `(0, 0xf800, 0)` over `0x1e000` ticks (`ov_009::02187b34` case 0, the pointers at
/// `0x02188390` and `0x02188394`); whether those are an eye and a target, and in which units,
/// is **[unknown]**, so the port frames the model it draws instead of copying numbers it
/// cannot interpret.
#[cfg(not(target_arch = "wasm32"))]
fn frame_hero(scene: &Scene) -> Camera {
    let mut camera = Camera::default();
    let Some([lo, hi]) = hero_bounds(scene) else {
        return camera;
    };
    let height = (hi.y - lo.y).max(0.1);
    camera.target = (lo + hi) * 0.5;
    camera.pitch = 0.0;
    camera.yaw = 0.0;
    // The visible height at `distance` is `2 × distance × tan(fovy / 2)`.
    camera.distance = height / (0.75 * 2.0 * (camera.fovy * 0.5).tan());
    camera.far = camera.far.max(camera.distance + height * 4.0);
    camera
}

/// The palette operation the winged form gives the hero's models (`WINGED_TINT`, added), or
/// `None` outside the form: the same as native 238 (`TexelOp` mode 0).
pub(crate) fn winged_tint(winged: bool) -> Option<TexelTint> {
    winged
        .then(|| TexelOp::new(0, WINGED_TINT))
        .flatten()
        .map(|op| TexelTint {
            mul: op.mul(),
            add: op.add(),
        })
}

/// Gives the hero's drawn model `wanted` (`ov_017::0218fcf8`), when it does not carry it yet.
/// Rebuilding the hero (equipment) drops the tint and this restores it.
pub(crate) fn tint_hero_model(
    runtime: &mut AnimatedScene,
    instance: usize,
    wanted: Option<TexelTint>,
) {
    let Some(model) = runtime.scene.instances.get(instance).map(|i| i.model) else {
        return;
    };
    let drawn = runtime.scene.models[model]
        .materials
        .first()
        .and_then(|m| m.light.texel_tint);
    if drawn != wanted {
        runtime.tint_hero(wanted);
    }
}

/// The wings and the halo of the hero's winged form in the field: the two character archives
/// the task `0x32` loads (`ov_017::021bdc34`, the files at `0x021be080` and `0x021be084`:
/// `chara_sub/s023n2.chr`, `+0x4334` of `GameResources`, and `chara_sub/s069.chr`, `+0x4338`;
/// native 809, `ov_001::02162174`, shows and hides them by those two fields). The field's draw
/// of party member 0 (`ov_017::0218eafc`) places the wings on his bone slot 2 (`chest`,
/// `func_02053e10` names slot 0 `head`, 1 `waist`, 2 `chest`) and the halo on slot 0, then draws
/// each with its own object, after the equipment (halo) and the party's children (wings). Their
/// motion is `stand`, set once when the form is entered (`021bdc34`, `MaybeSetRegularAnimation`
/// with `0x021be094`); no gait changes it (`0218e674` only advances the wings' effects).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WingedForm {
    /// Scene instance of the wings.
    pub(crate) wings: usize,
    /// Scene instance of the halo.
    pub(crate) halo: usize,
}

/// Scene model names the form's two models carry, which is how [`WingedForm::find`] knows a
/// scene already has them.
const WINGS_MODEL: &str = "winged form: wings";
const HALO_MODEL: &str = "winged form: halo";

impl WingedForm {
    /// The form's instances in `scene`, when it has been added.
    pub(crate) fn find(scene: &AnimatedScene) -> Option<Self> {
        let mut wings = None;
        let mut halo = None;
        for (index, instance) in scene.scene.instances.iter().enumerate() {
            match scene.scene.models[instance.model].name.as_str() {
                WINGS_MODEL => wings = Some(index),
                HALO_MODEL => halo = Some(index),
                _ => {}
            }
        }
        Some(Self {
            wings: wings?,
            halo: halo?,
        })
    }

    /// Adds the two models to `scene`, hidden, playing their `stand` motion. New geometry: the
    /// renderer must be built from the scene again.
    fn add(scene: &mut AnimatedScene, rom: &[u8]) -> anyhow::Result<Self> {
        use anyhow::Context;
        let image = nds_rom::Rom::parse(rom).context("parsing the ROM")?;
        let mut add = |path: &str, name: &str| -> anyhow::Result<usize> {
            let chr = dq9_formats::map::rom_file(&image, path)
                .with_context(|| format!("{path} is not in the ROM"))?;
            let actor = scene.add_actor(chr, &[]).with_context(|| path.to_owned())?;
            let instance = scene
                .actor_instance(actor)
                .with_context(|| format!("{path} has no polygons"))?;
            scene.play_default_motion(actor);
            let model = scene.scene.instances[instance].model;
            scene.scene.models[model].name = name.to_owned();
            Ok(instance)
        };
        let wings = add("data/chara_sub/s023n2.chr", WINGS_MODEL)?;
        let halo = add("data/chara_sub/s069.chr", HALO_MODEL)?;
        Ok(Self { wings, halo })
    }

    /// Hangs the wings and the halo on the hero's `chest` and `head` bones for his world pose
    /// `pose` (position, object angle), or hides them without one. The matrix is the hero's
    /// world times the bone's, the model's own transform being the identity: how the scripts
    /// hang a model on a bone (`Event::AttachBone`; the scripts reset the scale of the models
    /// they attach to 1 **[hypothesis]**: the drawing code of the field is not read that far).
    fn place(
        &self,
        scene: &mut AnimatedScene,
        pose: Option<(Vec3, f32)>,
        wings_tint: Option<TexelTint>,
    ) -> anyhow::Result<()> {
        let hidden = glam::Mat4::from_scale(Vec3::ZERO);
        let hang = |scene: &AnimatedScene, bone: &str| -> anyhow::Result<glam::Mat4> {
            let Some((position, angle)) = pose else {
                return Ok(hidden);
            };
            Ok(match scene.hero_bone(bone)? {
                Some(bone) => scene.hero_world(position, angle) * bone,
                None => hidden,
            })
        };
        let wings = hang(scene, "chest")?;
        let halo = hang(scene, "head")?;
        scene.scene.instances[self.wings].world = wings;
        scene.scene.instances[self.halo].world = halo;
        let model = scene.scene.instances[self.wings].model;
        for material in &mut scene.scene.models[model].materials {
            material.light.texel_tint = wings_tint;
        }
        Ok(())
    }
}

/// Brings the hero's wings and halo up to date in `scene`: while `winged` they hang on the
/// hero's bones (`pose`: his position and object angle, `None` when he is hidden), added first
/// if the scene has none (`rom` is where they come from); otherwise they are hidden. The wings
/// carry the form's palette operation like the hero's models (`0218fd34` includes slot `0xff`,
/// the wings, in the models it recolours; the halo is not in that list). Returns whether the
/// scene gained geometry, in which case the renderer must be rebuilt.
///
/// # Errors
/// A character archive missing or malformed; nothing is shown then.
pub(crate) fn show_winged_form(
    scene: &mut AnimatedScene,
    winged: bool,
    pose: Option<(Vec3, f32)>,
    rom: Option<&[u8]>,
) -> anyhow::Result<bool> {
    let (form, added) = match WingedForm::find(scene) {
        Some(form) => (form, false),
        None if winged => {
            let Some(rom) = rom else {
                return Ok(false);
            };
            (WingedForm::add(scene, rom)?, true)
        }
        None => return Ok(false),
    };
    let pose = pose.filter(|_| winged);
    form.place(scene, pose, winged_tint(pose.is_some()))?;
    Ok(added)
}

/// The hero's drawn look in the field, through the application (real-ROM regression).
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::app::Options;

    /// The map screen's draw mode per map kind, through the app's own frame step: the field plan
    /// (kind 0, mode 3) rests centred and then pans vertically with the leader, the kind-7 plan
    /// (mode 1) never moves, and the village (mode 0) starts anchored on the leader.
    #[test]
    fn the_map_screen_carries_the_original_area_tab() {
        let Some(rom) = testrom::load() else { return };
        // Stornway's church (map 109, `C01M09`): the capture's plate, 56 wide from x = 200, with
        // the name `Stornway` in it, and the frame draws it before the strips and dots.
        let mut data = {
            let content = load_map_screen(rom, "C01M09", 109).unwrap();
            let view = View::new(Mode::of_kind(2), &content, (0.0, 0.0));
            MapScreenData {
                id: 109,
                content,
                view,
            }
        };
        let tab = data.content.tab.expect("Stornway's church has a tab");
        assert_eq!(tab.place.dst, [200, 0, 56, 16]);
        assert_eq!(tab.place.label, (209, 3));
        let frame = map_frame(&mut data, &[(0.0, 0.0)], (0.0, 0.0));
        assert_eq!(
            (frame.sprites[0].src, frame.sprites[0].dst),
            (tab.src, [200.0, 0.0, 56.0, 16.0])
        );
        // The plate and name are `map_screen`'s own composition for that map and name.
        let parsed = nds_rom::Rom::parse(rom).unwrap();
        let pack = parsed.file_by_path(map_screen::tab::PACK).unwrap();
        let by_hand = {
            let archive =
                Gpc2::parse(parsed.file_by_path(map_screen::tab::NAMES_ARCHIVE).unwrap()).unwrap();
            let bytes = archive
                .member(archive.find("mapname_en.bin").unwrap())
                .unwrap();
            let names = Table::parse(&bytes).unwrap();
            let font = Font::parse(
                parsed.file_by_path("data/pack_lv5/fi_s7.bin").unwrap(),
                parsed.file_by_path("data/pack_lv5/fd_s7.bin").unwrap(),
                FontId::Small,
            )
            .unwrap();
            load_plain(rom, "C01M09").with_area_tab(
                &map_screen::Tab::parse(pack).unwrap(),
                &names,
                &font,
                109,
            )
        };
        assert_eq!(data.content, by_hand);
        // No tab where the original draws none: the world map's id.
        assert!(load_map_screen(rom, "O00", 10000).unwrap().tab.is_none());
    }

    /// The app's map screen draws the pack's own dot (#66): `obj_mm.pac`'s cell 5 art, through
    /// the app's loader, with the stand-in colours it had under the loose cells.
    #[test]
    fn the_map_screen_draws_the_packs_dot_cell() {
        let Some(rom) = testrom::load() else { return };
        let content = load_map_screen(rom, "M01", 1100).unwrap();
        let parsed = nds_rom::Rom::parse(rom).unwrap();
        let pack = parsed.file_by_path(map_screen::tab::PACK).unwrap();
        let set = dq9_formats::minimap::SpriteSet::parse(pack).unwrap();
        let art = set
            .dot_indices()
            .expect("the pack's cell 5 is one 8x8 part");
        let mask: Vec<bool> = art.iter().map(|&index| index != 0).collect();
        let dot = |slot: usize| {
            let [x, y, w, h] = map_screen::dot_src(&content, slot);
            let mut pixels = Vec::with_capacity((w * h) as usize);
            for py in y..y + h {
                for px in x..x + w {
                    let at = ((py * content.sprites.width + px) * 4) as usize;
                    let mut rgba = [0u8; 4];
                    rgba.copy_from_slice(&content.sprites.rgba[at..at + 4]);
                    pixels.push(rgba);
                }
            }
            pixels
        };
        for slot in 0..map_screen::MEMBERS {
            assert_eq!(
                dot(slot).iter().map(|p| p[3] != 0).collect::<Vec<_>>(),
                mask,
                "slot {slot} is the pack's cell 5"
            );
        }
        // One colour per slot: the stand-in, not the pack's stored banks (blue, blue, blue,
        // black at the fill index, `docs/re/minimap.md` § 5.1).
        let first = dot(0);
        for slot in 1..map_screen::MEMBERS {
            assert_ne!(dot(slot), first, "slot {slot}");
        }
    }

    fn load_plain(rom: &[u8], code: &str) -> Content {
        let parsed = nds_rom::Rom::parse(rom).unwrap();
        let file = |path: &str| parsed.file_by_path(path).unwrap();
        map_screen::content(
            file(map_screen::ARCHIVE),
            file(map_screen::SPRITE_CELLS),
            file(map_screen::SPRITE_CHARS),
            file(map_screen::SPRITE_PALETTE),
            file(map_screen::tab::PACK),
            code,
        )
        .unwrap()
    }

    #[test]
    fn the_draw_modes_move_the_map_screen_as_the_original_does() {
        let Some(rom) = testrom::load() else { return };
        let data = |code: &str, id: u16, kind: u8, leader: (f32, f32)| {
            let content = load_map_screen(rom, code, id).unwrap();
            let view = View::new(Mode::of_kind(kind), &content, leader);
            MapScreenData {
                id: 0,
                content,
                view,
            }
        };
        // F01, kind 0: z 10 is inside the dead zone, so the picture rests 16 pixels above the
        // screen; at z 100 the pan follows and the picture moves up by 70 more.
        let mut field = data("F01", 20101, 0, (0.0, 10.0));
        let rest = map_frame(&mut field, &[(0.0, 10.0)], (0.0, 10.0));
        assert_eq!(rest.picture_offset, (0.0, -16.0));
        let mut moved = rest.clone();
        for _ in 0..3 {
            moved = map_frame(&mut field, &[(0.0, 100.0)], (0.0, 100.0));
        }
        assert_eq!(moved.picture_offset, (0.0, -86.0));
        assert_ne!(moved.picture_offset, rest.picture_offset);
        // The leader's dot is the frame's last sprite (the area tab, when there is one, is first).
        assert_eq!(moved.sprites.last().unwrap().dst[1] + 4.0, 126.0);
        // O00, kind 7: the picture stays at the top-left wherever the leader goes.
        let mut fixed = data("O00", 10000, 7, (0.0, 0.0));
        for leader in [(0.0, 0.0), (40.0, 40.0)] {
            let frame = map_frame(&mut fixed, &[leader], leader);
            assert_eq!(frame.picture_offset, (0.0, 0.0));
        }
        // M01, kind 2: the first frame puts the leader's pixel on the anchor.
        let leader = (-7.16, 16.31);
        let mut village = data("M01", 1100, 2, leader);
        let frame = map_frame(&mut village, &[leader], leader);
        assert_eq!(frame.picture_offset, (7.0, -52.0));
    }

    fn app_at(map: &str, story: (u8, u8, u8)) -> Option<App> {
        let rom = testrom::load()?;
        let options = Options {
            map: Some(map.into()),
            save: None,
            time: None,
            clock: None,
            layout: Layout::default(),
            mute: true,
            record_sound: false,
            trace_inputs: false,
            event: None,
            story: dq9_formats::cast::Story {
                chapter: story.0,
                step: story.1,
                substep: story.2,
                daytime: true,
                ..Default::default()
            },
            story_override: [None; 3],
            new_game: false,
            battle: None,
            play: Default::default(),
        };
        Some(App::new_headless(options, Some(rom.to_vec())))
    }

    /// The palette operation on the hero's drawn model, as the renderer would upload it.
    fn drawn_tint(app: &App) -> Option<TexelTint> {
        let runtime = app.runtime.as_ref().expect("a map is loaded");
        let instance = app.hero_instance.expect("a hero instance");
        let model = runtime.scene.instances[instance].model;
        runtime.scene.models[model]
            .materials
            .iter()
            .map(|m| m.light.texel_tint)
            .reduce(|a, b| if a == b { a } else { None })
            .flatten()
    }

    /// Arriving at Angel Falls in 1.2.1 the hero is drawn in his winged form (the palette
    /// colour `(8, 6, 16)` added, `ov_017::021bdb78`); the same map before the stage (1.1) and
    /// after it (1.4) draws his own colours, and the Observatory never does.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_hero_arrives_at_angel_falls_winged_and_is_normal_before_and_after() {
        let winged = TexelTint {
            mul: [1.0; 3],
            add: [8.0 / 31.0, 6.0 / 31.0, 16.0 / 31.0],
        };
        let Some(mut app) = app_at("M01", (1, 2, 1)) else {
            eprintln!("skipping: DQ9_ROM missing");
            return;
        };
        assert_eq!(app.current.as_ref().map(|c| c.0.id), Some(1100));
        assert_eq!(
            drawn_tint(&app),
            None,
            "nothing is drawn before the first frame"
        );
        // The frame loop calls this before every upload; an event running leaves it alone.
        app.sync_winged();
        assert!(!app.events.is_active(), "no event is playing yet");
        assert_eq!(drawn_tint(&app), Some(winged), "1.2.1 arrival at 1100");
        for (step, expected) in [(3, Some(winged)), (4, None), (1, None)] {
            app.state.tracks[app.state.track].step = step;
            app.sync_winged();
            assert_eq!(drawn_tint(&app), expected, "step {step} at 1100");
        }
    }

    /// The wings and the halo the hero wears in the field, as the renderer would place them: the
    /// world matrix of each when it is drawn (`None` when the scene has none or hides it).
    fn worn(app: &App) -> Option<[glam::Mat4; 2]> {
        let runtime = app.runtime.as_ref()?;
        let form = WingedForm::find(runtime)?;
        let world = |i: usize| {
            let m = runtime.scene.instances[i].world;
            (m.determinant().abs() > 1e-6).then_some(m)
        };
        Some([world(form.wings)?, world(form.halo)?])
    }

    /// The Celestrian form draws wings and a halo on the hero: hung on his chest and head bones
    /// (`ov_017::0218eafc`), at 1.2 and 1.3 in Angel Falls, with the wings recoloured like him
    /// (`0218fd34` includes slot `0xff`); not at 1.1 or 1.4, and an event's script owns them.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_winged_hero_wears_wings_and_a_halo_only_in_his_form() {
        let Some(mut app) = app_at("M01", (1, 2, 1)) else {
            eprintln!("skipping: DQ9_ROM missing");
            return;
        };
        assert!(
            worn(&app).is_none(),
            "nothing is drawn before the first frame"
        );
        app.sync_winged();
        let hero = app.hero.expect("a hero").position();
        let [wings, halo] = worn(&app).expect("wings and halo at 1.2.1");
        // On the hero: the wings on his back, the halo above the head (a character is ~21 rig
        // units tall, scaled by `hero_scale`).
        let scale = app.runtime.as_ref().unwrap().hero_scale().y;
        let near = |m: glam::Mat4, at: Vec3| m.w_axis.truncate().distance(at) < 0.5;
        assert!(
            near(wings, hero + Vec3::Y * 11.0 * scale),
            "wings {wings:?}"
        );
        assert!(near(halo, hero + Vec3::Y * 19.0 * scale), "halo {halo:?}");
        let runtime = app.runtime.as_ref().unwrap();
        let form = WingedForm::find(runtime).expect("the form");
        let model = runtime.scene.instances[form.wings].model;
        assert!(
            runtime.scene.models[model]
                .materials
                .iter()
                .all(|m| m.light.texel_tint == winged_tint(true)),
            "wings carry the form's palette operation"
        );
        // The same frame again adds nothing.
        let count = runtime.scene.instances.len();
        app.sync_winged();
        assert_eq!(app.runtime.as_ref().unwrap().scene.instances.len(), count);
        for (step, shown) in [(3, true), (4, false), (1, false), (2, true)] {
            app.state.tracks[app.state.track].step = step;
            app.sync_winged();
            assert_eq!(worn(&app).is_some(), shown, "step {step} at 1100");
        }
    }

    /// A scene entered outside the form never gets the wings: nothing is loaded for it.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_hero_outside_the_form_has_no_wings_in_the_scene() {
        for story in [(1, 1, 1), (1, 4, 1)] {
            let Some(mut app) = app_at("M01", story) else {
                eprintln!("skipping: DQ9_ROM missing");
                return;
            };
            app.sync_winged();
            let runtime = app.runtime.as_ref().unwrap();
            assert!(WingedForm::find(runtime).is_none(), "story {story:?}");
        }
    }
}

/// Reads the files the field's map screen loads and decodes it for `code` (a map code such as
/// `M01` or a room such as `M01M01`, `docs/re/minimap.md`) and map `id`, whose area name goes in
/// the tab (`mapname_en.bin`, typeset in the small font; `docs/re/minimap.md` § 3.2).
fn load_map_screen(rom: &[u8], code: &str, id: u16) -> Result<Content, String> {
    fn file<'a>(rom: &'a nds_rom::Rom<'a>, path: &str) -> Result<&'a [u8], String> {
        rom.file_by_path(path).map_err(|e| format!("{path}: {e}"))
    }
    let parsed = nds_rom::Rom::parse(rom).map_err(|e| format!("ROM: {e}"))?;
    // The pack holds the dot the original draws (cell 5) and the area tab's cells: one read.
    let pack = file(&parsed, map_screen::tab::PACK)?;
    let content = map_screen::content(
        file(&parsed, map_screen::ARCHIVE)?,
        file(&parsed, map_screen::SPRITE_CELLS)?,
        file(&parsed, map_screen::SPRITE_CHARS)?,
        file(&parsed, map_screen::SPRITE_PALETTE)?,
        pack,
        code,
    )
    .map_err(|e| e.to_string())?;
    let tab = map_screen::Tab::parse(pack).map_err(|e| e.to_string())?;
    let names = Gpc2::parse(file(&parsed, map_screen::tab::NAMES_ARCHIVE)?)
        .map_err(|e| format!("{}: {e}", map_screen::tab::NAMES_ARCHIVE))?;
    let entry = names
        .find("mapname_en.bin")
        .ok_or("mapname_en.bin is missing")?;
    let names = names
        .member(entry)
        .map_err(|e| format!("mapname_en.bin: {e}"))?;
    let names = Table::parse(&names).map_err(|e| format!("mapname_en.bin: {e}"))?;
    // `Font_MeasureString(.., 0)`: font 0 is the small `s7`.
    let small = FontId::Small.name();
    let font = Font::parse(
        file(&parsed, &format!("data/pack_lv5/fi_{small}.bin"))?,
        file(&parsed, &format!("data/pack_lv5/fd_{small}.bin"))?,
        FontId::Small,
    )
    .map_err(|e| format!("the small font: {e}"))?;
    Ok(content.with_area_tab(&tab, &names, &font, id))
}

/// One field frame of the map screen: the view (`map_screen::View`: mode 0's scroll, mode 1's
/// fixed picture or mode 3's vertical pan, `0x02021578`) follows the leader `at`, then the frame
/// of the party at `positions` is built from it.
fn map_frame(
    data: &mut MapScreenData,
    positions: &[(f32, f32)],
    at: (f32, f32),
) -> map_screen::Frame {
    data.view.step(&data.content, at);
    data.view.frame(&data.content, positions)
}

/// Draws the original's map screen into `region`: the picture, the party strips and dots
/// (`dq9_render::map_screen`), then the area tab and the names from the game's font. Returns
/// whether anything was drawn; `false` leaves the placeholder (`prepare_map_screen` said why).
#[allow(clippy::too_many_arguments)]
fn draw_map_screen(
    screen: Option<&MapScreen>,
    layers: Option<&Layers>,
    data: Option<&mut MapScreenData>,
    party: &Party,
    hero: Option<&Hero>,
    talk: &mut Talk,
    gpu: &Gpu,
    encoder: &mut wgpu::CommandEncoder,
    target: &wgpu::TextureView,
    region: Viewport,
) -> bool {
    let (Some(screen), Some(layers), Some(data)) = (screen, layers, data) else {
        return false;
    };
    // The leader's dot is the hero's, then each companion's own field position
    // (`dq9_core::party::PartyField`, `0x020391ac`); a party of one keeps the hero's alone.
    let at = hero.map_or((0.0, 0.0), |hero| {
        let position = hero.position();
        (position.x, position.z)
    });
    let members = party.members.len().min(map_screen::MEMBERS);
    let mut positions = vec![at];
    positions.extend(party.field.positions());
    positions.truncate(members);
    let frame = map_frame(data, &positions, at);
    screen.draw(&gpu.device, encoder, target, region, layers, &frame);
    let names: Vec<&[u8]> = party
        .members
        .iter()
        .take(map_screen::MEMBERS)
        .map(|member| member.name())
        .collect();
    let strip = data.content.strip;
    if let Some(quads) = talk.with_ui(|atlas, font| map_text(atlas, font, &names, strip))
        && !quads.is_empty()
    {
        talk.draw_screens(
            &gpu.device,
            &gpu.queue,
            gpu.config.format,
            encoder,
            target,
            &[(region, quads)],
        );
    }
    true
}

/// The map screen's party names, centred in their strips (the area tab, name included, is
/// `Content::with_area_tab`'s, drawn with the sprites).
fn map_text(atlas: &Atlas, font: &Font<'_>, names: &[&[u8]], strip: (u32, u32)) -> Vec<Quad> {
    let mut out = Vec::new();
    for (slot, name) in names.iter().take(map_screen::MEMBERS).enumerate() {
        let glyphs = name_glyphs(font, name);
        if glyphs.is_empty() {
            continue;
        }
        let width = atlas.line_width(&glyphs);
        let sx = (slot as u32 * map_screen::STRIP_PITCH) as i32 + (strip.0 as i32 - width) / 2;
        let sy = map_screen::STRIP_Y as i32 + (strip.1 as i32 - atlas.font_height() as i32) / 2;
        atlas.text(&glyphs, sx, sy, [1.0; 4], &mut out);
    }
    out
}

/// Places a character record's name, which is a list of glyph indices, not text
/// (`dq9_core::party::Character::name`): `(glyph, x)` as [`Atlas::text`] takes them.
fn name_glyphs(font: &dq9_formats::font::Font<'_>, name: &[u8]) -> Vec<(u8, i32)> {
    let mut out = Vec::new();
    let (mut x, mut previous) = (0i32, u8::MAX);
    for &glyph in name {
        let Some(entry) = font.glyphs.get(usize::from(glyph)) else {
            continue;
        };
        x += i32::from(font.kerning(previous, glyph));
        out.push((glyph, x));
        x += i32::from(entry.width) + 1;
        previous = glyph;
    }
    out
}
