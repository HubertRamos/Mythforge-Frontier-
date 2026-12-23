//! Modelos voxel reais: cada parte é uma malha 3D com as faces internas removidas.
use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{combat::Weapon, common::*, enemy::Enemy, inventory::Inventory, player::Player};

#[derive(Default)]
pub struct VoxelGrid(HashMap<IVec3, Color>);

impl VoxelGrid {
    /// Preenche a caixa de `min` (inclusive) até `max` (exclusive).
    pub fn fill(mut self, min: [i32; 3], max: [i32; 3], color: Color) -> Self {
        for x in min[0]..max[0] {
            for y in min[1]..max[1] {
                for z in min[2]..max[2] {
                    self.0.insert(IVec3::new(x, y, z), color);
                }
            }
        }
        self
    }

    /// Abre um vão (janela, porta).
    pub fn clear(mut self, min: [i32; 3], max: [i32; 3]) -> Self {
        self.0.retain(|c, _| {
            !(min[0]..max[0]).contains(&c.x)
                || !(min[1]..max[1]).contains(&c.y)
                || !(min[2]..max[2]).contains(&c.z)
        });
        self
    }

    /// `pivot` é dado em voxels e vira a origem da malha.
    pub fn mesh(&self, size: f32, pivot: Vec3) -> Mesh {
        let (mut positions, mut normals, mut colors, mut indices) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (&cell, &color) in &self.0 {
            // Variação sutil por voxel para dar textura.
            let shade =
                0.93 + ((cell.x * 7 + cell.y * 13 + cell.z * 5).rem_euclid(5)) as f32 * 0.03;
            let c = color.to_linear();
            let rgba = [c.red * shade, c.green * shade, c.blue * shade, c.alpha];
            for normal in [
                IVec3::X,
                IVec3::NEG_X,
                IVec3::Y,
                IVec3::NEG_Y,
                IVec3::Z,
                IVec3::NEG_Z,
            ] {
                if self.0.contains_key(&(cell + normal)) {
                    continue;
                }
                let n = normal.as_vec3();
                let u = if normal.x != 0 { Vec3::Y } else { Vec3::X };
                let v = n.cross(u);
                let center = cell.as_vec3() + 0.5 + n * 0.5 - pivot;
                let start = positions.len() as u32;
                for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                    positions.push(((center + u * a + v * b) * size).to_array());
                    normals.push(n.to_array());
                    colors.push(rgba);
                }
                indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
            }
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
    }
}

#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part {
    Body,
    Torso,
    Head,
    ArmR,
    ArmL,
    LegR,
    LegL,
}

#[derive(Component)]
pub struct Joint {
    pub owner: Entity,
    pub base: Vec3,
}

#[derive(Component)]
struct Skin(Entity);

#[derive(Component)]
struct HealthBar(Entity);

#[derive(Component)]
struct HealthFill;

#[derive(Component)]
struct HeldSword;

#[derive(Resource)]
struct SkinMaterials {
    normal: Handle<StandardMaterial>,
    flash: Handle<StandardMaterial>,
    frost: Handle<StandardMaterial>,
}

pub const VOXEL: f32 = 0.11;

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::srgb_u8(r, g, b)
}

fn character(enemy: bool) -> [(Part, VoxelGrid, Vec3); 6] {
    let (skin, cloth, pants, metal, boots, eyes) = if enemy {
        (
            rgb(105, 150, 70),
            rgb(95, 45, 40),
            rgb(60, 50, 45),
            rgb(75, 75, 85),
            rgb(45, 35, 30),
            rgb(255, 50, 30),
        )
    } else {
        (
            rgb(232, 180, 140),
            rgb(45, 95, 190),
            rgb(40, 45, 75),
            rgb(185, 195, 210),
            rgb(110, 70, 40),
            rgb(25, 30, 60),
        )
    };
    let gold = rgb(235, 190, 60);
    let torso = VoxelGrid::default()
        .fill([0, 0, 0], [7, 7, 4], cloth)
        .fill([0, 0, 0], [7, 1, 4], boots)
        .fill([3, 0, 3], [4, 1, 4], gold)
        .fill([2, 3, 3], [5, 6, 4], metal)
        .fill([3, 4, 3], [4, 5, 4], gold);
    let mut head = VoxelGrid::default()
        .fill([0, 0, 0], [6, 6, 6], skin)
        .fill([1, 3, 5], [2, 4, 6], eyes)
        .fill([4, 3, 5], [5, 4, 6], eyes)
        .fill([2, 1, 5], [4, 2, 6], rgb(120, 60, 55));
    head = if enemy {
        // Presas e chifres.
        head.fill([1, 1, 6], [2, 3, 7], Color::WHITE)
            .fill([4, 1, 6], [5, 3, 7], Color::WHITE)
            .fill([-1, 4, 2], [0, 6, 4], rgb(230, 215, 180))
            .fill([6, 4, 2], [7, 6, 4], rgb(230, 215, 180))
            .fill([-1, 6, 2], [0, 8, 3], rgb(230, 215, 180))
            .fill([6, 6, 2], [7, 8, 3], rgb(230, 215, 180))
    } else {
        let hair = rgb(120, 65, 25);
        head.fill([0, 5, 0], [6, 7, 6], hair)
            .fill([0, 2, -1], [6, 6, 1], hair)
            .fill([0, 4, 0], [1, 6, 5], hair)
            .fill([5, 4, 0], [6, 6, 5], hair)
    };
    let arm = |weapon: bool| {
        let grid = VoxelGrid::default()
            .fill([0, 6, 0], [2, 8, 2], metal)
            .fill([0, 3, 0], [2, 6, 2], cloth)
            .fill([0, 2, 0], [2, 3, 2], skin)
            .fill([0, 0, 0], [2, 2, 3], boots);
        if weapon {
            grid.fill([0, 0, 3], [1, 1, 8], rgb(100, 65, 35))
                .fill([-1, -1, 6], [2, 2, 10], metal)
        } else {
            grid
        }
    };
    let leg = || {
        VoxelGrid::default()
            .fill([0, 2, 0], [3, 7, 3], pants)
            .fill([0, 0, 0], [3, 2, 4], boots)
    };
    [
        (Part::Torso, torso, Vec3::new(3.5, 0.0, 2.0)),
        (Part::Head, head, Vec3::new(3.0, 0.0, 3.0)),
        (Part::ArmR, arm(enemy), Vec3::new(1.0, 7.0, 1.0)),
        (Part::ArmL, arm(false), Vec3::new(1.0, 7.0, 1.0)),
        (Part::LegR, leg(), Vec3::new(1.5, 7.0, 1.5)),
        (Part::LegL, leg(), Vec3::new(1.5, 7.0, 1.5)),
    ]
}

/// Posição de cada junta (o lado direito do personagem é -X).
fn joint_base(part: Part) -> Vec3 {
    let (x, y) = match part {
        Part::Body => (0.0, 0.0),
        Part::Torso => (0.0, 7.0),
        Part::Head => (0.0, 7.0),
        Part::ArmR => (-4.5, 6.0),
        Part::ArmL => (4.5, 6.0),
        Part::LegR => (-1.7, 7.0),
        Part::LegL => (1.7, 7.0),
    };
    Vec3::new(x, y, 0.0) * VOXEL
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup_materials).add_systems(
        Update,
        (attach_models, tint, health_bars, held_weapon).in_set(GameSet::Visual),
    );
}

fn setup_materials(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut material = |base_color, emissive| {
        materials.add(StandardMaterial {
            base_color,
            emissive,
            perceptual_roughness: 1.0,
            reflectance: 0.1,
            ..default()
        })
    };
    commands.insert_resource(SkinMaterials {
        normal: material(Color::WHITE, LinearRgba::BLACK),
        flash: material(Color::WHITE, LinearRgba::rgb(0.45, 0.3, 0.25)),
        frost: material(rgb(120, 200, 255), LinearRgba::rgb(0.0, 0.05, 0.15)),
    });
}

#[allow(clippy::type_complexity)]
fn attach_models(
    mut commands: Commands,
    actors: Query<(Entity, Has<Enemy>), Or<(Added<Player>, Added<Enemy>)>>,
    skins: Res<SkinMaterials>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (owner, is_enemy) in &actors {
        let joint = |part| {
            let base = joint_base(part);
            (
                part,
                Joint { owner, base },
                Transform::from_translation(base),
                Visibility::default(),
            )
        };
        // O dono precisa de `Visibility` para as partes herdarem (aviso B0004).
        commands.entity(owner).insert(Visibility::default());
        let body = commands.spawn((joint(Part::Body), ChildOf(owner))).id();
        let mut torso = body;
        for (part, grid, pivot) in character(is_enemy) {
            let parent = match part {
                Part::Head | Part::ArmR | Part::ArmL => torso,
                _ => body,
            };
            let entity = commands
                .spawn((
                    joint(part),
                    Skin(owner),
                    Mesh3d(meshes.add(grid.mesh(VOXEL, pivot))),
                    MeshMaterial3d(skins.normal.clone()),
                    ChildOf(parent),
                ))
                .id();
            if part == Part::Torso {
                torso = entity;
            }
            if part == Part::ArmR && !is_enemy {
                let blade = rgb(200, 208, 220);
                let sword = VoxelGrid::default()
                    .fill([0, 0, -2], [1, 1, 2], rgb(100, 65, 35))
                    .fill([-2, 0, 2], [3, 1, 3], rgb(235, 190, 60))
                    .fill([0, 0, 3], [1, 2, 11], blade)
                    .fill([0, 0, 11], [1, 1, 12], blade);
                commands.spawn((
                    HeldSword,
                    Mesh3d(meshes.add(sword.mesh(VOXEL, Vec3::new(0.5, 0.5, 0.0)))),
                    MeshMaterial3d(skins.normal.clone()),
                    // Na mão, na ponta do braço.
                    Transform::from_translation(Vec3::new(0.0, -6.0, 1.5) * VOXEL),
                    Visibility::Hidden,
                    ChildOf(entity),
                ));
            }
        }
        // Sombra falsa: bem mais barata que sombras reais numa GPU integrada.
        let mut flat = |color: Color| {
            materials.add(StandardMaterial {
                base_color: color,
                unlit: true,
                alpha_mode: if color.alpha() < 1.0 {
                    AlphaMode::Blend
                } else {
                    AlphaMode::Opaque
                },
                ..default()
            })
        };
        commands.spawn((
            Mesh3d(meshes.add(Circle::new(if is_enemy { 0.65 } else { 0.5 }))),
            MeshMaterial3d(flat(Color::srgba(0.0, 0.0, 0.0, 0.35))),
            Transform::from_xyz(0.0, 0.02, 0.0).with_rotation(Quat::from_rotation_x(-1.5708)),
            ChildOf(owner),
        ));
        if is_enemy {
            commands.spawn((
                HealthBar(owner),
                Mesh3d(meshes.add(Cuboid::new(1.5, 0.18, 0.05))),
                MeshMaterial3d(flat(Color::srgb(0.08, 0.02, 0.02))),
                Transform::default(),
                children![(
                    HealthFill,
                    Mesh3d(meshes.add(Cuboid::new(1.44, 0.12, 0.07))),
                    MeshMaterial3d(flat(Color::srgb(0.9, 0.15, 0.1))),
                )],
            ));
        }
    }
}

fn tint(
    skins: Res<SkinMaterials>,
    actors: Query<&Reaction>,
    mut parts: Query<(&Skin, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (skin, mut material) in &mut parts {
        let Ok(reaction) = actors.get(skin.0) else {
            continue;
        };
        let wanted = if reaction.flash > 0.0 {
            &skins.flash
        } else if reaction.slow > 0.0 {
            &skins.frost
        } else {
            &skins.normal
        };
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}

#[allow(clippy::type_complexity)]
fn health_bars(
    mut commands: Commands,
    actors: Query<(&Transform, &Health, Has<Dead>), (Without<HealthBar>, Without<HealthFill>)>,
    camera: Query<&Transform, (With<Camera3d>, Without<HealthBar>, Without<HealthFill>)>,
    mut bars: Query<(Entity, &HealthBar, &mut Transform, &Children), Without<HealthFill>>,
    mut fills: Query<&mut Transform, With<HealthFill>>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    for (entity, bar, mut transform, children) in &mut bars {
        let Ok((actor, health, false)) = actors.get(bar.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        transform.translation = actor.translation + Vec3::Y * 3.0;
        transform.rotation = camera.rotation;
        if let Some(mut fill) = children.first().and_then(|c| fills.get_mut(*c).ok()) {
            fill.scale.x = health.ratio().max(0.001);
            fill.translation.x = -0.72 * (1.0 - health.ratio());
        }
    }
}

fn held_weapon(inventory: Res<Inventory>, mut swords: Query<&mut Visibility, With<HeldSword>>) {
    for mut visibility in &mut swords {
        *visibility = if inventory.weapon() == Weapon::Sword {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}
