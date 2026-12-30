use super::*;

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicPreviewEntry {
    pub screen_hash: u32,
    pub widget_id: WidgetId,
    pub texture_id: ExternalTextureId,
    pub size: (u32, u32),
    pub state: RolePreviewState,
}

fn build_local_role_preview_target(
    world: &WorldItems,
    cached_role: Option<&BishopRoleEntry>,
) -> RolePreviewTarget {
    let local_key = world.sim.session.sim.world.local_player;
    let local_entity = local_key.and_then(|key| world.sim.session.sim.world.get(key));
    let body_type = if let Some(ent) = local_entity {
        if ent.figure <= 3 {
            ent.figure
        } else if ent.sex == 2 {
            2
        } else {
            0
        }
    } else if let Some(role) = cached_role {
        role.body_type()
    } else {
        0
    };
    let id_u16 = |value: i16| u16::try_from(value).unwrap_or(0);
    let positive_id = |value: i16| u16::try_from(value).ok().filter(|&id| id > 0);
    let (
        head_res_id,
        body_res_id,
        leg_res_id,
        coat_head_res_id,
        coat_body_res_id,
        coat_leg_res_id,
        main_weapon_res_id,
        off_hand_res_id,
        mount_res_id,
        cap_effect_id,
        cloth_effect_id,
        foot_effect_id,
        horse_effect_id,
    ) = if let Some(entity) = local_entity {
        let equipment = &entity.equipment;
        let ids = equipment.ids;
        let weapon = positive_id(ids.weapon);
        let (main, off_hand) = match ids.weapon_hand_mode {
            0 => (weapon, None),
            1 => (None, weapon),
            2 => (weapon, weapon),
            _ => (None, None),
        };
        let (mount, aura) = if equipment.is_riding {
            let aura = local_key
                .and_then(|key| world.sim.session.sim.world.mount_aura(key))
                .and_then(|(_, active, id)| (active && id != 0).then_some(id));
            (positive_id(ids.horse), aura)
        } else {
            (None, None)
        };
        let effect = |range: std::ops::Range<usize>| {
            equipment.extra_slots[range]
                .iter()
                .copied()
                .find(|&id| id != 0)
        };
        (
            id_u16(ids.head),
            id_u16(ids.body),
            id_u16(ids.leg),
            id_u16(ids.coat_head),
            id_u16(ids.coat_body),
            id_u16(ids.coat_leg),
            main,
            off_hand,
            mount,
            effect(0..2),
            effect(2..4),
            effect(4..6),
            aura,
        )
    } else if let Some(role) = cached_role {
        (
            role.head_res_id(),
            role.body_res_id(),
            role.leg_res_id(),
            role.coat_head_res_id(),
            role.coat_body_res_id(),
            role.coat_leg_res_id(),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
    } else {
        (0, 0, 0, 0, 0, 0, None, None, None, None, None, None, None)
    };

    RolePreviewTarget::RoleSelect {
        body_type,
        head_res_id,
        body_res_id,
        leg_res_id,
        coat_head_res_id,
        coat_body_res_id,
        coat_leg_res_id,
        show_coat: world.preview.show_coat,
        main_weapon_res_id,
        off_hand_res_id,
        mount_res_id,
        cap_effect_id,
        cloth_effect_id,
        foot_effect_id,
        horse_effect_id,
    }
}

pub(super) fn active_preview_screen(shell: &DawnUiShell) -> Option<(&OpenScreen, bool)> {
    let blocked = shell.screens().iter().any(|s| {
        s.hash == LEGACY_CONNECT_INFO_HASH
            || ((is_realm_select_hash(s.hash) || is_login_hash(s.hash))
                && !is_screen_root_hidden(s))
    });
    if blocked {
        return None;
    }
    if let Some(screen) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| is_create_role_hash(s.hash) && !is_screen_root_hidden(s))
    {
        return Some((screen, true));
    }
    if let Some(screen) = shell
        .screens()
        .iter()
        .rev()
        .find(|s| is_role_select_hash(s.hash) && !is_screen_root_hidden(s))
    {
        return Some((screen, false));
    }
    None
}

pub(super) fn sync_role_preview_target(shell: &DawnUiShell, login: &mut LoginState) {
    let next_target = match active_preview_screen(shell) {
        Some((_, true)) => Some(RolePreviewTarget::CreateRole {
            body_type: login.role_select.body_type(),
        }),
        Some((_, false)) => {
            login
                .role_select
                .selected_role()
                .map(|role| RolePreviewTarget::RoleSelect {
                    body_type: role.body_type(),
                    head_res_id: role.head_res_id(),
                    body_res_id: role.body_res_id(),
                    leg_res_id: role.leg_res_id(),
                    coat_head_res_id: role.coat_head_res_id(),
                    coat_body_res_id: role.coat_body_res_id(),
                    coat_leg_res_id: role.coat_leg_res_id(),
                    show_coat: true,
                    main_weapon_res_id: None,
                    off_hand_res_id: None,
                    mount_res_id: None,
                    cap_effect_id: None,
                    cloth_effect_id: None,
                    foot_effect_id: None,
                    horse_effect_id: None,
                })
        }
        None => None,
    };
    if login.role_preview.target != next_target {
        login.role_preview.target = next_target;
        login.role_preview.yaw_rad = DEFAULT_PREVIEW_YAW_RAD;
        login.role_preview.anim_time_s = 0.0;
    }
}

/// Legacy `represent3.dll` `0x10027bb1` bottom-anchored foot projection; see docs/evidence/role-select-wire-and-3d-preview.md Addendum 3.
fn compute_role_preview_viewport(screen: &OpenScreen, viewport: (i32, i32)) -> [f32; 4] {
    let vw = viewport.0.max(1) as f32;
    let vh = viewport.1.max(1) as f32;

    let (feet_x, raw_top, model_scale) = if let Some(widget) = screen
        .tree
        .find("ModelPos")
        .and_then(|id| screen.tree.widget(id))
    {
        // Legacy `[ModelPos]` has no `._Parent` and stores screen-space coordinates directly;
        // reparenting top-level sections under `SelRole` (`Top=166`) offsets `absolute.y`.
        // See `docs/evidence/role-select-wire-and-3d-preview.md` §4 & Addendum 3.
        let rect = if widget.props.get_text("._Parent").is_some() {
            widget.absolute
        } else {
            widget.local
        };
        if rect.width > 0 && rect.height > 0 {
            return [
                rect.x as f32,
                rect.y as f32,
                rect.width as f32,
                rect.height as f32,
            ];
        }
        let variant_scale = screen
            .tree
            .position_variant()
            .and_then(|slot| widget.resolution_variant_props(slot))
            .and_then(|props| props.get_text("Scale"))
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0);
        let model_scale = variant_scale.unwrap_or_else(|| {
            let base_scale = widget
                .props
                .get_text("Scale")
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(LEGACY_DEFAULT_MODEL_SCALE);
            base_scale * (vh / LEGACY_BASE_VIEWPORT_H)
        });
        (rect.x as f32, rect.y as f32, model_scale)
    } else {
        (
            LEGACY_DEFAULT_MODEL_POS_X * (vw / LEGACY_BASE_VIEWPORT_W),
            LEGACY_DEFAULT_MODEL_POS_Y * (vh / LEGACY_BASE_VIEWPORT_H),
            LEGACY_DEFAULT_MODEL_SCALE * (vh / LEGACY_BASE_VIEWPORT_H),
        )
    };

    let feet_y = vh - (raw_top - LEGACY_CAMERA_LOOK_AT_Y);
    let box_w = PREVIEW_ORTHO_WORLD_WIDTH * model_scale;
    let box_h = PREVIEW_ORTHO_WORLD_HEIGHT * model_scale;
    [
        feet_x - box_w * 0.5,
        feet_y - box_h * PREVIEW_FEET_FRAC_FROM_TOP,
        box_w,
        box_h,
    ]
}

impl ScreenHost {
    pub(super) fn sync_f3_preview_state(&mut self) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let screen = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH);
        sync_f3_secondary_tab_gating(world, screen);
        let show_coat = world.preview.show_coat;
        let active_tab = world.economy.controller.active_f3_tab();
        let active_pet_display: Option<String> = if active_tab == 2 {
            world
                .sim
                .session
                .pet_summary()
                .active_pet()
                .and_then(|p| {
                    world
                        .sim
                        .session
                        .sim
                        .world
                        .templates
                        .effective_res_type(p.template_id)
                })
                .map(str::to_string)
        } else {
            None
        };

        let mut f3_visible_tab0 = false;
        if let Some(screen) = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH && !is_screen_root_hidden(s))
        {
            if active_tab == 0 {
                if let Some(id) = screen.tree.find("CheckButton") {
                    screen.set_button_checked(id, show_coat);
                }
                if let Some((widget_id, _, _)) = f3_paperdoll_rect(&screen.tree) {
                    screen.set_model_view(
                        widget_id,
                        ModelViewState::new().with_texture(F3_PAPERDOLL_TEXTURE_ID),
                    );
                    f3_visible_tab0 = true;
                }
            }

            if active_tab == 2 {
                if let Some((pet_id, _, _)) = f3_pet_view_rect(&screen.tree) {
                    if let Some(npc_display_type) = active_pet_display {
                        let next_target = RolePreviewTarget::NpcTemplate { npc_display_type };
                        if world.preview.f3_pet_preview.target.as_ref() != Some(&next_target) {
                            let was_inactive = world.preview.f3_pet_preview.target.is_none();
                            world.preview.f3_pet_preview.target = Some(next_target);
                            if was_inactive {
                                world.preview.f3_pet_preview.yaw_rad = DEFAULT_PREVIEW_YAW_RAD;
                                world.preview.f3_pet_preview.anim_time_s = 0.0;
                            }
                        }
                        screen.set_model_view(
                            pet_id,
                            ModelViewState::new().with_texture(F3_PET_VIEW_TEXTURE_ID),
                        );
                    } else {
                        world.preview.f3_pet_preview.target = None;
                        screen.set_model_view(pet_id, ModelViewState::default());
                    }
                } else {
                    world.preview.f3_pet_preview.target = None;
                    if let Some(pet_id) = screen.tree.find("TabPage_2_PetView") {
                        screen.set_model_view(pet_id, ModelViewState::default());
                    }
                }
            } else {
                world.preview.f3_pet_preview.target = None;
                if let Some(pet_id) = screen.tree.find("TabPage_2_PetView") {
                    screen.set_model_view(pet_id, ModelViewState::default());
                }
            }

            if !f3_visible_tab0 {
                world.preview.f3_preview.target = None;
                for name in ["RoleImg", "SelfImage"] {
                    if let Some(id) = screen.tree.find(name) {
                        screen.set_model_view(id, ModelViewState::default());
                    }
                }
            }
        } else {
            world.preview.f3_preview.target = None;
            world.preview.f3_pet_preview.target = None;
            if let Some(screen) = self
                .shell
                .screens_mut()
                .iter_mut()
                .find(|s| s.hash == LEGACY_F3_FRAME_HASH)
            {
                for name in ["RoleImg", "SelfImage", "TabPage_2_PetView"] {
                    if let Some(id) = screen.tree.find(name) {
                        screen.set_model_view(id, ModelViewState::default());
                    }
                }
            }
        }

        if !f3_visible_tab0 {
            return;
        }

        let cached_role = self
            .login
            .as_ref()
            .and_then(|login| login.role_select.selected_role());
        let next_target = build_local_role_preview_target(world, cached_role);
        let was_inactive = world.preview.f3_preview.target.is_none();
        if world.preview.f3_preview.target.as_ref() != Some(&next_target) {
            world.preview.f3_preview.target = Some(next_target);
            if was_inactive {
                world.preview.f3_preview.yaw_rad = DEFAULT_PREVIEW_YAW_RAD;
                world.preview.f3_preview.anim_time_s = 0.0;
            }
        }
    }

    pub(super) fn sync_ib_preview_and_generic_3d_views(&mut self) {
        let Some(world) = self.world.as_mut() else {
            return;
        };
        let cached_role = self
            .login
            .as_ref()
            .and_then(|login| login.role_select.selected_role());

        let ib_screen = self
            .shell
            .screens_mut()
            .iter_mut()
            .find(|s| s.hash == ib_shop::LEGACY_IB_PREVIEW_HASH && !is_screen_root_hidden(s));
        let mut bound_ib = false;
        if let Some(screen) = ib_screen {
            if let Some(preview_id) = screen.tree.find("PreviewView") {
                let rect = screen
                    .tree
                    .widget(preview_id)
                    .map(|w| w.absolute)
                    .unwrap_or_default();
                if screen.tree.is_visible(preview_id) && rect.width > 0 && rect.height > 0 {
                    let mut target = build_local_role_preview_target(world, cached_role);
                    if let (
                        RolePreviewTarget::RoleSelect {
                            head_res_id,
                            body_res_id,
                            leg_res_id,
                            coat_head_res_id,
                            coat_body_res_id,
                            coat_leg_res_id,
                            show_coat,
                            main_weapon_res_id,
                            mount_res_id,
                            ..
                        },
                        Some(ItemKey {
                            genre: 0,
                            detail,
                            particular,
                        }),
                    ) = (&mut target, world.parity.ib_shop.preview_try_on())
                    {
                        if particular > 0 {
                            match detail {
                                103 => *head_res_id = particular,
                                100 => *body_res_id = particular,
                                101 => *leg_res_id = particular,
                                108 => {
                                    *coat_head_res_id = particular;
                                    *show_coat = true;
                                }
                                109 => {
                                    *coat_body_res_id = particular;
                                    *show_coat = true;
                                }
                                110 => {
                                    *coat_leg_res_id = particular;
                                    *show_coat = true;
                                }
                                105 => *mount_res_id = Some(particular),
                                0..=14 => *main_weapon_res_id = Some(particular),
                                _ => {}
                            }
                        }
                    }
                    world.preview.ib_preview.yaw_rad = (DEFAULT_PREVIEW_YAW_RAD
                        - (world.parity.ib_shop.preview_yaw_step() as f32)
                            * DEFAULT_PREVIEW_TURN_STEP_RAD)
                        .rem_euclid(std::f32::consts::TAU);
                    world.preview.ib_preview.action_selected =
                        world.parity.ib_shop.preview_action_selected();
                    if world.preview.ib_preview.target.as_ref() != Some(&target) {
                        world.preview.ib_preview.anim_time_s = 0.0;
                        world.preview.ib_preview.target = Some(target);
                    }
                    screen.set_model_view(
                        preview_id,
                        ModelViewState::new().with_texture(IB_PREVIEW_TEXTURE_ID),
                    );
                    bound_ib = true;
                }
            }
        }
        if !bound_ib {
            world.preview.ib_preview.target = None;
        }

        let prior_anim: HashMap<(u32, WidgetId), f32> = world
            .preview
            .dynamic_views
            .iter()
            .map(|e| ((e.screen_hash, e.widget_id), e.state.anim_time_s))
            .collect();
        let mut next_dynamic_views = Vec::new();
        let mut next_slot: u32 = 0;
        for screen in self
            .shell
            .screens_mut()
            .iter_mut()
            .filter(|s| !is_screen_root_hidden(s))
        {
            let candidates: Vec<(WidgetId, WndClass)> = screen
                .tree
                .arena()
                .iter()
                .filter(|w| {
                    matches!(
                        w.class,
                        WndClass::WndModel | WndClass::WndModelDice | WndClass::WndEffect
                    ) && screen.tree.is_visible(w.id)
                        && w.absolute.width > 0
                        && w.absolute.height > 0
                })
                .map(|w| (w.id, w.class.clone()))
                .collect();
            for (id, class) in candidates {
                let is_dice = matches!(class, WndClass::WndModelDice);
                let Some(rect) = screen.tree.widget(id).map(|w| w.absolute) else {
                    continue;
                };
                match class {
                    WndClass::WndModel | WndClass::WndModelDice => {
                        let Some(spec) = screen.tree.widget(id).and_then(model_view_spec) else {
                            continue;
                        };
                        if let Some(mesh_path) = spec.mesh_file {
                            let clip_name = if is_dice {
                                let roll_idx = screen
                                    .tree
                                    .model_view_state(id)
                                    .and_then(|s| s.roll_ani_index)
                                    .unwrap_or(0);
                                spec.roll_ani
                                    .get(roll_idx)
                                    .cloned()
                                    .or_else(|| spec.default_ani.clone())
                            } else {
                                spec.default_ani.clone()
                            };
                            let tex_id =
                                ExternalTextureId(DYNAMIC_VIEW_TEXTURE_ID_BASE + next_slot);
                            next_slot += 1;
                            let mv_state = screen
                                .tree
                                .model_view_state(id)
                                .cloned()
                                .unwrap_or_else(ModelViewState::new)
                                .with_texture(tex_id);
                            screen.set_model_view(id, mv_state);
                            let mut state = RolePreviewState::new();
                            state.anim_time_s =
                                prior_anim.get(&(screen.hash, id)).copied().unwrap_or(0.0);
                            state.target = Some(RolePreviewTarget::StaticModel {
                                mesh_path,
                                mtl_path: spec.mtl_file.unwrap_or_default(),
                                ani_path: spec.ani_file,
                                clip_name,
                            });
                            next_dynamic_views.push(DynamicPreviewEntry {
                                screen_hash: screen.hash,
                                widget_id: id,
                                texture_id: tex_id,
                                size: (rect.width as u32, rect.height as u32),
                                state,
                            });
                        }
                    }
                    WndClass::WndEffect => {
                        let Some(spec) = screen.tree.widget(id).and_then(effect_view_spec) else {
                            continue;
                        };
                        if let Some(ani_path) = spec.ani_path {
                            let ani_speed_milli =
                                (spec.ani_speed * 1000.0).round().clamp(1.0, 1_000_000.0) as u32;
                            let tex_id =
                                ExternalTextureId(DYNAMIC_VIEW_TEXTURE_ID_BASE + next_slot);
                            next_slot += 1;
                            screen.set_effect_view(id, EffectViewState::new().with_texture(tex_id));
                            let mut state = RolePreviewState::new();
                            state.anim_time_s =
                                prior_anim.get(&(screen.hash, id)).copied().unwrap_or(0.0);
                            state.target = Some(RolePreviewTarget::EffectPreview {
                                ani_path,
                                ani_speed_milli,
                            });
                            next_dynamic_views.push(DynamicPreviewEntry {
                                screen_hash: screen.hash,
                                widget_id: id,
                                texture_id: tex_id,
                                size: (rect.width as u32, rect.height as u32),
                                state,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        world.preview.dynamic_views = next_dynamic_views;
    }

    #[must_use]
    pub fn role_preview_inputs(&self) -> Option<(&RolePreviewState, &VirtualFileSystem, [f32; 4])> {
        if self.world.is_some() {
            return None;
        }
        let login = self.login.as_ref()?;
        let vfs = self.active_world_vfs()?.as_ref();
        let (screen, is_create) = active_preview_screen(&self.shell)?;
        if !is_create && login.role_select.selected_role().is_none() {
            return None;
        }
        login.role_preview.target.as_ref()?;
        let viewport_rect = compute_role_preview_viewport(screen, self.shell.viewport());
        Some((&login.role_preview, vfs, viewport_rect))
    }

    #[must_use]
    pub fn f3_paperdoll_inputs(
        &self,
    ) -> Option<(&RolePreviewState, &VirtualFileSystem, (u32, u32))> {
        let world = self.world.as_ref()?;
        if world.economy.controller.active_f3_tab() != 0 {
            return None;
        }
        let vfs = self.active_world_vfs()?.as_ref();
        let screen = self
            .shell
            .screens()
            .iter()
            .rev()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH && !is_screen_root_hidden(s))?;
        let (_, dst, _) = f3_paperdoll_rect(&screen.tree)?;
        world.preview.f3_preview.target.as_ref()?;
        Some((
            &world.preview.f3_preview,
            vfs,
            (dst.width as u32, dst.height as u32),
        ))
    }

    #[must_use]
    pub fn f3_pet_view_inputs(
        &self,
    ) -> Option<(&RolePreviewState, &VirtualFileSystem, (u32, u32))> {
        let world = self.world.as_ref()?;
        if world.economy.controller.active_f3_tab() != 2 {
            return None;
        }
        let vfs = self.active_world_vfs()?.as_ref();
        let screen = self
            .shell
            .screens()
            .iter()
            .rev()
            .find(|s| s.hash == LEGACY_F3_FRAME_HASH && !is_screen_root_hidden(s))?;
        let (_, dst, _) = f3_pet_view_rect(&screen.tree)?;
        world.preview.f3_pet_preview.target.as_ref()?;
        Some((
            &world.preview.f3_pet_preview,
            vfs,
            (dst.width as u32, dst.height as u32),
        ))
    }

    #[must_use]
    pub fn active_model_and_effect_views(
        &self,
    ) -> Option<(&[DynamicPreviewEntry], &VirtualFileSystem)> {
        let world = self.world.as_ref()?;
        if world.preview.dynamic_views.is_empty() {
            return None;
        }
        Some((
            &world.preview.dynamic_views,
            self.active_world_vfs()?.as_ref(),
        ))
    }

    #[must_use]
    pub fn ib_preview_inputs(&self) -> Option<(&RolePreviewState, &VirtualFileSystem, (u32, u32))> {
        let world = self.world.as_ref()?;
        let vfs = self.active_world_vfs()?.as_ref();
        let screen = self
            .shell
            .screens()
            .iter()
            .rev()
            .find(|s| s.hash == ib_shop::LEGACY_IB_PREVIEW_HASH && !is_screen_root_hidden(s))?;
        let preview_id = screen.tree.find("PreviewView")?;
        if !screen.tree.is_visible(preview_id) {
            return None;
        }
        let w = screen.tree.widget(preview_id)?;
        if w.absolute.width <= 0 || w.absolute.height <= 0 {
            return None;
        }
        world.preview.ib_preview.target.as_ref()?;
        Some((
            &world.preview.ib_preview,
            vfs,
            (w.absolute.width as u32, w.absolute.height as u32),
        ))
    }
}
