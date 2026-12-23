//! MythForge Frontier: a lógica (testável sem janela) fica separada da apresentação.
pub mod abilities;
pub mod animation;
pub mod arena;
pub mod audio;
pub mod building;
pub mod building_view;
pub mod camera;
pub mod combat;
pub mod common;
pub mod config;
pub mod effects;
pub mod enemy;
pub mod inventory;
pub mod player;
pub mod progression;
pub mod ui;
pub mod voxel_models;

use bevy::prelude::*;
use common::{Fx, GameSet, Hit, Sfx};

/// Toda a regra do jogo. Não depende de janela, GPU ou áudio.
pub struct LogicPlugin;

impl Plugin for LogicPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Hit>()
            .add_message::<Sfx>()
            .add_message::<Fx>()
            .configure_sets(
                Update,
                (
                    GameSet::Input,
                    GameSet::Act.run_if(inventory::is_closed),
                    GameSet::Resolve.run_if(inventory::is_closed),
                    GameSet::Visual,
                )
                    .chain(),
            )
            .add_plugins((
                player::plugin,
                combat::plugin,
                abilities::plugin,
                enemy::plugin,
                progression::plugin,
                inventory::plugin,
                building::plugin,
            ));
    }
}

/// Cena, modelos, efeitos, som e interface.
pub struct PresentationPlugin;

impl Plugin for PresentationPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            arena::plugin,
            camera::plugin,
            voxel_models::plugin,
            animation::plugin,
            effects::plugin,
            audio::plugin,
            ui::plugin,
            building_view::plugin,
        ));
    }
}
