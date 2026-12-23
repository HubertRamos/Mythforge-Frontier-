//! Roda a lógica real do jogo sem janela, GPU ou áudio, com passo de tempo fixo.
use std::time::Duration;

use bevy::{prelude::*, time::TimeUpdateStrategy};
use mythforge_frontier::{
    LogicPlugin,
    abilities::Abilities,
    common::*,
    config::*,
    enemy::Enemy,
    inventory::{Inventory, InventoryOpen},
    player::{Intent, Player, screen_to_world},
    progression::Progression,
};

fn game() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, LogicPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            20,
        )));
    app.update();
    app.update();
    app
}

fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / 0.02).ceil() as u32 {
        app.update();
    }
}

fn press(app: &mut App, set: impl FnOnce(&mut Intent)) {
    set(&mut app.world_mut().resource_mut::<Intent>());
    app.update();
}

fn player(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<Player>>()
        .single(app.world())
        .unwrap()
}

fn enemy(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<Enemy>>()
        .single(app.world())
        .unwrap()
}

fn hp(app: &App, entity: Entity) -> f32 {
    app.world().get::<Health>(entity).unwrap().current
}

fn pos(app: &App, entity: Entity) -> Vec3 {
    app.world().get::<Transform>(entity).unwrap().translation
}

/// Põe o inimigo a `distance` do jogador e o impede de atacar.
fn place_enemy(app: &mut App, distance: f32) -> (Entity, Entity) {
    let (p, e) = (player(app), enemy(app));
    let at = pos(app, p) - Vec3::X * distance;
    app.world_mut().get_mut::<Transform>(e).unwrap().translation = at;
    app.world_mut().get_mut::<Enemy>(e).unwrap().cooldown = 100.0;
    (p, e)
}

#[test]
fn wasd_follows_camera_and_respects_walls() {
    let mut app = game();
    let p = player(&mut app);
    let start = pos(&app, p);
    press(&mut app, |i| i.movement = Vec2::Y);
    let moved = pos(&app, p) - start;
    assert!(moved.dot(screen_to_world(Vec2::Y)) > 0.05, "{moved}");
    for _ in 0..600 {
        press(&mut app, |i| i.movement = Vec2::X);
    }
    let end = pos(&app, p);
    assert!(end.x.abs() <= ARENA_HALF && end.z.abs() <= ARENA_HALF);
}

#[test]
fn combo_deals_each_hit_exactly_once() {
    let mut app = game();
    let (_, e) = place_enemy(&mut app, 1.3);
    let mut damage = Vec::new();
    for _ in 0..3 {
        let before = hp(&app, e);
        press(&mut app, |i| i.attack = true);
        run(&mut app, 0.45);
        damage.push(before - hp(&app, e));
        // mantém o alvo no alcance apesar do empurrão
        place_enemy(&mut app, 1.3);
    }
    run(&mut app, 0.4);
    assert_eq!(damage[..2], [COMBO[0].damage, COMBO[1].damage]);
    assert_eq!(
        ENEMY_HP - hp(&app, e),
        COMBO.iter().map(|a| a.damage).sum::<f32>()
    );
}

#[test]
fn no_damage_without_attack_or_out_of_range() {
    let mut app = game();
    let (_, e) = place_enemy(&mut app, 1.0);
    run(&mut app, 1.0);
    assert_eq!(hp(&app, e), ENEMY_HP);
    place_enemy(&mut app, 6.0);
    press(&mut app, |i| i.attack = true);
    run(&mut app, 0.5);
    assert_eq!(hp(&app, e), ENEMY_HP);
}

#[test]
fn each_ability_hits_once_and_goes_on_cooldown() {
    for (slot, distance, damage) in [
        (0, 3.0, DASH_DAMAGE),
        (1, 2.5, SLAM_DAMAGE),
        (2, 6.0, BOLT_DAMAGE),
    ] {
        let mut app = game();
        let (p, e) = place_enemy(&mut app, distance);
        let aim = pos(&app, e);
        press(&mut app, |i| {
            i.ability[slot] = true;
            i.aim = Some(aim);
        });
        run(&mut app, 1.0);
        assert_eq!(ENEMY_HP - hp(&app, e), damage, "habilidade {slot}");
        assert!(app.world().get::<Abilities>(p).unwrap().cooldown[slot] > 0.0);
        press(&mut app, |i| i.ability[slot] = true);
        assert!(
            app.world().get::<Player>(p).unwrap().skill.is_none(),
            "ignorou a recarga"
        );
        let slowed = app.world().get::<Reaction>(e).unwrap().slow > 0.0;
        assert_eq!(slowed, slot == 2);
    }
}

#[test]
fn enemy_detects_chases_and_hurts_the_player() {
    let mut app = game();
    let (p, e) = (player(&mut app), enemy(&mut app));
    let start = pos(&app, e);
    run(&mut app, 0.5);
    assert_eq!(pos(&app, e), start, "longe demais para detectar");
    app.world_mut().get_mut::<Transform>(e).unwrap().translation = pos(&app, p) - Vec3::X * 6.0;
    run(&mut app, 4.0);
    assert!(flat_distance(pos(&app, p), pos(&app, e)) < 3.0);
    assert!(hp(&app, p) < PLAYER_HP);
}

#[test]
fn kill_gives_xp_once_then_respawns_and_levels_up() {
    let mut app = game();
    for kill in 1..=2 {
        let e = enemy(&mut app);
        app.world_mut().get_mut::<Health>(e).unwrap().current = 1.0;
        place_enemy(&mut app, 1.3);
        press(&mut app, |i| i.attack = true);
        run(&mut app, 1.0);
        let p = app.world().resource::<Progression>();
        assert_eq!((p.level, p.xp), if kill == 1 { (1, 60) } else { (2, 20) });
        run(&mut app, ENEMY_RESPAWN + 2.0);
    }
    let p = player(&mut app);
    assert_eq!(
        app.world().get::<Health>(p).unwrap().max,
        PLAYER_HP + HP_PER_LEVEL
    );
}

#[test]
fn death_then_restart() {
    let mut app = game();
    let (p, _) = place_enemy(&mut app, 1.3);
    app.world_mut().write_message(Hit {
        target: p,
        amount: 999.0,
        push: Vec3::ZERO,
        stagger: 0.0,
        slow: 0.0,
    });
    run(&mut app, 0.1);
    assert!(app.world().get::<Dead>(p).is_some());
    press(&mut app, |i| i.restart = true);
    run(&mut app, 0.1);
    assert!(app.world().get::<Dead>(p).is_none());
    assert_eq!(hp(&app, p), PLAYER_HP);
    enemy(&mut app);
}

#[test]
fn potion_heals_and_inventory_pauses_the_game() {
    let mut app = game();
    let p = player(&mut app);
    app.world_mut().get_mut::<Health>(p).unwrap().current = 40.0;
    press(&mut app, |i| i.use_slot = Some(0));
    assert_eq!(hp(&app, p), 75.0);
    assert_eq!(
        app.world().resource::<Inventory>().slots[0]
            .unwrap()
            .quantity,
        4
    );
    app.world_mut().resource_mut::<InventoryOpen>().0 = true;
    let start = pos(&app, p);
    press(&mut app, |i| i.movement = Vec2::Y);
    assert_eq!(pos(&app, p), start);
}

#[test]
fn keyboard_and_mouse_reach_the_game() {
    let mut app = game();
    app.init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>();
    let p = player(&mut app);
    let step = |app: &mut App| {
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
    };
    let key = |app: &mut App, code| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(code)
    };

    let start = pos(&app, p);
    key(&mut app, KeyCode::KeyW);
    step(&mut app);
    let moved = pos(&app, p) - start;
    assert!(moved.dot(screen_to_world(Vec2::Y)) > 0.05, "W não moveu");

    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    step(&mut app);
    assert!(
        app.world()
            .get::<Player>(p)
            .unwrap()
            .combo
            .current
            .is_some()
    );
    for (slot, code) in [KeyCode::KeyZ, KeyCode::KeyX, KeyCode::KeyC]
        .into_iter()
        .enumerate()
    {
        run(&mut app, 1.0);
        key(&mut app, code);
        step(&mut app);
        assert!(app.world().get::<Abilities>(p).unwrap().cooldown[slot] > 0.0);
    }
    key(&mut app, KeyCode::KeyE);
    step(&mut app);
    assert!(app.world().resource::<InventoryOpen>().0);
    key(&mut app, KeyCode::Escape);
    step(&mut app);
    assert!(!app.world().resource::<InventoryOpen>().0);
}
