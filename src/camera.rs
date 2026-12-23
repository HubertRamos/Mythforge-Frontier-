use bevy::{camera::ScalingMode, core_pipeline::tonemapping::Tonemapping, prelude::*};

use crate::{common::GameSet, player::Player};

const OFFSET: Vec3 = Vec3::new(20.0, 20.0, 20.0);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(Update, follow.in_set(GameSet::Visual));
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Tonemapping::None,
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: 15.0,
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_translation(OFFSET).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn follow(
    player: Query<&Transform, (With<Player>, Without<Camera3d>)>,
    mut camera: Query<&mut Transform, With<Camera3d>>,
) {
    if let (Ok(player), Ok(mut camera)) = (player.single(), camera.single_mut()) {
        // Leve deslocamento para baixo deixa o personagem acima do HUD.
        camera.translation = player.translation + OFFSET + Vec3::new(0.5, 0.0, 0.5);
    }
}
