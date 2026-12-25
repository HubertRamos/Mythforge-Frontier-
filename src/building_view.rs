//! Malhas voxel das peças, prévia translúcida e transparência do que esconde o jogador.
use std::collections::HashMap;

use bevy::prelude::*;

use crate::{building::*, common::GameSet, player::Player, voxel_models::VoxelGrid};

const VOXEL: f32 = 0.25;
/// Subida dos telhados em voxels (2 m).
const RISE: i32 = 8;

/// Uma malha por formato, compartilhada por todas as peças iguais.
#[derive(Resource)]
struct PieceAssets {
    meshes: HashMap<(PieceKind, bool), Handle<Mesh>>,
    wood: Handle<StandardMaterial>,
    faded: Handle<StandardMaterial>,
    valid: Handle<StandardMaterial>,
    /// Posição válida sem encaixe.
    loose: Handle<StandardMaterial>,
    invalid: Handle<StandardMaterial>,
    remove_target: Handle<StandardMaterial>,
}

#[derive(Component)]
struct Ghost;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, (attach, ghost, fade).in_set(GameSet::Visual));
}

fn model(kind: PieceKind, small: bool) -> (VoxelGrid, Vec3) {
    let rgb = Color::srgb_u8;
    let (light, wood, dark) = (rgb(172, 122, 72), rgb(146, 98, 54), rgb(92, 60, 34));
    let roof = rgb(128, 72, 44);
    let mut g = VoxelGrid::default();
    let cell = Vec3::new(6.0, 0.0, 6.0);
    let edge = Vec3::new(6.0, 0.0, 1.0);
    // Tábuas horizontais com montantes nas pontas.
    let planks = || {
        let mut g = VoxelGrid::default();
        for y in 0..12 {
            let color = if y % 3 == 0 { wood } else { light };
            g = g.fill([0, y, 0], [12, y + 1, 2], color);
        }
        g.fill([0, 0, 0], [1, 12, 2], dark)
            .fill([11, 0, 0], [12, 12, 2], dark)
            .fill([0, 11, 0], [12, 12, 2], dark)
    };
    let pivot = match kind {
        PieceKind::Foundation => {
            for x in 0..12 {
                let color = if x % 3 == 0 { wood } else { light };
                g = g.fill([x, 0, 0], [x + 1, 1, 12], color);
            }
            g = g
                .fill([0, 0, 0], [12, 1, 1], dark)
                .fill([0, 0, 11], [12, 1, 12], dark);
            cell
        }
        PieceKind::Pillar => {
            g = g
                .fill([0, 0, 0], [2, 12, 2], wood)
                .fill([0, 0, 0], [2, 1, 2], dark)
                .fill([0, 11, 0], [2, 12, 2], dark);
            Vec3::new(1.0, 0.0, 1.0)
        }
        PieceKind::Wall => {
            g = planks();
            edge
        }
        PieceKind::WindowWall => {
            g = planks()
                .fill([2, 3, 0], [10, 10, 2], dark)
                .clear([3, 4, 0], [9, 9, 2])
                .fill([5, 4, 0], [6, 9, 1], dark);
            edge
        }
        PieceKind::Doorway => {
            g = planks()
                .fill([2, 0, 0], [10, 11, 2], dark)
                .clear([3, 0, 0], [9, 10, 2]);
            edge
        }
        PieceKind::Door => {
            // A origem é a dobradiça.
            for x in 0..6 {
                let color = if x % 2 == 0 { wood } else { dark };
                g = g.fill([x, 0, 0], [x + 1, 10, 1], color);
            }
            g = g
                .fill([0, 2, 0], [6, 3, 1], dark)
                .fill([0, 7, 0], [6, 8, 1], dark)
                .fill([4, 5, -1], [5, 6, 2], rgb(210, 180, 90));
            Vec3::new(0.0, 0.0, 0.5)
        }
        PieceKind::Ceiling => {
            for z in 0..12 {
                let color = if z % 3 == 0 { dark } else { wood };
                g = g.fill([0, 0, z], [12, 1, z + 1], color);
            }
            cell
        }
        PieceKind::Slope | PieceKind::DoubleSlope => {
            for i in 0..12 {
                let color = if i % 2 == 0 { roof } else { wood };
                g = if kind == PieceKind::DoubleSlope {
                    // Cumeeira ao longo de Z.
                    let h = i.min(11 - i) * RISE / 5;
                    g.fill([i, h, 0], [i + 1, h + 2, 12], color)
                } else {
                    // Água única com o lado alto em -Z, como nos sockets.
                    let h = (11 - i) * RISE / 12;
                    g.fill([0, h, i], [12, h + 2, i + 1], color)
                };
            }
            cell
        }
        PieceKind::Gable | PieceKind::DoubleGable => {
            let width = 12;
            // Ambos triângulos são apenas a peça de fechamento fina, sem
            // preencher a profundidade de uma fundação.
            let depth = 2;
            for x in 0..width {
                // O triângulo duplo é somente o perfil triangular das duas águas.
                let h = if kind == PieceKind::DoubleGable {
                    x.min(width - 1 - x) * RISE / 5
                } else if small {
                    x.min(width - 1 - x) * RISE / 12
                } else {
                    x * RISE / 12
                };
                let color = if x % 3 == 0 { wood } else { light };
                g = g.fill([x, 0, 0], [x + 1, h + 1, depth], color);
                g = g.fill([x, h, 0], [x + 1, h + 1, depth], dark);
            }
            Vec3::new(width as f32 / 2.0, 0.0, depth as f32 / 2.0)
        }
    };
    (g, pivot)
}

/// Posição e rotação finais de uma peça no mundo.
fn placement(piece: &Structure) -> Transform {
    use std::f32::consts::FRAC_PI_2;
    let mut t =
        Transform::from_translation(piece.pos).with_rotation(Quat::from_rotation_y(piece.yaw));
    if piece.kind == PieceKind::Door {
        // Dobradiça na lateral do vão; aberta gira 90°.
        t.translation += t.rotation * Vec3::new(-0.75, 0.0, 0.0);
        if piece.open {
            t.rotation *= Quat::from_rotation_y(-FRAC_PI_2);
        }
    }
    t
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut shapes = HashMap::new();
    let variants = PieceKind::ALL
        .into_iter()
        .map(|k| (k, false))
        .chain([(PieceKind::Gable, true)]);
    for (kind, small) in variants {
        let (grid, pivot) = model(kind, small);
        shapes.insert((kind, small), meshes.add(grid.mesh(VOXEL, pivot)));
    }
    let mut material = |base_color: Color| {
        materials.add(StandardMaterial {
            base_color,
            perceptual_roughness: 1.0,
            reflectance: 0.1,
            alpha_mode: if base_color.alpha() < 1.0 {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            },
            ..default()
        })
    };
    commands.insert_resource(PieceAssets {
        meshes: shapes,
        wood: material(Color::WHITE),
        faded: material(Color::srgba(1.0, 1.0, 1.0, 0.28)),
        valid: material(Color::srgba(0.4, 1.0, 0.5, 0.55)),
        loose: material(Color::srgba(0.35, 0.7, 1.0, 0.55)),
        invalid: material(Color::srgba(1.0, 0.25, 0.2, 0.55)),
        remove_target: material(Color::srgb(1.0, 0.12, 0.08)),
    });
}

fn attach(
    mut commands: Commands,
    mut pieces: Query<(Entity, Ref<Structure>, Option<&mut Transform>)>,
    assets: Res<PieceAssets>,
) {
    for (entity, piece, transform) in &mut pieces {
        if piece.is_added() {
            commands.entity(entity).insert((
                Mesh3d(assets.meshes[&(piece.kind, piece.small)].clone()),
                MeshMaterial3d(assets.wood.clone()),
                placement(&piece),
            ));
        } else if piece.is_changed()
            && let Some(mut transform) = transform
        {
            *transform = placement(&piece);
        }
    }
}

fn ghost(
    mut commands: Commands,
    build: Res<BuildState>,
    assets: Res<PieceAssets>,
    mut ghost: Query<
        (
            &mut Mesh3d,
            &mut MeshMaterial3d<StandardMaterial>,
            &mut Transform,
            &mut Visibility,
        ),
        With<Ghost>,
    >,
) {
    let Ok((mut mesh, mut material, mut transform, mut visibility)) = ghost.single_mut() else {
        commands.spawn((
            Ghost,
            Mesh3d::default(),
            MeshMaterial3d(assets.valid.clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
        return;
    };
    let Some(preview) = build.preview else {
        *visibility = Visibility::Hidden;
        return;
    };
    *visibility = Visibility::Inherited;
    mesh.0 = assets.meshes[&(preview.piece.kind, preview.piece.small)].clone();
    material.0 = match (preview.check, preview.snap) {
        (Ok(()), Some(_)) => assets.valid.clone(),
        (Ok(()), None) => assets.loose.clone(),
        (Err(_), _) => assets.invalid.clone(),
    };
    *transform = placement(&preview.piece);
    // Um pouco maior para não piscar sobre peças já construídas.
    transform.scale = Vec3::splat(1.01);
}

/// Fora do modo construtor, telhados sobre o jogador e paredes entre ele e a
/// câmera ficam translúcidos.
fn fade(
    build: Res<BuildState>,
    assets: Res<PieceAssets>,
    player: Query<&Transform, With<Player>>,
    mut pieces: Query<(Entity, &Structure, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let Ok(player) = player.single() else {
        return;
    };
    for (entity, piece, mut material) in &mut pieces {
        if build.active && build.remove_target == Some(entity) {
            if material.0 != assets.remove_target {
                material.0 = assets.remove_target.clone();
            }
            continue;
        }
        let delta = piece.center() - player.translation.xz();
        let near = delta.length() < 4.5;
        let hides = !build.active
            && near
            && piece.kind != PieceKind::Foundation
            && (piece.kind.is_upper() || delta.x + delta.y > 0.3);
        let wanted = if hides { &assets.faded } else { &assets.wood };
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}
