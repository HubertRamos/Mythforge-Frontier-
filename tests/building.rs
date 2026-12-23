//! Fluxo de hotbar, combate e construção, sem janela.
use std::time::Duration;

use bevy::{prelude::*, time::TimeUpdateStrategy};
use mythforge_frontier::{
    LogicPlugin,
    abilities::Abilities,
    building::*,
    common::*,
    config::*,
    enemy::Enemy,
    inventory::*,
    player::{Intent, Player},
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

fn set_pos(app: &mut App, e: Entity, x: f32, z: f32) {
    // Teleporte: sem a posição anterior, a colisão não "varre" o caminho.
    app.world_mut()
        .entity_mut(e)
        .remove::<mythforge_frontier::player::LastPosition>()
        .get_mut::<Transform>()
        .unwrap()
        .translation = Vec3::new(x, 0.0, z);
}

fn pos(app: &App, e: Entity) -> Vec3 {
    app.world().get::<Transform>(e).unwrap().translation
}

fn structures(app: &mut App) -> Vec<Structure> {
    app.world_mut()
        .query::<&Structure>()
        .iter(app.world())
        .copied()
        .collect()
}

fn count(app: &App, kind: PieceKind) -> u32 {
    app.world()
        .resource::<Inventory>()
        .count(ItemKind::Piece(kind))
}

fn build(app: &App) -> &BuildState {
    app.world().resource::<BuildState>()
}

/// Aponta o cursor para (x, z) no plano da peça e devolve a validação da prévia.
fn aim(app: &mut App, kind: PieceKind, x: f32, z: f32, click: bool) -> Result<(), &'static str> {
    app.world_mut().resource_mut::<BuildState>().assign(0, kind);
    let h = if kind.is_upper() { UPPER } else { FLOOR };
    press(app, |i| {
        i.use_slot = Some(0);
        i.aim = Some(Vec3::new(x - h, 0.0, z - h));
    });
    let check = build(app).preview.expect("sem prévia").check;
    if click {
        press(app, |i| {
            i.attack = true;
            i.aim = Some(Vec3::new(x - h, 0.0, z - h));
        });
    }
    check
}

fn place(app: &mut App, kind: PieceKind, x: f32, z: f32) {
    let before = count(app, kind);
    assert_eq!(aim(app, kind, x, z, true), Ok(()), "{kind:?} em ({x}, {z})");
    app.update();
    assert_eq!(count(app, kind), before - 1, "consumo de {kind:?}");
}

fn builder() -> App {
    let mut app = game();
    press(&mut app, |i| i.toggle_build = true);
    assert!(build(&app).active);
    app
}

#[test]
fn key_seven_toggles_and_inventory_stays_intact() {
    let mut app = game();
    press(&mut app, |i| i.use_slot = Some(2));
    let before = app.world().resource::<Inventory>().slots;
    press(&mut app, |i| i.toggle_build = true);
    assert!(build(&app).active);
    press(&mut app, |i| i.use_slot = Some(1));
    assert_eq!(build(&app).selected, 1);
    assert_eq!(build(&app).piece(), Some(PieceKind::Wall));
    press(&mut app, |i| i.toggle_build = true);
    assert!(!build(&app).active && build(&app).preview.is_none());
    let inventory = app.world().resource::<Inventory>();
    assert_eq!(inventory.active, 2, "slot anterior restaurado");
    assert_eq!(inventory.slots, before);
}

#[test]
fn pieces_never_enter_the_normal_hotbar() {
    let mut inventory = Inventory::default();
    let before = inventory.slots;
    inventory.move_item(9, 3); // peça para slot vazio
    inventory.move_item(9, 0); // troca com poção
    inventory.move_item(0, 9); // troca no sentido inverso
    assert_eq!(inventory.slots, before);
    inventory.slots[9] = None;
    assert!(inventory.add(ItemKind::Piece(PieceKind::Foundation), 1));
    assert!(
        inventory.slots[..HOTBAR]
            .iter()
            .flatten()
            .all(|s| !s.kind.is_piece())
    );
}

#[test]
fn dragging_a_piece_fills_the_build_hotbar() {
    let mut inventory = Inventory::default();
    let mut state = BuildState::default();
    let slot = inventory
        .slots
        .iter()
        .position(|s| s.is_some_and(|s| s.kind == ItemKind::Piece(PieceKind::Slope)))
        .unwrap();
    inventory.dragging = Some(slot);
    inventory.assign_build(1, &mut state);
    assert_eq!(state.bar[1], Some(PieceKind::Slope));
}

#[test]
fn sword_and_fists_use_their_own_attacks() {
    for (slot, expected) in [(2, SWORD_COMBO[0].damage), (3, COMBO[0].damage)] {
        let mut app = game();
        let (p, e) = (player(&mut app), enemy(&mut app));
        let at = pos(&app, p);
        set_pos(&mut app, e, at.x - 1.3, at.z);
        app.world_mut().get_mut::<Enemy>(e).unwrap().cooldown = 100.0;
        press(&mut app, |i| i.use_slot = Some(slot));
        press(&mut app, |i| i.attack = true);
        run(&mut app, 0.6);
        assert_eq!(
            ENEMY_HP - app.world().get::<Health>(e).unwrap().current,
            expected
        );
    }
}

#[test]
fn builder_mode_blocks_attacks_and_abilities() {
    let mut app = builder();
    let (p, e) = (player(&mut app), enemy(&mut app));
    let at = pos(&app, p);
    set_pos(&mut app, e, at.x - 1.3, at.z);
    app.world_mut().get_mut::<Enemy>(e).unwrap().cooldown = 100.0;
    press(&mut app, |i| {
        i.attack = true;
        i.ability = [true; 3];
    });
    run(&mut app, 1.0);
    assert_eq!(app.world().get::<Health>(e).unwrap().current, ENEMY_HP);
    assert_eq!(app.world().get::<Abilities>(p).unwrap().cooldown, [0.0; 3]);
    assert!(
        app.world()
            .get::<Player>(p)
            .unwrap()
            .combo
            .current
            .is_none()
    );
}

#[test]
fn placement_rules() {
    let mut app = builder();
    use PieceKind::*;
    assert_eq!(
        aim(&mut app, Wall, 1.5, 0.05, false),
        Err("Precisa de uma fundação")
    );
    assert_eq!(
        aim(&mut app, Door, 1.5, 0.05, false),
        Err("Precisa de um batente")
    );
    assert_eq!(
        aim(&mut app, Ceiling, 1.5, 1.5, false),
        Err("Sem sustentação")
    );
    assert_eq!(
        aim(&mut app, Foundation, 4.5, 4.5, false),
        Err("Há alguém no caminho")
    );
    assert_eq!(
        aim(&mut app, Foundation, -10.5, -10.5, false),
        Err("Longe demais")
    );
    assert_eq!(
        aim(&mut app, Foundation, 13.0, 4.0, false),
        Err("Fora da arena")
    );
    place(&mut app, Foundation, 1.5, 1.5);
    assert_eq!(
        aim(&mut app, Foundation, 1.5, 1.5, true),
        Err("Espaço ocupado")
    );
    assert_eq!(structures(&mut app).len(), 1);
    assert_eq!(count(&app, Foundation), 8);
}

#[test]
fn no_stock_no_building() {
    let mut app = builder();
    {
        let mut inventory = app.world_mut().resource_mut::<Inventory>();
        while inventory.consume(ItemKind::Piece(PieceKind::Foundation)) {}
    }
    assert_eq!(
        aim(&mut app, PieceKind::Foundation, 1.5, 1.5, true),
        Err("Sem peças no inventário")
    );
    app.update();
    assert!(structures(&mut app).is_empty());
}

#[test]
fn rotation_changes_the_piece() {
    let mut app = builder();
    press(&mut app, |i| i.rotate = true);
    assert_eq!(build(&app).rot, 1);
    place(&mut app, PieceKind::Foundation, 1.5, 1.5);
    let piece = structures(&mut app)[0];
    assert_eq!(piece.rot, 1);
    assert!(piece.yaw() != 0.0);
}

#[test]
fn full_house_door_and_collision() {
    use PieceKind::*;
    let mut app = builder();
    place(&mut app, Foundation, 1.5, 1.5);
    place(&mut app, Wall, 1.5, 0.05);
    place(&mut app, WindowWall, 0.05, 1.5);
    place(&mut app, Wall, 2.95, 1.5);
    place(&mut app, Doorway, 1.5, 2.95);
    place(&mut app, Door, 1.5, 2.95);
    place(&mut app, Pillar, 0.0, 0.0);
    place(&mut app, Ceiling, 1.5, 1.5);
    press(&mut app, |i| i.toggle_build = true);

    let p = player(&mut app);
    let e = enemy(&mut app);
    set_pos(&mut app, e, -10.0, 10.0);
    set_pos(&mut app, p, 1.5, 4.5);
    app.update();
    // Movimento (1, 1) na tela é -Z no mundo: em direção à porta.
    let walk = |app: &mut App| {
        for _ in 0..60 {
            press(app, |i| i.movement = Vec2::ONE);
        }
    };
    walk(&mut app);
    assert!(
        pos(&app, p).z > 3.6,
        "porta fechada deixou passar: {}",
        pos(&app, p)
    );
    press(&mut app, |i| i.interact = true);
    assert!(
        structures(&mut app)
            .iter()
            .any(|s| s.kind == Door && s.open)
    );
    walk(&mut app);
    let inside = pos(&app, p);
    assert!(inside.z < 2.0, "não entrou: {inside}");
    assert!(inside.z > 0.6, "atravessou a parede do fundo: {inside}");
    assert_eq!(inside.y, FLOOR, "não subiu na fundação");
}

#[test]
fn walls_stop_dash_and_enemy_hits() {
    let mut app = builder();
    place(&mut app, PieceKind::Foundation, 1.5, 1.5);
    place(&mut app, PieceKind::Wall, 1.5, 2.95);
    press(&mut app, |i| i.toggle_build = true);
    let (p, e) = (player(&mut app), enemy(&mut app));
    set_pos(&mut app, p, 1.5, 3.8);
    set_pos(&mut app, e, 1.5, 2.2);
    app.update();
    run(&mut app, 3.0);
    assert_eq!(app.world().get::<Health>(p).unwrap().current, PLAYER_HP);
    press(&mut app, |i| {
        i.ability[0] = true;
        i.aim = Some(Vec3::new(1.5, 0.0, -5.0));
    });
    run(&mut app, 0.5);
    assert!(
        pos(&app, p).z > 3.6,
        "investida atravessou: {}",
        pos(&app, p)
    );
}

#[test]
fn roofs_and_gables() {
    use PieceKind::*;
    let mut app = builder();
    place(&mut app, Foundation, 1.5, 1.5);
    place(&mut app, Foundation, 4.5, -1.5);
    place(&mut app, Foundation, 1.5, -1.5);
    place(&mut app, Wall, 0.05, 1.5);
    place(&mut app, Wall, 0.05, -1.5);
    place(&mut app, Wall, 2.95, -1.5);
    place(&mut app, Slope, 1.5, 1.5);
    // Ponta sul do primeiro módulo "/".
    place(&mut app, Gable, 1.5, 2.95);
    assert!(
        !structures(&mut app)
            .iter()
            .any(|s| s.kind == Gable && s.small)
    );
    place(&mut app, DoubleSlope, 1.5, -1.5);
    // Ponta do teto /\ (aresta norte da célula): triângulo pequeno.
    place(&mut app, Gable, 1.5, -2.95);
    assert!(
        structures(&mut app)
            .iter()
            .any(|s| s.kind == Gable && s.small)
    );
    // Dois módulos lado a lado na aresta sul.
    place(&mut app, Slope, 4.5, -1.5);
    place(&mut app, DoubleGable, 3.3, 0.05);
    assert!(
        structures(&mut app)
            .iter()
            .any(|s| s.anchor == Anchor::Span(IVec2::ZERO, mythforge_frontier::building::Axis::X))
    );
    assert_eq!(
        aim(&mut app, Gable, 4.5, 0.05, false),
        Err("Espaço ocupado")
    );
}
