use bevy::prelude::*;

use crate::{abilities::Bolt, common::*, inventory, voxel_models::VoxelGrid};

#[derive(Component)]
struct Effect {
    age: f32,
    life: f32,
    velocity: Vec3,
    scale: (f32, f32),
}

#[derive(Resource)]
struct Assets3d {
    cube: Handle<Mesh>,
    arc: Handle<Mesh>,
    ring: Handle<Mesh>,
    crystal: Handle<Mesh>,
    white: Handle<StandardMaterial>,
    yellow: Handle<StandardMaterial>,
    orange: Handle<StandardMaterial>,
    cyan: Handle<StandardMaterial>,
    ghost: Handle<StandardMaterial>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (
            spawn_effects,
            dress_bolts,
            update_effects.run_if(inventory::is_closed),
        )
            .in_set(GameSet::Visual),
    );
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut glow = |color: Color| {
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
    // Arco de voxels à frente (+Z) para o rastro do golpe.
    let mut arc = VoxelGrid::default();
    for i in -6..=6 {
        let z = 3 - (i * i) / 9;
        arc = arc.fill(
            [i, 0, z],
            [i + 1, 1, z + 2 - i32::from(i.abs() > 4)],
            Color::WHITE,
        );
    }
    let crystal = VoxelGrid::default()
        .fill([1, 1, 0], [2, 2, 7], Color::WHITE)
        .fill([0, 1, 2], [3, 2, 5], Color::WHITE)
        .fill([1, 0, 2], [2, 3, 5], Color::WHITE);
    commands.insert_resource(Assets3d {
        cube: meshes.add(Cuboid::from_length(1.0)),
        arc: meshes.add(arc.mesh(0.1, Vec3::new(0.5, 0.5, 2.0))),
        ring: meshes.add(Annulus::new(0.82, 1.0)),
        crystal: meshes.add(crystal.mesh(0.13, Vec3::new(1.5, 1.5, 3.5))),
        white: glow(Color::WHITE),
        yellow: glow(Color::srgb(1.0, 0.85, 0.2)),
        orange: glow(Color::srgb(1.0, 0.5, 0.1)),
        cyan: glow(Color::srgb(0.3, 0.9, 1.0)),
        ghost: glow(Color::srgba(0.4, 0.7, 1.0, 0.35)),
    });
}

fn spawn_effects(mut commands: Commands, mut messages: MessageReader<Fx>, assets: Res<Assets3d>) {
    let mut add = |mesh: &Handle<Mesh>,
                   material: &Handle<StandardMaterial>,
                   transform: Transform,
                   life,
                   velocity,
                   scale: (f32, f32)| {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            transform.with_scale(Vec3::splat(scale.0)),
            Effect {
                age: 0.0,
                life,
                velocity,
                scale,
            },
        ));
    };
    for fx in messages.read() {
        match *fx {
            Fx::Slash { pos, dir, heavy } => {
                let (material, size) = if heavy {
                    (&assets.orange, 1.5)
                } else {
                    (&assets.white, 1.0)
                };
                let at = Transform::from_translation(pos + Vec3::Y * 1.1).looking_to(-dir, Vec3::Y);
                add(
                    &assets.arc,
                    material,
                    at,
                    0.14,
                    dir * 2.0,
                    (size * 0.7, size * 1.2),
                );
            }
            Fx::Shockwave { pos, radius } => {
                let flat = Transform::from_translation(pos + Vec3::Y * 0.06)
                    .with_rotation(Quat::from_rotation_x(-1.5708));
                add(
                    &assets.ring,
                    &assets.orange,
                    flat,
                    0.45,
                    Vec3::ZERO,
                    (0.3, radius),
                );
                add(
                    &assets.ring,
                    &assets.yellow,
                    flat,
                    0.30,
                    Vec3::ZERO,
                    (0.2, radius * 0.7),
                );
                for i in 0..14 {
                    let dir = Quat::from_rotation_y(i as f32 * 0.449) * Vec3::X;
                    let at = Transform::from_translation(pos + dir * 0.6 + Vec3::Y * 0.2);
                    add(
                        &assets.cube,
                        &assets.orange,
                        at,
                        0.4,
                        dir * 7.0 + Vec3::Y * 2.0,
                        (0.3, 0.05),
                    );
                }
            }
            Fx::Afterimage { pos } => {
                let at = Transform::from_translation(pos + Vec3::Y);
                add(
                    &assets.cube,
                    &assets.ghost,
                    at,
                    0.22,
                    Vec3::ZERO,
                    (0.75, 0.2),
                );
            }
            Fx::Sparks { pos } => {
                for i in 0..5 {
                    let dir = Quat::from_rotation_y(i as f32 * 1.257 + pos.x) * Vec3::X;
                    let at = Transform::from_translation(pos);
                    add(
                        &assets.cube,
                        &assets.yellow,
                        at,
                        0.2,
                        dir * 4.0 + Vec3::Y * 2.0,
                        (0.16, 0.02),
                    );
                }
            }
            Fx::Trail { pos } => {
                let at = Transform::from_translation(pos);
                add(
                    &assets.cube,
                    &assets.cyan,
                    at,
                    0.18,
                    Vec3::ZERO,
                    (0.18, 0.02),
                );
            }
            Fx::Number { .. } => {}
        }
    }
}

fn dress_bolts(mut commands: Commands, bolts: Query<Entity, Added<Bolt>>, assets: Res<Assets3d>) {
    for bolt in &bolts {
        commands.entity(bolt).insert((
            Mesh3d(assets.crystal.clone()),
            MeshMaterial3d(assets.cyan.clone()),
        ));
    }
}

fn update_effects(
    mut commands: Commands,
    time: Res<Time>,
    mut effects: Query<(Entity, &mut Effect, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut effect, mut transform) in &mut effects {
        effect.age += dt;
        let k = (effect.age / effect.life).min(1.0);
        transform.translation += effect.velocity * dt;
        transform.scale = Vec3::splat(effect.scale.0.lerp(effect.scale.1, k));
        if k >= 1.0 {
            commands.entity(entity).despawn();
        }
    }
}
