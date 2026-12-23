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
    // O triângulo duplo agora ocupa apenas uma fundação (uma aresta de 3 m).
    place(&mut app, DoubleGable, 1.5, 0.05);
    assert!(
        structures(&mut app)
            .iter()
            .any(|s| s.kind == DoubleGable && matches!(s.anchor, Anchor::Edge(_, _)))
    );
    assert_eq!(
        aim(&mut app, Gable, 1.5, 0.05, false),
        Err("Espaço ocupado")
    );
}

#[test]
fn free_build_toggle_and_vertical_stacking() {
    let mut app = builder();
    assert!(!build(&app).free_snap, "snap automático começa ligado");
    press(&mut app, |i| i.toggle_free_build = true);
    assert!(build(&app).free_snap, "G desativa a assistência");
    press(&mut app, |i| i.toggle_free_build = true);
    assert!(!build(&app).free_snap, "G reativa a assistência");

    let foundation = Structure::new(PieceKind::Foundation, Anchor::Cell(IVec2::ZERO), 0);
    let ground_wall = Structure::new(
        PieceKind::Wall,
        Anchor::Edge(IVec2::ZERO, mythforge_frontier::building::Axis::X),
        0,
    );
    let upper_wall = Structure::new_at_level(
        PieceKind::Wall,
        Anchor::Edge(IVec2::ZERO, mythforge_frontier::building::Axis::X),
        0,
        1,
    );
    let ground_pillar = Structure::new(PieceKind::Pillar, Anchor::Corner(IVec2::ZERO), 0);
    let upper_pillar =
        Structure::new_at_level(PieceKind::Pillar, Anchor::Corner(IVec2::ZERO), 0, 1);
    let base = [foundation, ground_wall, ground_pillar];
    assert_eq!(validate(&upper_wall, &base, &[]), Ok(()));
    assert_eq!(validate(&upper_pillar, &base, &[]), Ok(()));
}

#[test]
fn double_gable_anchor_is_one_foundation_wide() {
    let anchor = snap(PieceKind::DoubleGable, Vec2::new(1.5, 0.0));
    assert!(matches!(anchor, Anchor::Edge(_, _)));
    assert!((anchor.center().x - 1.5).abs() < 0.01);
}

#[test]
fn foundation_uses_continuous_position_without_nearby_socket() {
    let mut app = builder();
    assert_eq!(
        aim(&mut app, PieceKind::Foundation, 1.1, 1.2, false),
        Ok(())
    );
    let preview = build(&app).preview.unwrap();
    match preview.piece.anchor {
        Anchor::World(point) => {
            assert!((point.x - 1.1).abs() < 0.001);
            assert!((point.y - 1.2).abs() < 0.001);
        }
        other => panic!("fallback automático alterou a posição: {other:?}"),
    }
}

#[test]
fn placement_selects_the_wall_level_above_the_aimed_wall() {
    use PieceKind::*;
    let mut app = builder();
    place(&mut app, Foundation, 1.5, 1.5);
    place(&mut app, Wall, 1.5, 0.05);

    app.world_mut().resource_mut::<BuildState>().assign(0, Wall);
    let target_height = FLOOR + WALL_HEIGHT;
    let ground_aim = Vec3::new(1.5 - target_height, 0.0, 0.05 - target_height);
    press(&mut app, |i| {
        i.use_slot = Some(0);
        i.aim = Some(ground_aim);
    });
    let preview = build(&app).preview.unwrap();
    assert_eq!(preview.check, Ok(()));
    assert_eq!(preview.piece.level, 1);

    press(&mut app, |i| {
        i.attack = true;
        i.aim = Some(ground_aim);
    });
    assert!(
        structures(&mut app)
            .iter()
            .any(|s| s.kind == Wall && s.level == 1)
    );
}

#[test]
fn free_mode_allows_independent_walls_without_defining_an_axis() {
    let mut app = builder();
    press(&mut app, |i| i.toggle_free_build = true);
    assert!(build(&app).free_snap);

    place(&mut app, PieceKind::Wall, 1.5, 0.05);
    let wall = structures(&mut app)
        .into_iter()
        .find(|s| s.kind == PieceKind::Wall)
        .unwrap();
    assert!(matches!(wall.anchor, Anchor::Free(_)));

    place(&mut app, PieceKind::Pillar, 2.0, 0.05);
    assert!(
        structures(&mut app)
            .iter()
            .any(|s| s.kind == PieceKind::Pillar)
    );
}

#[test]
fn pillar_auto_snaps_to_a_free_foundation_corner() {
    let mut app = builder();
    let p = player(&mut app);
    let e = enemy(&mut app);
    set_pos(&mut app, p, 2.5, 2.5);
    set_pos(&mut app, e, -10.0, 10.0);
    place(&mut app, PieceKind::Foundation, 6.0, 6.0);
    let foundation = structures(&mut app)
        .into_iter()
        .find(|s| s.kind == PieceKind::Foundation)
        .unwrap();
    let corner = foundation.anchor.center() + Vec2::splat(-CELL * 0.5);

    let check = aim(&mut app, PieceKind::Pillar, corner.x, corner.y, false);
    assert_eq!(check, Ok(()));
    let preview = build(&app).preview.unwrap();
    assert!(preview.piece.anchor.center().distance(corner) < 0.001);
}

#[test]
fn wall_snap_respects_the_rotation_of_a_free_foundation() {
    let mut app = builder();
    let p = player(&mut app);
    let e = enemy(&mut app);
    set_pos(&mut app, p, 2.5, 2.5);
    set_pos(&mut app, e, -10.0, 10.0);
    press(&mut app, |i| i.rotate = true);
    place(&mut app, PieceKind::Foundation, 6.0, 6.0);

    // A borda norte local, após 90°, fica no lado oeste do mundo.
    let check = aim(&mut app, PieceKind::Wall, 4.5, 6.0, false);
    assert_eq!(check, Ok(()));
    let preview = build(&app).preview.unwrap();
    assert!(preview.piece.anchor.center().distance(Vec2::new(4.5, 6.0)) < 0.001);
    assert_eq!(
        preview.piece.rot, 3,
        "R aplica a inversão de 180° do socket da parede"
    );
}

#[test]
fn adjacent_foundations_snap_edge_to_edge_without_grid_origin() {
    let mut app = builder();
    place(&mut app, PieceKind::Foundation, 1.1, 1.2);
    let check = aim(&mut app, PieceKind::Foundation, 4.1, 1.2, false);
    assert_eq!(check, Ok(()));
    let preview = build(&app).preview.unwrap();
    assert!(preview.piece.anchor.center().distance(Vec2::new(4.1, 1.2)) < 0.001);
    assert!(matches!(preview.piece.anchor, Anchor::World(_)));
}

#[test]
fn foundation_placed_freely_auto_snaps_wall_to_its_edge() {
    let mut app = builder();
    place(&mut app, PieceKind::Foundation, 1.1, 1.2);
    let foundation = structures(&mut app)
        .into_iter()
        .find(|s| s.kind == PieceKind::Foundation)
        .unwrap();
    let origin = foundation.anchor.center();

    // Mira para perto da borda: o snap automático alinha a parede sem G.
    press(&mut app, |i| {
        i.use_slot = Some(1);
        i.aim = Some(Vec3::new(origin.x + 0.5 - FLOOR, 0.0, origin.y - FLOOR));
    });
    let preview = build(&app).preview.unwrap();
    assert!(
        preview.check.is_ok(),
        "parede não encaixou: {:?}",
        preview.check
    );
    assert!((preview.piece.anchor.center().x - (origin.x + CELL * 0.5)).abs() < 0.001);
    assert!((preview.piece.anchor.center().y - origin.y).abs() < 0.001);
    assert_eq!(preview.piece.rot, 1);
}
