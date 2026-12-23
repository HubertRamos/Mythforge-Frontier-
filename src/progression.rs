use bevy::prelude::*;

use crate::{
    common::*,
    config::*,
    enemy::Enemy,
    inventory::{Inventory, ItemKind},
    player::Player,
};

#[derive(Resource)]
pub struct Progression {
    pub level: u32,
    pub xp: u32,
}

impl Default for Progression {
    fn default() -> Self {
        Self { level: 1, xp: 0 }
    }
}

impl Progression {
    pub fn xp_to_next(&self) -> u32 {
        100 * self.level
    }
    pub fn damage_multiplier(&self) -> f32 {
        1.0 + DAMAGE_PER_LEVEL * (self.level - 1) as f32
    }
    /// Soma EXP e devolve quantos níveis foram ganhos.
    pub fn gain(&mut self, amount: u32) -> u32 {
        self.xp += amount;
        let mut gained = 0;
        while self.xp >= self.xp_to_next() {
            self.xp -= self.xp_to_next();
            self.level += 1;
            gained += 1;
        }
        gained
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Progression>()
        .add_systems(Update, reward_kills.in_set(GameSet::Resolve));
}

/// Cada morte é premiada uma única vez (`Added<Dead>`).
pub fn reward_kills(
    kills: Query<(), (With<Enemy>, Added<Dead>)>,
    mut progression: ResMut<Progression>,
    mut inventory: ResMut<Inventory>,
    mut player: Query<&mut Health, (With<Player>, Without<Dead>)>,
    mut sfx: MessageWriter<Sfx>,
) {
    for () in &kills {
        inventory.add(ItemKind::Potion, 1);
        if progression.gain(ENEMY_XP) > 0 {
            sfx.write(Sfx::LevelUp);
            for mut health in &mut player {
                *health = Health::full(PLAYER_HP + HP_PER_LEVEL * (progression.level - 1) as f32);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_up_and_keeps_the_remainder() {
        let mut p = Progression::default();
        assert_eq!(p.gain(60), 0);
        assert_eq!(p.gain(60), 1);
        assert_eq!((p.level, p.xp, p.xp_to_next()), (2, 20, 200));
        assert_eq!(p.gain(1000), 3); // 200 + 300 + 400
        assert_eq!((p.level, p.xp), (5, 120));
    }
}
