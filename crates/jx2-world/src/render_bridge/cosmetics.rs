use super::*;

impl WorldRenderBridge {
    /// Public library API for `FEAT-11`/`FEAT-18` stall mesh rendering.
    #[must_use]
    pub fn resolve_entity_stall_model(
        &self,
        entity: &WorldEntity,
    ) -> Option<&jx2_render::StallModelEntry> {
        if entity.doing != NpcDoing::Stall && entity.stall_state == 0 {
            return None;
        }
        self.registry.resolve_stall_model(
            entity.stall_state,
            select_player_body(entity.figure, entity.sex).body_type,
        )
    }

    /// Public library API for `FEAT-13` five-element combat/tooltip queries.
    #[must_use]
    pub fn resolve_entity_wuxing(
        &self,
        world: &WorldState,
        entity: &WorldEntity,
    ) -> Option<jx2_render::NpcWuxingEntry> {
        let tpl = world.templates.get(entity.template_id)?;
        self.registry.npc_wuxing_for(&tpl.name)
    }

    /// Public library API for `FEAT-11`/`FEAT-15` common-animation preloading/queries.
    #[must_use]
    pub fn is_common_npc_anim(&self, action: &str) -> bool {
        self.registry
            .common_anim_id(self.registry.canonical_action_name(action))
            .is_some()
    }

    /// Resolves a `DecorateModelInfo.ini` entry and computes its Direct3D row-vector world matrix.
    /// See docs/evidence/vfx-trails-lighting-shadows-weather-environment-contract.md §3.3.
    #[must_use]
    pub fn resolve_decorate_model_transform(
        &self,
        key: &str,
        socket_world: [[f32; 4]; 4],
    ) -> Option<(&DecorateModelEntry, [[f32; 4]; 4])> {
        let entry = self.registry.decorate_model(key)?;
        let local = decorate_trans_matrix(
            [entry.trans[0], entry.trans[1], entry.trans[2]],
            [entry.trans[3], entry.trans[4], entry.trans[5]],
            [entry.trans[6], entry.trans[7], entry.trans[8]],
        );
        // Direct3D row-vector convention: local * socket_world.
        Some((entry, mat4_mul(&local, &socket_world)))
    }

    /// Loads a `DecorateModelInfo.ini` mesh attachment (`MeshName`/`MtlName`/`AniName`) and queues
    /// it into `scene` on `SceneLayer::WorldEntity` at the resolved socket transform.
    pub fn push_decorate_model(
        &self,
        vfs: &VirtualFileSystem,
        key: &str,
        entity_dw_id: u32,
        socket_world: [[f32; 4]; 4],
        sort_key: f64,
        scene: &mut SceneQueue,
    ) -> bool {
        let Some((entry, world_transform)) =
            self.resolve_decorate_model_transform(key, socket_world)
        else {
            return false;
        };
        if entry.mesh_name.trim().is_empty() {
            return false;
        }
        let Ok(mesh_bytes) = read_vfs_gbk(vfs, &entry.mesh_name) else {
            return false;
        };
        let Ok(mesh) = MeshFile::parse(&mesh_bytes) else {
            return false;
        };
        let mesh = Arc::new(mesh);
        let material = if entry.mtl_name.trim().is_empty() {
            None
        } else {
            read_vfs_gbk(vfs, &entry.mtl_name)
                .ok()
                .and_then(|bytes| MaterialFile::parse(&bytes).ok())
                .map(Arc::new)
        };
        let anim_set = if entry.ani_name.trim().is_empty() {
            None
        } else {
            read_vfs_gbk(vfs, &entry.ani_name)
                .ok()
                .and_then(|bytes| AnimationSetFile::parse(&bytes).ok())
                .map(Arc::new)
        };
        let mut model = Model3D::new(Arc::clone(&mesh), material.clone(), anim_set);
        model.world_transform = world_transform;
        let pose = model.evaluate_pose();
        scene.push(
            SceneLayer::WorldEntity,
            sort_key,
            u64::from(entity_dw_id),
            SceneItem::Mesh(SceneMeshItem {
                mesh,
                pose,
                material,
                texture_hash: None,
                subset_texture_hashes: model.subset_texture_hashes,
                world_transform,
                blend_mode: BlendMode::Opaque,
                tint: [1.0, 1.0, 1.0, 1.0],
                depth_test: true,
                unlit: false,
                morph_overrides: Vec::new(),
                wrap_mode: TextureWrapMode::Repeat,
            }),
        );
        true
    }

    /// Resolves a `DecorateEffectInfo.ini` entry and appends a `.3e` descriptor with its
    /// Direct3D row-vector socket world transform.
    pub fn push_decorate_effect(
        &self,
        key: &str,
        entity_dw_id: u32,
        socket_world: [[f32; 4]; 4],
        out: &mut Vec<DecorateEffectRenderDescriptor>,
    ) -> bool {
        let Some(entry) = self.registry.decorate_effect(key) else {
            return false;
        };
        if entry.effect_name.trim().is_empty() {
            return false;
        }
        let local =
            decorate_trans_matrix(entry.trans_scale, entry.trans_rot, entry.trans_translate);
        // Direct3D row-vector convention: local * socket_world.
        let socket_world_transform = mat4_mul(&local, &socket_world);
        out.push(DecorateEffectRenderDescriptor {
            entity_dw_id,
            effect_path: entry.effect_name.clone(),
            socket_world_transform,
        });
        true
    }
}

/// Resolves a per-entity status tint multiplier from active immobilize/sleep state using a color table.
#[must_use]
pub fn resolve_entity_status_tint_with_table(
    world: &WorldState,
    key: EntityKey,
    entity: &WorldEntity,
    table: &ColorAdjustmentTable,
) -> [f32; 4] {
    let rooted = entity.immobilize_root;
    let sleeping = world.local_player == Some(key) && world.local_effect_state().sleep_active();
    let kind = match (rooted, sleeping) {
        (true, true) => StatusTintKind::OverLap,
        (true, false) => StatusTintKind::Fetter,
        (false, true) => StatusTintKind::Palsy,
        (false, false) => StatusTintKind::None,
    };
    table.tint_rgba(kind)
}

/// Resolves a per-entity status tint multiplier from active immobilize/sleep/status state.
#[must_use]
pub fn resolve_entity_status_tint(
    world: &WorldState,
    key: EntityKey,
    entity: &WorldEntity,
) -> [f32; 4] {
    resolve_entity_status_tint_with_table(world, key, entity, &ColorAdjustmentTable::default())
}

/// Formats a `DecorateEffectInfo.ini` key for `extra_slots[0..6]` (`0`=`Cap_%d`, `1`=`Cloth_%d`, `2`=`Foot_%d`; `0`/out-of-range -> `None`).
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §4.1.
#[must_use]
pub fn decorate_effect_slot_key(kind: usize, value: u16) -> Option<String> {
    if value == 0 {
        return None;
    }
    match kind {
        0 => Some(format!("Cap_{value}")),
        1 => Some(format!("Cloth_{value}")),
        2 => Some(format!("Foot_{value}")),
        _ => None,
    }
}

/// Formats a `DecorateEffectInfo.ini` key for `mount_aura` (`Horse_%d` / `Horse_%d_%d`; `aura_id == 0` or `sub_index >= 10` -> `None`).
/// See docs/evidence/cosmetics-dds-spr-and-3d-ui-preview-contract.md §4.1.
#[must_use]
pub fn mount_aura_decorate_key(aura_id: u16, sub_index: usize) -> Option<String> {
    if aura_id == 0 || sub_index >= 10 {
        return None;
    }
    if sub_index == 0 {
        Some(format!("Horse_{aura_id}"))
    } else {
        Some(format!("Horse_{aura_id}_{sub_index}"))
    }
}

fn resolve_socket_or_world(
    model_and_pose: Option<(&Model3D, &SkeletalPose)>,
    slot_name: &str,
    fallback_world: [[f32; 4]; 4],
) -> [[f32; 4]; 4] {
    let slot = slot_name.trim();
    if slot.is_empty() {
        return fallback_world;
    }
    model_and_pose
        .and_then(|(m, pose)| m.socket_world_matrix_from_pose(pose, slot))
        .unwrap_or(fallback_world)
}

fn push_decorate_effect_from_registry(
    registry: &NpcResRegistry,
    key: &str,
    entity_dw_id: u32,
    socket_world: [[f32; 4]; 4],
    out: &mut Vec<DecorateEffectRenderDescriptor>,
) -> bool {
    let Some(entry) = registry.decorate_effect(key) else {
        return false;
    };
    let effect_path = entry.effect_name.trim();
    if effect_path.is_empty() {
        return false;
    }
    let local = decorate_trans_matrix(entry.trans_scale, entry.trans_rot, entry.trans_translate);
    out.push(DecorateEffectRenderDescriptor {
        entity_dw_id,
        effect_path: effect_path.to_owned(),
        socket_world_transform: mat4_mul(&local, &socket_world),
    });
    true
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_entity_cosmetic_effects(
    registry: &NpcResRegistry,
    world: &WorldState,
    key: EntityKey,
    entity: &WorldEntity,
    world_transform: [[f32; 4]; 4],
    body_pose: Option<(&Model3D, &SkeletalPose)>,
    mount_pose: Option<(&Model3D, &SkeletalPose)>,
    hand_sockets: (Option<SocketMatrix>, Option<SocketMatrix>),
    out: &mut Vec<DecorateEffectRenderDescriptor>,
) {
    for (idx, &val) in entity.equipment.extra_slots.iter().enumerate() {
        let Some(section_key) = decorate_effect_slot_key(idx / 2, val) else {
            continue;
        };
        if let Some(entry) = registry.decorate_effect(&section_key) {
            let socket_world =
                resolve_socket_or_world(body_pose, &entry.slot_name, world_transform);
            push_decorate_effect_from_registry(
                registry,
                &section_key,
                entity.dw_id,
                socket_world,
                out,
            );
        }
    }
    if entity.equipment.is_riding {
        if let Some((_byte_c3, true, aura_id)) = world.mount_aura(key) {
            for sub_idx in 0..10usize {
                let Some(section_key) = mount_aura_decorate_key(aura_id, sub_idx) else {
                    continue;
                };
                if let Some(entry) = registry.decorate_effect(&section_key) {
                    let socket_world = resolve_socket_or_world(
                        mount_pose.or(body_pose),
                        &entry.slot_name,
                        world_transform,
                    );
                    push_decorate_effect_from_registry(
                        registry,
                        &section_key,
                        entity.dw_id,
                        socket_world,
                        out,
                    );
                }
            }
        }
    }
    if let Some((_res_id, detail_type)) = entity.decoded_mantle() {
        if let Some(ani) =
            registry.weapon_effect_active_ani(i32::from(detail_type), entity.equipment.is_riding)
        {
            let weapon_socket = hand_sockets.1.or(hand_sockets.0).unwrap_or(world_transform);
            if !push_decorate_effect_from_registry(registry, ani, entity.dw_id, weapon_socket, out)
                && ani.to_ascii_lowercase().ends_with(".3e")
            {
                out.push(DecorateEffectRenderDescriptor {
                    entity_dw_id: entity.dw_id,
                    effect_path: ani.to_owned(),
                    socket_world_transform: weapon_socket,
                });
            }
        }
    }
}
