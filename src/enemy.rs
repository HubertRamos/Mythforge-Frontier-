use bevy::prelude::*;

use crate::{
    building::{self, Structure},
    common::*,
    config::*,
    player::Player,
};

#[derive(Component, Default)]
pub struct Enemy {
    /// Já viu o jogador (ou levou dano) e está perseguindo.
    pub alert: bool,
    /// Tempo decorrido do ataque em andamento.
    pub attack: Option<f32>,
    pub cooldown: f32,
    pub moving: bool,
}

#[derive(Resource, Default)]
pub struct Spawner {
    timer: f32,
    count: usize,
}

const SPAWNS: [Vec3; 4] = [
    Vec3::new(-5.0, 0.0, -5.0),
    Vec3::new(-7.0, 0.0, 7.0),
    Vec3::new(7.0, 0.0, -7.0),
    Vec3::new(-8.0, 0.0, -1.0),
];

pub fn spawn_enemy(commands: &mut Commands, index: usize) {
    commands.spawn((
        Enemy::default(),
        Health::full(ENEMY_HP),
        Facing(Vec3::new(1.0, 0.0, 1.0).normalize()),
        Reaction::default(),
        Transform::from_translation(SPAWNS[index % SPAWNS.len()]),
    ));
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Spawner>()
        .add_systems(Startup, |mut commands: Commands| {
            spawn_enemy(&mut commands, 0)
        })
        .add_systems(
            Update,
            (
                think.in_set(GameSet::Act),
                (despawn_dead, respawn).chain().in_set(GameSet::Resolve),
            ),
        );
}

#[allow(clippy::type_complexity)]
fn think(
    time: Res<Time>,
    player: Query<(Entity, &Transform, Has<Dead>), (With<Player>, Without<Enemy>)>,
    mut enemies: Query<(&mut Enemy, &mut Transform, &mut Facing, &Reaction), Without<Dead>>,
    mut hits: MessageWriter<Hit>,
    mut sfx: MessageWriter<Sfx>,
    structures: Query<&Structure>,
) {
    let walls = building::solids(&structures);
    let Ok((target, player_at, player_dead)) = player.single() else {
        return;
    };
    let dt = time.delta_secs();
    for (mut enemy, mut transform, mut facing, reaction) in &mut enemies {
        enemy.cooldown = (enemy.cooldown - dt).max(0.0);
        enemy.moving = false;
        let distance = flat_distance(transform.translation, player_at.translation);
        if player_dead || distance > ENEMY_LEASH {
            enemy.alert = false;
        } else if distance <= ENEMY_DETECT {
            enemy.alert = true;
        }
        if reaction.stagger >= ENEMY_INTERRUPT {
            enemy.attack = None;
            continue;
        }
        let dir = flat_dir(transform.translation, player_at.translation);
        if let Some(t) = enemy.attack {
            let now = t + dt;
            // O dano sai uma única vez, no quadro que cruza o instante do impacto.
            if t < ENEMY_IMPACT && now >= ENEMY_IMPACT {
                sfx.write(Sfx::Swing);
                if !player_dead
                    && distance <= ENEMY_RANGE + 0.4
                    && facing.0.dot(dir) > 0.4
                    && !building::blocked(transform.translation, player_at.translation, &walls)
                {
                    hits.write(Hit {
                        target,
                        amount: ENEMY_DAMAGE,
                        push: facing.0 * 4.0,
                        stagger: 0.0,
                        slow: 0.0,
                    });
                }
            }
            enemy.attack = (now < ENEMY_ATTACK_TIME).then_some(now);
        } else if enemy.alert && !player_dead {
            facing.0 = dir;
            if distance > ENEMY_RANGE {
                let slow = if reaction.slow > 0.0 {
                    SLOW_FACTOR
                } else {
                    1.0
                };
                transform.translation += dir * ENEMY_SPEED * slow * dt;
                enemy.moving = true;
            } else if enemy.cooldown <= 0.0 {
                enemy.attack = Some(0.0);
                enemy.cooldown = ENEMY_ATTACK_TIME + ENEMY_COOLDOWN;
            }
        }
    }
}

fn despawn_dead(
    mut commands: Commands,
    time: Res<Time>,
    mut spawner: ResMut<Spawner>,
    mut dead: Query<(Entity, &mut Dead), With<Enemy>>,
) {
    for (entity, mut corpse) in &mut dead {
        corpse.time += time.delta_secs();
        if corpse.time >= 1.6 {
            commands.entity(entity).despawn();
            spawner.timer = ENEMY_RESPAWN;
        }
    }
}

fn respawn(mut commands: Commands, time: Res<Time>, mut spawner: ResMut<Spawner>) {
    if spawner.timer > 0.0 {
        spawner.timer -= time.delta_secs();
        if spawner.timer <= 0.0 {
            spawner.count += 1;
            spawn_enemy(&mut commands, spawner.count);
        }
    }
}
