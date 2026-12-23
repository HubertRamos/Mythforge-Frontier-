use bevy::{prelude::*, window::WindowResolution};
use mythforge_frontier::{LogicPlugin, PresentationPlugin};

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "MythForge Frontier".into(),
                        resolution: WindowResolution::new(1280, 720),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins((LogicPlugin, PresentationPlugin))
        .run();
}
