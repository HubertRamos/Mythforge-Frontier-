//! Animação procedural: cada estado do jogo vira uma pose.
use bevy::prelude::*;

use crate::{
    abilities::SkillKind,
    combat::Weapon,
    common::*,
    config::*,
    enemy::Enemy,
    player::Player,
    voxel_models::{Joint, Part},
};

#[derive(Default, Clone, Copy)]
struct Pose {
    offset: Vec3,
    body: Vec3,
    torso: Vec3,
    arm_r: Vec3,
    arm_l: Vec3,
    leg_r: Vec3,
    leg_l: Vec3,
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        animate
            .in_set(GameSet::Visual)
            .run_if(crate::inventory::is_closed),
    );
}

/// (preparação, golpe), ambos de 0 a 1.
fn envelope(t: f32, (start, end): (f32, f32), duration: f32) -> (f32, f32) {
    let ready = start * 0.6;
    if t < ready {
        (t / ready, 0.0)
    } else if t < start {
        let k = (t - ready) / (start - ready);
        (1.0 - k, k)
    } else if t <= end {
        (0.0, 1.0)
    } else {
        (0.0, (1.0 - (t - end) / (duration - end)).max(0.0))
    }
}

fn walk(pose: &mut Pose, time: f32) {
    let s = (time * 11.0).sin();
    pose.leg_r.x = s * 0.8;
    pose.leg_l.x = -s * 0.8;
    pose.arm_r.x = -s * 0.6;
    pose.arm_l.x = s * 0.6;
    pose.offset.y = s.abs() * 0.07;
}

fn player_pose(player: &Player, time: f32) -> Pose {
    let mut p = Pose::default();
    if let Some(skill) = &player.skill {
        match skill.kind {
            SkillKind::Dash => {
                p.body.x = 0.6;
                p.arm_r.x = 1.2;
                p.arm_l.x = 1.2;
                p.leg_r.x = -0.7;
                p.leg_l.x = 0.9;
            }
            SkillKind::Slam => {
                let jump = (skill.time / SLAM_IMPACT).min(1.0);
                if jump < 1.0 {
                    p.offset.y = (jump * std::f32::consts::PI).sin() * 1.4;
                    p.arm_r.x = -2.9 * jump;
                    p.arm_l.x = -2.9 * jump;
                    p.leg_r.x = -0.8;
                    p.leg_l.x = -0.3;
                } else {
                    p.offset.y = -0.2;
                    p.body.x = 0.55;
                    p.arm_r.x = -0.9;
                    p.arm_l.x = -0.9;
                    p.leg_r.x = -0.8;
                    p.leg_l.x = 0.6;
                }
            }
            SkillKind::Bolt => {
                let k = (skill.time / CAST_RELEASE).min(1.0);
                p.arm_r.x = -1.6 * k;
                p.arm_l.x = -1.6 * k;
                p.arm_r.z = 0.3;
                p.arm_l.z = -0.3;
                p.body.x = if skill.time < CAST_RELEASE {
                    -0.15
                } else {
                    0.25
                };
            }
        }
    } else if let Some(swing) = &player.combo.current {
        let def = player.combo.weapon.attacks()[swing.step];
        let (w, s) = envelope(swing.time, def.active, def.duration);
        match (player.combo.weapon, swing.step) {
            // Corte: da direita para a esquerda.
            (Weapon::Sword, 0) => {
                p.arm_r = Vec3::new(-1.5 * (w + s), -1.1 * w + 1.0 * s, 0.0);
                p.torso.y = -0.5 * w + 0.6 * s;
                p.offset.z = 0.2 * s;
            }
            // Revés: da esquerda para a direita.
            (Weapon::Sword, 1) => {
                p.arm_r = Vec3::new(-1.5 * (w + s), 1.0 * w - 1.1 * s, 0.0);
                p.torso.y = 0.6 * w - 0.6 * s;
                p.offset.z = 0.3 * s;
            }
            // Estocada com passo à frente.
            (Weapon::Sword, _) => {
                p.arm_r.x = 0.5 * w - 1.55 * s;
                p.torso.y = -0.6 * w + 0.3 * s;
                p.body.x = 0.3 * s;
                p.leg_r.x = -0.7 * s;
                p.leg_l.x = 0.5 * s;
                p.offset.z = 0.5 * s;
            }
            // Soco direto de direita.
            (_, 0) => {
                p.arm_r.x = 0.7 * w - 1.6 * s;
                p.arm_l.x = -0.9;
                p.torso.y = -0.4 * w + 0.45 * s;
                p.offset.z = 0.2 * s;
            }
            // Cruzado de esquerda com giro do tronco.
            (_, 1) => {
                p.arm_l.x = 0.4 * w - 1.6 * s;
                p.arm_l.z = 0.9 * w - 0.5 * s;
                p.arm_r.x = -0.9;
                p.torso.y = 0.7 * w - 0.8 * s;
                p.offset.z = 0.3 * s;
            }
            // Chute frontal.
            _ => {
                p.leg_r.x = 0.6 * w - 1.8 * s;
                p.body.x = 0.2 * w - 0.45 * s;
                p.arm_r.z = -0.9 * s;
                p.arm_l.z = 0.9 * s;
                p.arm_l.x = -0.8 * s;
                p.offset = Vec3::new(0.0, 0.25 * s, 0.5 * s);
            }
        }
    } else if player.moving {
        walk(&mut p, time);
    } else {
        p.offset.y = (time * 2.5).sin() * 0.02;
    }
    p
}

fn enemy_pose(enemy: &Enemy, time: f32) -> Pose {
    let mut p = Pose::default();
    if let Some(t) = enemy.attack {
        let (w, s) = envelope(t, (ENEMY_IMPACT, ENEMY_IMPACT + 0.12), ENEMY_ATTACK_TIME);
        // Ergue a clava bem alto (aviso para desviar) e desce com força.
        let lift = if t < ENEMY_IMPACT * 0.6 {
            w
        } else if t < ENEMY_IMPACT {
            1.0
        } else {
            0.0
        };
        p.arm_r.x = -2.8 * lift - 0.7 * s * (1.0 - lift);
        p.arm_l.x = -0.6 * lift;
        p.body.x = -0.25 * lift + 0.4 * s * (1.0 - lift);
        p.torso.y = -0.4 * lift;
    } else if enemy.moving {
        walk(&mut p, time * 0.7);
    } else {
        p.offset.y = (time * 2.0).sin() * 0.02;
    }
    p
}

fn animate(
    time: Res<Time>,
    actors: Query<(Option<&Player>, Option<&Enemy>, &Reaction, Option<&Dead>)>,
    mut joints: Query<(&Joint, &Part, &mut Transform)>,
) {
    for (joint, part, mut transform) in &mut joints {
        let Ok((player, enemy, reaction, dead)) = actors.get(joint.owner) else {
            continue;
        };
        let now = time.elapsed_secs();
        let mut pose = match (player, enemy) {
            (Some(player), _) => player_pose(player, now),
            (_, Some(enemy)) => enemy_pose(enemy, now),
            _ => Pose::default(),
        };
        if reaction.flash > 0.0 || reaction.stagger >= ENEMY_INTERRUPT {
            pose.torso.x -= 0.25;
        }
        if let Some(dead) = dead {
            let fall = (dead.time * 3.0).min(1.0);
            pose = Pose {
                body: Vec3::new(-1.55 * fall, 0.0, 0.0),
                offset: Vec3::Y * 0.2 * fall,
                ..default()
            };
            if player.is_some() {
                pose.body.x = -1.55;
            }
        }
        let euler = match part {
            Part::Body => pose.body,
            Part::Torso => pose.torso,
            Part::Head => -pose.torso * 0.5,
            Part::ArmR => pose.arm_r,
            Part::ArmL => pose.arm_l,
            Part::LegR => pose.leg_r,
            Part::LegL => pose.leg_l,
        };
        let mut target = joint.base;
        if *part == Part::Body {
            target += pose.offset;
            if enemy.is_some() {
                transform.scale = Vec3::splat(1.25);
            }
        }
        transform.translation = target;
        let rotation = Quat::from_euler(EulerRot::YXZ, euler.y, euler.x, euler.z);
        transform.rotation = transform
            .rotation
            .slerp(rotation, (30.0 * time.delta_secs()).min(1.0));
    }
}
