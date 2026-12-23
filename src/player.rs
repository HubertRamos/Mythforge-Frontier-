use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    abilities::{Abilities, Skill},
    building::{self, BuildState, Structure},
    combat::Combo,
    common::*,
    config::*,
    enemy::{Enemy, Spawner, spawn_enemy},
    inventory::InventoryOpen,
};

#[derive(Component, Default)]
pub struct Player {
    pub combo: Combo,
    pub skill: Option<Skill>,
    pub moving: bool,
}

/// O que o jogador quer fazer neste quadro. Preenchido por `read_controls`.
#[derive(Resource, Default)]
pub struct Intent {
    /// x = direita na tela, y = cima na tela.
    pub movement: Vec2,
    pub attack: bool,
    pub ability: [bool; 3],
    /// Ponto do chão sob o cursor na construção ou sob a mira fixa no combate.
    pub aim: Option<Vec3>,
    pub use_slot: Option<usize>,
    pub restart: bool,
    pub toggle_build: bool,
    pub toggle_free_build: bool,
    pub remove_structure: bool,
    pub rotate: bool,
    pub interact: bool,
}

/// Posição do quadro anterior, para a colisão não atravessar paredes.
#[derive(Component)]
pub struct LastPosition(Vec3);

pub const PLAYER_START: Vec3 = Vec3::new(4.0, 0.0, 4.0);

/// Converte WASD (eixos da tela) para o mundo, conforme a câmera isométrica.
pub fn screen_to_world(input: Vec2) -> Vec3 {
    let forward = Vec3::new(-1.0, 0.0, -1.0).normalize();
    let right = Vec3::new(1.0, 0.0, -1.0).normalize();
    (right * input.x + forward * input.y).normalize_or_zero()
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Intent>()
        .add_systems(Startup, spawn_player)
        .add_systems(
            Update,
            (
                read_controls
                    .in_set(GameSet::Input)
                    .run_if(resource_exists::<ButtonInput<KeyCode>>),
                move_player.in_set(GameSet::Act),
                (restart, settle_bodies).chain().in_set(GameSet::Resolve),
            ),
        )
        .add_systems(Last, |mut intent: ResMut<Intent>| *intent = default());
}

pub fn spawn_player(mut commands: Commands) {
    commands.spawn((
        Player::default(),
        Abilities::default(),
        Health::full(PLAYER_HP),
        Facing(screen_to_world(Vec2::Y)),
        Reaction::default(),
        Transform::from_translation(PLAYER_START),
    ));
}

fn read_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    open: Res<InventoryOpen>,
    build: Res<BuildState>,
    window: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    player: Query<&Transform, With<Player>>,
    mut intent: ResMut<Intent>,
) {
    let axis = |pos, neg| (keys.pressed(pos) as i8 - keys.pressed(neg) as i8) as f32;
    intent.movement = Vec2::new(
        axis(KeyCode::KeyD, KeyCode::KeyA),
        axis(KeyCode::KeyW, KeyCode::KeyS),
    );
    intent.restart = keys.just_pressed(KeyCode::KeyR);
    if open.0 {
        return;
    }
    intent.attack = mouse.just_pressed(MouseButton::Left);
    intent.ability = [KeyCode::KeyZ, KeyCode::KeyX, KeyCode::KeyC].map(|k| keys.just_pressed(k));
    intent.toggle_build = keys.just_pressed(KeyCode::Digit7);
    intent.rotate = keys.just_pressed(KeyCode::KeyR);
    intent.toggle_free_build = keys.just_pressed(KeyCode::KeyG);
    intent.remove_structure = keys.just_pressed(KeyCode::KeyQ);
    intent.interact = keys.just_pressed(KeyCode::KeyF);
    intent.use_slot = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
    ]
    .iter()
    .position(|k| keys.just_pressed(*k));
    intent.aim = window
        .single()
        .ok()
        .zip(camera.single().ok())
        .zip(player.single().ok())
        .and_then(|((w, (c, t)), player)| {
            let viewport_point = if build.active {
                // Em qualquer modo de construção, a mira sai e a peça acompanha o mouse.
                w.cursor_position()?
            } else {
                let player_screen = c.world_to_viewport(t, player.translation).ok()?;
                // Mira fixa de combate, mais alta e à esquerda.
                player_screen + Vec2::new(34.0, -80.0)
            };
            let ray = c.viewport_to_world(t, viewport_point).ok()?;
            let distance = -ray.origin.y / ray.direction.y;
            (distance > 0.0).then(|| ray.origin + *ray.direction * distance)
        });
}

fn move_player(
    time: Res<Time>,
    intent: Res<Intent>,
    mut player: Query<(&mut Player, &mut Transform, &mut Facing), Without<Dead>>,
) {
    for (mut player, mut transform, mut facing) in &mut player {
        let dir = screen_to_world(intent.movement);
        let busy = player.combo.current.is_some() || player.skill.is_some();
        player.moving = !busy && dir != Vec3::ZERO;
        if player.moving {
            transform.translation += dir * PLAYER_SPEED * time.delta_secs();
            facing.0 = dir;
        }
    }
}

/// Aplica empurrões, separa os corpos, respeita as paredes e gira os modelos.
fn settle_bodies(
    mut commands: Commands,
    time: Res<Time>,
    mut bodies: Query<(&mut Transform, &Facing, &mut Reaction, Has<Dead>)>,
    structures: Query<&Structure>,
    mut last: Query<(Entity, Option<&mut LastPosition>), With<Reaction>>,
) {
    let dt = time.delta_secs();
    for (mut transform, facing, mut reaction, _) in &mut bodies {
        transform.translation += reaction.knockback * dt;
        reaction.knockback *= (-10.0 * dt).exp();
        reaction.flash = (reaction.flash - dt).max(0.0);
        reaction.stagger = (reaction.stagger - dt).max(0.0);
        reaction.slow = (reaction.slow - dt).max(0.0);
        let target = Quat::from_rotation_y(facing.0.x.atan2(facing.0.z));
        transform.rotation = transform.rotation.slerp(target, (18.0 * dt).min(1.0));
    }
    let mut pairs = bodies.iter_combinations_mut();
    while let Some([mut a, mut b]) = pairs.fetch_next() {
        let gap = BODY_RADIUS * 2.0 - flat_distance(a.0.translation, b.0.translation);
        if gap > 0.0 && !a.3 && !b.3 {
            let mut dir = flat_dir(a.0.translation, b.0.translation);
            if dir == Vec3::ZERO {
                dir = Vec3::X;
            }
            a.0.translation -= dir * gap * 0.5;
            b.0.translation += dir * gap * 0.5;
        }
    }
    let limit = ARENA_HALF - BODY_RADIUS;
    for (mut transform, ..) in &mut bodies {
        transform.translation.x = transform.translation.x.clamp(-limit, limit);
        transform.translation.z = transform.translation.z.clamp(-limit, limit);
    }
    // Paredes, pilares e portas; fundações elevam o piso.
    let all: Vec<Structure> = structures.iter().copied().collect();
    let rects = building::solids(&all);
    for (entity, previous) in &mut last {
        let Ok((mut transform, ..)) = bodies.get_mut(entity) else {
            continue;
        };
        let now = transform.translation;
        let from = previous.as_ref().map_or(now, |p| p.0);
        let at = building::sweep(from.xz(), now.xz(), BODY_RADIUS, &rects);
        transform.translation = Vec3::new(at.x, building::floor_height(now, &all), at.y);
        match previous {
            Some(mut previous) => previous.0 = transform.translation,
            None => {
                commands
                    .entity(entity)
                    .insert(LastPosition(transform.translation));
            }
        }
    }
}

/// R reinicia a arena depois de morrer. Nível e itens são mantidos.
fn restart(
    mut commands: Commands,
    intent: Res<Intent>,
    mut spawner: ResMut<Spawner>,
    player: Query<(Entity, &Health), (With<Player>, With<Dead>)>,
    enemies: Query<Entity, With<Enemy>>,
) {
    let Ok((entity, health)) = player.single() else {
        return;
    };
    if !intent.restart {
        return;
    }
    for enemy in &enemies {
        commands.entity(enemy).despawn();
    }
    commands
        .entity(entity)
        .remove::<(Dead, LastPosition)>()
        .insert((
            Player::default(),
            Abilities::default(),
            Health::full(health.max),
            Reaction::default(),
            Transform::from_translation(PLAYER_START),
        ));
    // Cancela um reaparecimento pendente para não criar dois inimigos.
    *spawner = Spawner::default();
    spawn_enemy(&mut commands, 0);
}
