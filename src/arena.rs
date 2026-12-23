use bevy::{light::GlobalAmbientLight, prelude::*};

use crate::{config::ARENA_HALF, voxel_models::VoxelGrid};

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(Color::srgb(0.05, 0.06, 0.10)))
        .add_systems(Startup, build);
}

fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    ambient.brightness = 350.0;
    commands.spawn((
        DirectionalLight {
            illuminance: 6000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(3.0, 10.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let half = ARENA_HALF as i32;
    let mut floor = VoxelGrid::default();
    for x in -half..half {
        for z in -half..half {
            let color = if (x + z).rem_euclid(2) == 0 {
                Color::srgb_u8(82, 112, 72)
            } else {
                Color::srgb_u8(72, 100, 66)
            };
            floor = floor.fill([x, -1, z], [x + 1, 0, z + 1], color);
        }
    }
    let stone = Color::srgb_u8(120, 115, 125);
    let dark = Color::srgb_u8(85, 80, 95);
    let h = half;
    // Paredes altas ao fundo, baixas na frente para não esconder a ação.
    let mut walls = VoxelGrid::default()
        .fill([-h - 1, -1, -h - 1], [h + 1, 2, -h], stone)
        .fill([-h - 1, -1, -h], [-h, 2, h + 1], stone)
        .fill([-h, -1, h], [h + 1, 1, h + 1], dark)
        .fill([h, -1, -h - 1], [h + 1, 1, h], dark);
    for i in (-h..=h).step_by(6) {
        walls = walls.fill([i - 1, 2, -h - 1], [i, 4, -h], dark).fill(
            [-h - 1, 2, i],
            [-h, 4, i + 1],
            dark,
        );
    }
    let material = materials.add(StandardMaterial {
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    });
    for grid in [floor, walls] {
        commands.spawn((
            Mesh3d(meshes.add(grid.mesh(1.0, Vec3::ZERO))),
            MeshMaterial3d(material.clone()),
        ));
    }
}
