//! Combo de três golpes, hitboxes e aplicação de dano.
use bevy::prelude::*;

use crate::{
    building::{self, BuildState, Structure},
    common::*,
    config::*,
    enemy::Enemy,
    inventory::Inventory,
    player::{Intent, Player},
    progression::Progression,
};

/// O que está na mão decide o conjunto de golpes.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Weapon {
    #[default]
    Unarmed,
    Sword,
}

impl Weapon {
    pub fn attacks(self) -> &'static [AttackDef; 3] {
        match self {
            Self::Unarmed => &COMBO,
            Self::Sword => &SWORD_COMBO,
        }
    }
    pub fn attack_names(self) -> [&'static str; 3] {
        match self {
            Self::Unarmed => ["Soco", "Cruzado", "Chute"],
            Self::Sword => ["Corte", "Revés", "Estocada"],
        }
    }
}

pub struct Swing {
    pub step: usize,
    pub time: f32,
    /// Alvos já atingidos por este golpe (impede dano repetido).
    pub hits: Vec<Entity>,
}

/// Máquina de estados do combo, sem dependência de ECS.
#[derive(Default)]
pub struct Combo {
    pub current: Option<Swing>,
    next: usize,
    window: f32,
    queued: usize,
    pub weapon: Weapon,
}

impl Combo {
    /// Registra um clique. Devolve `true` se um golpe começou agora.
    pub fn press(&mut self) -> bool {
        if let Some(swing) = &self.current {
            self.queued = (self.queued + 1).min(COMBO.len() - 1 - swing.step);
            return false;
        }
        let step = if self.window > 0.0 { self.next } else { 0 };
        self.start(step);
        true
    }

    fn start(&mut self, step: usize) {
        self.current = Some(Swing {
            step,
            time: 0.0,
            hits: Vec::new(),
        });
        self.window = 0.0;
    }

    /// Avança o tempo. Devolve `true` se um golpe da fila começou.
    pub fn tick(&mut self, dt: f32) -> bool {
        let Some(swing) = &mut self.current else {
            self.window = (self.window - dt).max(0.0);
            return false;
        };
        swing.time += dt;
        let step = swing.step;
        if swing.time < self.weapon.attacks()[step].duration {
            return false;
        }
        self.current = None;
        if step + 1 == COMBO.len() {
            self.cancel();
            return false;
        }
        self.next = step + 1;
        self.window = COMBO_WINDOW;
        if self.queued == 0 {
            return false;
        }
        self.queued -= 1;
        self.start(self.next);
        true
    }

    pub fn cancel(&mut self) {
        *self = Self {
            weapon: self.weapon,
            ..Self::default()
        };
    }

    /// Trocar de arma interrompe o combo.
    pub fn equip(&mut self, weapon: Weapon) {
        if self.weapon != weapon {
            self.cancel();
            self.weapon = weapon;
        }
    }
}

/// Direção do golpe: cursor, com ajuda de mira para um inimigo próximo.
pub fn aim_direction(
    from: Vec3,
    current: Vec3,
    aim: Option<Vec3>,
    targets: impl Iterator<Item = Vec3>,
) -> Vec3 {
    let wanted = aim.map(|a| flat_dir(from, a)).filter(|d| *d != Vec3::ZERO);
    let nearest = targets
        .filter(|t| flat_distance(from, *t) < 2.4)
        .min_by(|a, b| flat_distance(from, *a).total_cmp(&flat_distance(from, *b)))
        .map(|t| flat_dir(from, t));
    match (wanted, nearest) {
        (Some(w), Some(n)) if w.dot(n) > 0.6 => n,
        (Some(w), _) => w,
        (None, Some(n)) => n,
        (None, None) => current,
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            player_attack
                .in_set(GameSet::Act)
                .after(crate::abilities::use_abilities),
            apply_hits
                .in_set(GameSet::Resolve)
                .before(crate::progression::reward_kills),
        ),
    );
}

#[allow(clippy::type_complexity)]
pub fn player_attack(
    build: Res<BuildState>,
    inventory: Res<Inventory>,
    structures: Query<&Structure>,
    time: Res<Time>,
    intent: Res<Intent>,
    progression: Res<Progression>,
    mut player: Query<(&mut Player, &Transform, &mut Facing), (Without<Dead>, Without<Enemy>)>,
    enemies: Query<(Entity, &Transform), (With<Enemy>, Without<Dead>)>,
    mut hits: MessageWriter<Hit>,
    mut sfx: MessageWriter<Sfx>,
    mut fx: MessageWriter<Fx>,
) {
    let Ok((mut player, transform, mut facing)) = player.single_mut() else {
        return;
    };
    let pos = transform.translation;
    player.combo.equip(inventory.weapon());
    if build.active || player.skill.is_some() {
        return;
    }
    let mut started = player.combo.tick(time.delta_secs());
    if intent.attack {
        started |= player.combo.press();
    }
    if started {
        facing.0 = aim_direction(
            pos,
            facing.0,
            intent.aim,
            enemies.iter().map(|e| e.1.translation),
        );
        sfx.write(Sfx::Swing);
    }
    let weapon = player.combo.weapon;
    let Some(swing) = &mut player.combo.current else {
        return;
    };
    let def = weapon.attacks()[swing.step];
    let walls = building::solids(&structures);
    // Testa a sobreposição do quadro inteiro para não pular a janela em FPS baixo.
    let previous = swing.time - time.delta_secs();
    if swing.time < def.active.0 || previous > def.active.1 {
        return;
    }
    if previous <= def.active.0 {
        fx.write(Fx::Slash {
            pos: pos + facing.0 * def.reach,
            dir: facing.0,
            heavy: swing.step == 2,
        });
    }
    let center = pos + facing.0 * def.reach;
    for (enemy, target) in &enemies {
        if !swing.hits.contains(&enemy)
            && flat_distance(center, target.translation) <= def.radius + BODY_RADIUS
            && !building::blocked(pos, target.translation, &walls)
        {
            swing.hits.push(enemy);
            hits.write(Hit {
                target: enemy,
                amount: def.damage * progression.damage_multiplier(),
                push: facing.0 * def.push,
                stagger: def.stagger,
                slow: 0.0,
            });
            sfx.write(if swing.step == 2 {
                Sfx::Kick
            } else {
                Sfx::Punch
            });
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn apply_hits(
    mut commands: Commands,
    mut messages: MessageReader<Hit>,
    mut targets: Query<
        (
            &Transform,
            &mut Health,
            &mut Reaction,
            Option<&mut Player>,
            Option<&mut Enemy>,
        ),
        Without<Dead>,
    >,
    mut sfx: MessageWriter<Sfx>,
    mut fx: MessageWriter<Fx>,
) {
    for hit in messages.read() {
        let Ok((transform, mut health, mut reaction, player, enemy)) = targets.get_mut(hit.target)
        else {
            continue;
        };
        if health.current <= 0.0 {
            continue;
        }
        // Investida concede invulnerabilidade.
        if player
            .as_ref()
            .is_some_and(|p| p.skill.as_ref().is_some_and(|s| s.invulnerable()))
        {
            continue;
        }
        health.current = (health.current - hit.amount).max(0.0);
        reaction.knockback += hit.push;
        reaction.flash = 0.12;
        reaction.stagger = reaction.stagger.max(hit.stagger);
        reaction.slow = reaction.slow.max(hit.slow);
        if let Some(mut enemy) = enemy {
            enemy.alert = true;
        }
        let pos = transform.translation + Vec3::Y * 1.4;
        let on_player = player.is_some();
        fx.write(Fx::Sparks { pos });
        fx.write(Fx::Number {
            pos,
            amount: hit.amount,
            on_player,
        });
        if on_player {
            sfx.write(Sfx::Hurt);
        }
        if health.current <= 0.0 {
            commands.entity(hit.target).insert(Dead::default());
            sfx.write(Sfx::Death);
            if let Some(mut player) = player {
                player.combo.cancel();
                player.skill = None;
                player.moving = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finish(combo: &mut Combo) {
        let step = combo.current.as_ref().unwrap().step;
        combo.tick(COMBO[step].duration + 0.01);
    }

    #[test]
    fn three_quick_clicks_run_three_steps() {
        let mut combo = Combo::default();
        assert!(combo.press());
        combo.press();
        combo.press();
        combo.press(); // o quarto clique não entra na fila
        for expected in [0, 1, 2] {
            assert_eq!(combo.current.as_ref().unwrap().step, expected);
            finish(&mut combo);
        }
        assert!(combo.current.is_none());
    }

    #[test]
    fn window_continues_or_resets() {
        let mut combo = Combo::default();
        combo.press();
        finish(&mut combo);
        combo.press();
        assert_eq!(combo.current.as_ref().unwrap().step, 1);
        finish(&mut combo);
        combo.tick(COMBO_WINDOW + 0.1);
        combo.press();
        assert_eq!(combo.current.as_ref().unwrap().step, 0);
    }
}
