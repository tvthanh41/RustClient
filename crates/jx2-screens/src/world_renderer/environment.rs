use super::vfx_math::*;
use super::*;

const WEATHER_ENTITY_ID_BASE: u64 = 4 << 40;
pub(super) const WEATHER_TEX_KEY: u32 = 0x7E00_0100;
pub(super) const WEATHER_SNOW_TEX_KEY: u32 = 0x7E00_0101;

impl WorldGpuRenderer {
    pub(super) fn frame_environment(
        &mut self,
        inputs: &WorldRenderInputs<'_>,
        now_ms: u32,
    ) -> (Option<[f32; 4]>, Option<WeatherConfig>) {
        let weather_cfg = inputs
            .render_frame
            .and_then(|frame| self.resolve_weather_config(inputs.vfs, frame.weather));
        let hour_of_day = match self.server_frame {
            Some(frame) => TimeAmbientTable::hour_of_day_from_server_frame(frame),
            None => resolve_world_hour_of_day(inputs.sim.world.current_tick),
        };
        let time_ambient = self.get_or_load_time_ambient(inputs.vfs);
        let mut ambient = inputs
            .region_grid
            .map(|grid| time_ambient.sample_ambient_color(hour_of_day, grid.wor()));
        if let Some(ref cfg) = weather_cfg {
            let flash = weather_lightning_flash_boost(cfg, now_ms);
            if flash > 0.0 {
                if let Some(rgba) = ambient.as_mut() {
                    rgba[0] = (rgba[0] + flash).min(1.0);
                    rgba[1] = (rgba[1] + flash).min(1.0);
                    rgba[2] = (rgba[2] + flash).min(1.0);
                }
            }
        }
        self.last_ambient_rgba = ambient;
        (ambient, weather_cfg)
    }

    pub(super) fn entity_uniforms(
        &mut self,
        ctx: &GraphicsContext,
        inputs: &WorldRenderInputs<'_>,
        ambient: Option<[f32; 4]>,
    ) -> SkinnedSceneUniforms {
        // Gate existing 3D mesh PointLights on config + runtime toggle (U-VFX-2).
        // See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.7.
        let point_lights = if ctx.config.dynamic_light && self.light_switch {
            gather_missile_point_lights(&inputs.sim.world)
        } else {
            Vec::new()
        };
        self.last_point_light_count = point_lights.len();
        self.entity_pipeline
            .set_point_lights(ctx.queue(), &point_lights);

        let (ambient_color, diffuse_color) = super::world_entity_lighting(ambient);
        SkinnedSceneUniforms {
            view_proj: inputs
                .camera
                .build_isometric_view_proj(ISOMETRIC_DEPTH_RANGE),
            light_dir: [-0.35, 0.45, -0.82, 0.0],
            ambient_color,
            diffuse_color,
        }
    }

    fn get_or_load_time_ambient(
        &mut self,
        vfs: Option<&Arc<VirtualFileSystem>>,
    ) -> TimeAmbientTable {
        if let Some(cached) = self.time_ambient {
            return cached;
        }
        let Some(vfs) = vfs else {
            return TimeAmbientTable::default();
        };
        let table = vfs
            .read(r"\config.ini")
            .or_else(|_| vfs.read("config.ini"))
            .map(|bytes| TimeAmbientTable::from_ini_bytes(&bytes))
            .unwrap_or_default();
        self.time_ambient = Some(table);
        table
    }

    fn resolve_weather_config(
        &mut self,
        vfs: Option<&Arc<VirtualFileSystem>>,
        weather_id: u8,
    ) -> Option<WeatherConfig> {
        if weather_id == 0xff {
            return None;
        }
        if self.weather_table.is_none() {
            if let Some(vfs) = vfs {
                if let Ok(bytes) = read_vfs_gbk(vfs, WEATHER_INI_PATH) {
                    self.weather_table = Some(WeatherTable::parse_ini(&bytes));
                }
            }
        }
        let cfg = self.weather_table.as_ref()?.get(weather_id)?.clone();
        (cfg.particle_num > 0).then_some(cfg)
    }

    pub(super) fn append_weather_particles(
        &mut self,
        ctx: &GraphicsContext,
        camera: &IsometricCamera,
        cfg: &WeatherConfig,
        now_ms: u32,
        vfx_scene: &mut SceneQueue,
    ) {
        let vp_w = camera.viewport_width.max(1) as f32;
        let vp_h = camera.viewport_height.max(1) as f32;
        let count = cfg.particle_num.min(256);
        let t_sec = now_ms as f32 * 0.001;

        match cfg.kind {
            WeatherKind::None => {}
            WeatherKind::Rain => {
                if !self.weather_tex_uploaded || self.tex_cache.get_view(WEATHER_TEX_KEY).is_none()
                {
                    let rgba = [255u8; 2 * 8 * 4];
                    self.tex_cache.upload_rgba8(
                        ctx.device(),
                        ctx.queue(),
                        WEATHER_TEX_KEY,
                        2,
                        8,
                        &rgba,
                    );
                    self.weather_tex_uploaded = true;
                }
                let down_speed = cfg.down_speed.abs().max(40.0);
                let wind_speed = cfg.wind_speed;
                let streak_h = (6.0 * cfg.len_rate.clamp(0.5, 4.0)).max(3.0);
                let streak_w = 2.0;
                let life_min = cfg.life_time_min.max(100.0) * 0.001;
                let life_max = cfg.life_time_max.max(cfg.life_time_min.max(100.0)) * 0.001;

                for i in 0..count {
                    let seed = i.wrapping_mul(2654435761);
                    let seed2 = seed.rotate_left(13).wrapping_mul(2246822519);
                    let x0 = (seed & 0xffff) as f32 / 65535.0 * vp_w;
                    let y0 = ((seed >> 16) & 0xffff) as f32 / 65535.0 * vp_h;
                    let u_life = (seed2 & 0xffff) as f32 / 65535.0;
                    let u_phase = ((seed2 >> 16) & 0xffff) as f32 / 65535.0;
                    let life_sec = (life_min + (life_max - life_min) * u_life).max(0.1);
                    let phase = u_phase * life_sec;
                    let age = (t_sec + phase).rem_euclid(life_sec);
                    let sx = (x0 + wind_speed * age).rem_euclid(vp_w);
                    let sy = (y0 + down_speed * age).rem_euclid(vp_h);
                    push_centered_sprite_quad(
                        vfx_scene,
                        SceneLayer::SkyOverlay,
                        f64::from(i),
                        WEATHER_ENTITY_ID_BASE | u64::from(i),
                        sx,
                        sy,
                        streak_w,
                        streak_h,
                        [0.82, 0.90, 1.0, 0.55],
                        WEATHER_TEX_KEY,
                        BlendMode::AlphaBlend,
                        false,
                        0.0,
                    );
                }
            }
            WeatherKind::Snow => {
                if !self.weather_snow_tex_uploaded
                    || self.tex_cache.get_view(WEATHER_SNOW_TEX_KEY).is_none()
                {
                    let mut rgba = [0u8; 4 * 4 * 4];
                    for y in 0..4usize {
                        for x in 0..4usize {
                            let corner = (x == 0 || x == 3) && (y == 0 || y == 3);
                            let alpha = if corner { 96 } else { 255 };
                            let idx = (y * 4 + x) * 4;
                            rgba[idx..idx + 4].copy_from_slice(&[255, 255, 255, alpha]);
                        }
                    }
                    self.tex_cache.upload_rgba8(
                        ctx.device(),
                        ctx.queue(),
                        WEATHER_SNOW_TEX_KEY,
                        4,
                        4,
                        &rgba,
                    );
                    self.weather_snow_tex_uploaded = true;
                }
                let down_speed = cfg.down_speed.abs().clamp(15.0, 180.0);
                let wind_speed = cfg.wind_speed;
                let life_sec = (cfg.life_time_min.max(200.0) * 0.001).max(0.2);

                for i in 0..count {
                    let seed = i.wrapping_mul(2654435761);
                    let seed2 = seed.rotate_left(13).wrapping_mul(2246822519);
                    let x0 = (seed & 0xffff) as f32 / 65535.0 * vp_w;
                    let y0 = ((seed >> 16) & 0xffff) as f32 / 65535.0 * vp_h;
                    let u_phase = ((seed2 >> 16) & 0xffff) as f32 / 65535.0;
                    let phase = u_phase * life_sec;
                    let age = (t_sec + phase).rem_euclid(life_sec);
                    let sx = (x0 + wind_speed * age + (age * 2.0 + i as f32).sin() * 8.0)
                        .rem_euclid(vp_w);
                    let sy = (y0 + down_speed * age).rem_euclid(vp_h);
                    push_centered_sprite_quad(
                        vfx_scene,
                        SceneLayer::SkyOverlay,
                        f64::from(i),
                        WEATHER_ENTITY_ID_BASE | u64::from(i),
                        sx,
                        sy,
                        4.0,
                        4.0,
                        [0.96, 0.98, 1.0, 0.85],
                        WEATHER_SNOW_TEX_KEY,
                        BlendMode::AlphaBlend,
                        false,
                        0.0,
                    );
                }
            }
        }
    }
}

/// Returns an additive ambient brightness boost `[0.0..=0.45]` during a `KWeatherRain` lightning flash.
/// See `docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md` §3.5.
#[must_use]
pub fn weather_lightning_flash_boost(cfg: &WeatherConfig, now_ms: u32) -> f32 {
    if cfg.kind != WeatherKind::Rain || cfg.flare_time <= 0.0 || !cfg.flare_time.is_finite() {
        return 0.0;
    }
    let period_ms = (cfg.flare_time.max(0.5) * 1000.0).round() as u32;
    let phase_ms = now_ms % period_ms.max(1);
    const FLASH_DURATION_MS: u32 = 180;
    if phase_ms < FLASH_DURATION_MS {
        0.45 * (1.0 - (phase_ms as f32 / FLASH_DURATION_MS as f32))
    } else {
        0.0
    }
}

#[inline]
pub fn resolve_world_hour_of_day(current_tick: u64) -> f32 {
    TimeAmbientTable::hour_of_day_from_tick(
        current_tick.wrapping_add(TimeAmbientTable::TICKS_PER_GAME_DAY / 2),
    )
}

fn gather_missile_point_lights(world: &WorldState) -> Vec<GpuPointLight> {
    let mut lights = Vec::new();
    for (_, m) in world.missiles.iter() {
        if m.phase != MissilePhase::Fly {
            continue;
        }
        let Some(res) = world.missile_table.get_res(m.def_id) else {
            continue;
        };
        if res.light_radius <= 0 {
            continue;
        }
        let mps = map_to_mps(&m.spatial);
        let rgb = parse_missile_light_color(&res.light_color_raw);
        lights.push(GpuPointLight {
            pos_radius: [
                mps.x as f32,
                mps.y as f32,
                m.height as f32,
                res.light_radius as f32,
            ],
            color_intensity: [rgb[0], rgb[1], rgb[2], 1.0],
        });
        if lights.len() >= MAX_POINT_LIGHTS {
            break;
        }
    }
    lights
}

pub(super) fn parse_missile_light_color(raw: &[u8]) -> [f32; 3] {
    let text = String::from_utf8_lossy(raw);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return [1.0, 0.9, 0.7];
    }
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        if let Ok(argb) = u32::from_str_radix(hex, 16) {
            return [
                f32::from(((argb >> 16) & 0xff) as u8) / 255.0,
                f32::from(((argb >> 8) & 0xff) as u8) / 255.0,
                f32::from((argb & 0xff) as u8) / 255.0,
            ];
        }
    }
    let parts: Vec<f32> = trimmed
        .split(',')
        .filter_map(|p| p.trim().parse::<u8>().ok())
        .map(|v| f32::from(v) / 255.0)
        .collect();
    if parts.len() >= 3 {
        return [parts[0], parts[1], parts[2]];
    }
    if let Ok(argb) = trimmed.parse::<u32>() {
        if argb != 0 {
            return [
                f32::from(((argb >> 16) & 0xff) as u8) / 255.0,
                f32::from(((argb >> 8) & 0xff) as u8) / 255.0,
                f32::from((argb & 0xff) as u8) / 255.0,
            ];
        }
    }
    [1.0, 0.9, 0.7]
}

/// Returns `(ambient_color, diffuse_color)` matching `represent3.dll 0x1001dcf0` (`light_enable == 0`).
/// See docs/evidence/3d-model-lighting-clamp-and-texture-sharpness.md.
pub(crate) fn world_entity_lighting(ambient: Option<[f32; 4]>) -> ([f32; 4], [f32; 4]) {
    let ambient_color = ambient.map_or([1.0, 1.0, 1.0, 1.0], |a| {
        [
            a[0].clamp(0.0, 1.0),
            a[1].clamp(0.0, 1.0),
            a[2].clamp(0.0, 1.0),
            1.0,
        ]
    });
    (ambient_color, [0.0, 0.0, 0.0, 1.0])
}
