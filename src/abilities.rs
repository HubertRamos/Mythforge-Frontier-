//! Z: Investida. X: Onda Sísmica. C: Lança Arcana.
use bevy::prelude::*;

use crate::{
    building::{self, BuildState, Structure},
    combat::aim_direction,
    common::*,
    config::*,
    enemy::Enemy,
    player::{Intent, Player, screen_to_world},
    progression::Progression,
};

pub const NAMES: [&str; 3] = ["Investida", "Onda", "Lança"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SkillKind {
    Dash,
    Slam,
    Bolt,
}

pub struct Skill {
    pub kind: SkillKind,
    pub time: f32,
    pub dir: Vec3,
    hits: Vec<Entity>,
    released: bool,
}

impl Skill {
    fn duration(&self) -> f32 {
        match self.kind {
            SkillKind::Dash => DASH_TIME,
            SkillKind::Slam => SLAM_TIME,
            SkillKind::Bolt => CAST_TIME,
        }
    }
    pub fn invulnerable(&self) -> bool {
        self.kind == SkillKind::Dash
    }
}

/// Tempo de recarga restante de Z, X e C.
#[derive(Component, Default)]
pub struct Abilities {
    pub cooldown: [f32; 3],
}

#[derive(Component)]
pub struct Bolt {
    dir: Vec3,
    life: f32,
    damage: f32,
    hits: Vec<Entity>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (use_abilities, move_bolts).in_set(GameSet::Act));
}

#[allow(clippy::type_complexity)]
pub fn use_abilities(
    mut commands: Commands,
    time: Res<Time>,
    intent: Res<Intent>,
    progression: Res<Progression>,
    build: Res<BuildState>,
    structures: Query<&Structure>,
    mut player: Query<
        (&mut Player, &mut Abilities, &mut Transform, &mut Facing),
        (Without<Dead>, Without<Enemy>),
    >,
    enemies: Query<(Entity, &Transform), (With<Enemy>, Without<Dead>)>,
    mut hits: MessageWriter<Hit>,
    mut sfx: MessageWriter<Sfx>,
    mut fx: MessageWriter<Fx>,
) {
    let Ok((mut player, mut abilities, mut transform, mut facing)) = player.single_mut() else {
        return;
    };
    let dt = time.delta_secs();
    for cooldown in &mut abilities.cooldown {
        *cooldown = (*cooldown - dt).max(0.0);
    }

    let pressed = intent.ability.iter().position(|p| *p);
    if let Some(slot) = pressed
        && !build.active
        && player.skill.is_none()
        && abilities.cooldown[slot] <= 0.0
    {
        let kind = [SkillKind::Dash, SkillKind::Slam, SkillKind::Bolt][slot];
        let moving = screen_to_world(intent.movement);
        facing.0 = if kind == SkillKind::Dash && moving != Vec3::ZERO {
            moving
        } else {
            let targets = enemies.iter().map(|e| e.1.translation);
            aim_direction(transform.translation, facing.0, intent.aim, targets)
        };
        abilities.cooldown[slot] = COOLDOWNS[slot];
        player.combo.cancel();
        player.moving = false;
        player.skill = Some(Skill {
            kind,
            time: 0.0,
            dir: facing.0,
            hits: Vec::new(),
            released: false,
        });
        if kind == SkillKind::Dash {
            sfx.write(Sfx::Dash);
        }
    }

    let Some(skill) = &mut player.skill else {
        return;
    };
    let step = dt.min(skill.duration() - skill.time).max(0.0);
    skill.time += dt;
    let power = progression.damage_multiplier();
    let walls = building::solids(&structures);
    match skill.kind {
        SkillKind::Dash => {
            let start = transform.translation;
            let limit = ARENA_HALF - BODY_RADIUS;
            let wanted = (start + skill.dir * DASH_SPEED * step)
                .clamp(Vec3::new(-limit, 0.0, -limit), Vec3::new(limit, 0.0, limit));
            let at = building::sweep(start.xz(), wanted.xz(), BODY_RADIUS, &walls);
            let end = Vec3::new(at.x, start.y, at.y);
            transform.translation = end;
            fx.write(Fx::Afterimage { pos: start });
            // Hitbox ao longo de todo o trecho percorrido no quadro.
            let segment = Segment3d::new(start, end);
            for (enemy, target) in &enemies {
                let closest = if start == end {
                    start
                } else {
                    let line = segment.point2() - segment.point1();
                    let t = (target.translation - start).dot(line) / line.length_squared();
                    start + line * t.clamp(0.0, 1.0)
                };
                if !skill.hits.contains(&enemy)
                    && flat_distance(closest, target.translation) < 1.2
                    && !building::blocked(closest, target.translation, &walls)
                {
                    skill.hits.push(enemy);
                    hits.write(Hit {
                        target: enemy,
                        amount: DASH_DAMAGE * power,
                        push: skill.dir * 5.0,
                        stagger: 0.4,
                        slow: 0.0,
                    });
                }
            }
        }
        SkillKind::Slam if !skill.released && skill.time >= SLAM_IMPACT => {
            skill.released = true;
            let pos = transform.translation;
            fx.write(Fx::Shockwave {
                pos,
                radius: SLAM_RADIUS,
            });
            sfx.write(Sfx::Slam);
            for (enemy, target) in &enemies {
                if flat_distance(pos, target.translation) <= SLAM_RADIUS + BODY_RADIUS
                    && !building::blocked(pos, target.translation, &walls)
                {
                    hits.write(Hit {
                        target: enemy,
                        amount: SLAM_DAMAGE * power,
                        push: flat_dir(pos, target.translation) * 11.0,
                        stagger: 1.3,
                        slow: 0.0,
                    });
                }
            }
        }
        SkillKind::Bolt if !skill.released && skill.time >= CAST_RELEASE => {
            skill.released = true;
            sfx.write(Sfx::Bolt);
            commands.spawn((
                Bolt {
                    dir: skill.dir,
                    life: BOLT_LIFE,
                    damage: BOLT_DAMAGE * power,
                    hits: Vec::new(),
                },
                Transform::from_translation(transform.translation + skill.dir * 0.8 + Vec3::Y)
                    .looking_to(skill.dir, Vec3::Y),
            ));
        }
        _ => {}
    }
    if skill.time >= skill.duration() {
        player.skill = None;
    }
}

fn move_bolts(
    mut commands: Commands,
    time: Res<Time>,
    mut bolts: Query<(Entity, &mut Bolt, &mut Transform), Without<Enemy>>,
    enemies: Query<(Entity, &Transform), (With<Enemy>, Without<Dead>)>,
    mut hits: MessageWriter<Hit>,
    mut fx: MessageWriter<Fx>,
    structures: Query<&Structure>,
) {
    let dt = time.delta_secs();
    let walls = building::solids(&structures);
    for (entity, mut bolt, mut transform) in &mut bolts {
        let travel = BOLT_SPEED * dt.min(bolt.life);
        // Subpassos evitam atravessar o alvo num quadro lento.
        let steps = (travel / 0.4).ceil().max(1.0) as u32;
        for _ in 0..steps {
            transform.translation += bolt.dir * travel / steps as f32;
            if walls
                .iter()
                .any(|r| r.distance(transform.translation.xz()) <= 0.0)
            {
                bolt.life = 0.0;
                break;
            }
            for (enemy, target) in &enemies {
                if !bolt.hits.contains(&enemy)
                    && flat_distance(transform.translation, target.translation) < 0.9
                {
                    bolt.hits.push(enemy);
                    hits.write(Hit {
                        target: enemy,
                        amount: bolt.damage,
                        push: bolt.dir * 2.0,
                        stagger: 0.1,
                        slow: SLOW_TIME,
                    });
                }
            }
        }
        fx.write(Fx::Trail {
            pos: transform.translation,
        });
        bolt.life -= dt;
        if bolt.life <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}
