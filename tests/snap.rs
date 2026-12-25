//! Motor de encaixe: posições, rotações e regras estruturais, sem ECS.
use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;
use mythforge_frontier::building::{
    PieceKind::*,
    catalog::{self, Layout, PieceDef, RotationMode, SocketDef, SocketType},
    snap::{self, Placed, Pose},
    *,
};

type World = Vec<(u64, Structure)>;

fn world(pieces: &[(PieceKind, Vec3, f32)]) -> World {
    pieces
        .iter()
        .enumerate()
        .map(|(i, &(kind, pos, yaw))| (i as u64 + 1, Structure::new(kind, pos, yaw)))
        .collect()
}

/// Ponto do chão que faz o cursor passar por `target`.
fn ground(target: Vec3) -> Vec3 {
    target - Vec3::splat(target.y)
}

fn aim(kind: PieceKind, target: Vec3, turns: u8, world: &World) -> Preview {
    plan(kind, ground(target), turns, false, world, &[])
}

fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn local(yaw: f32, x: f32, y: f32, z: f32) -> Vec3 {
    Pose {
        pos: Vec3::ZERO,
        yaw,
    }
    .point(at(x, y, z))
}

#[track_caller]
fn same(preview: &Preview, pos: Vec3, yaw: f32) {
    assert!(
        preview.piece.pos.distance(pos) < 1e-3,
        "posição {} != {pos}",
        preview.piece.pos
    );
    assert!(
        snap::wrap(preview.piece.yaw - yaw).abs() < 1e-3,
        "yaw {} != {yaw}",
        preview.piece.yaw
    );
}

const YAWS: [f32; 4] = [0.0, FRAC_PI_2, PI, -FRAC_PI_2];

fn base(yaw: f32) -> World {
    world(&[(Foundation, Vec3::ZERO, yaw)])
}

#[test]
fn foundation_is_continuous_without_hosts() {
    let p = aim(Foundation, at(1.13, 0.0, -2.71), 0, &vec![]);
    assert!(p.snap.is_none());
    assert_eq!(p.check, Ok(()));
    same(&p, at(1.13, 0.0, -2.71), 0.0);
}

#[test]
fn adjacent_foundations_on_every_side_and_rotation() {
    for yaw in YAWS.into_iter().chain([0.3]) {
        for (x, z) in [(0.0, -3.0), (0.0, 3.0), (3.0, 0.0), (-3.0, 0.0)] {
            let target = local(yaw, x, 0.0, z);
            let p = aim(Foundation, target + at(0.3, 0.0, 0.2), 0, &base(yaw));
            assert_eq!(p.check, Ok(()));
            same(&p, target, yaw);
        }
    }
}

#[test]
fn walls_on_all_four_edges_of_rotated_foundations() {
    // (borda local, rotação local do socket)
    let edges = [
        ((0.0, -1.5), 0.0),
        ((0.0, 1.5), PI),
        ((1.5, 0.0), -FRAC_PI_2),
        ((-1.5, 0.0), FRAC_PI_2),
    ];
    for yaw in YAWS {
        for ((x, z), socket_yaw) in edges {
            for kind in [Wall, WindowWall, Doorway] {
                // Mira um pouco para dentro da fundação, sobre o topo dela.
                let target = local(yaw, x * 0.8, FLOOR, z * 0.8);
                let p = aim(kind, target, 0, &base(yaw));
                assert_eq!(p.check, Ok(()), "{kind:?} {yaw} {x} {z}");
                same(&p, local(yaw, x, FLOOR, z), yaw + socket_yaw);
                let flipped = aim(kind, target, 1, &base(yaw));
                same(&flipped, p.piece.pos, p.piece.yaw + PI);
            }
        }
    }
}

#[test]
fn pillars_on_corners_rotate_by_quarters() {
    for yaw in YAWS {
        for (x, z) in [(-1.5, -1.5), (1.5, -1.5), (-1.5, 1.5), (1.5, 1.5)] {
            for turns in 0..4 {
                let p = aim(
                    Pillar,
                    local(yaw, x * 0.9, FLOOR, z * 0.9),
                    turns,
                    &base(yaw),
                );
                assert_eq!(p.check, Ok(()));
                same(
                    &p,
                    local(yaw, x, FLOOR, z),
                    yaw + f32::from(turns) * FRAC_PI_2,
                );
            }
        }
    }
}

#[test]
fn door_fits_only_in_the_doorway() {
    for yaw in YAWS {
        let pos = at(0.0, FLOOR, -1.5);
        let mut w = base(0.0);
        w.push((2, Structure::new(Doorway, pos, yaw)));
        let p = aim(Door, pos + local(yaw, 0.9, 1.0, 0.0), 0, &w);
        assert_eq!(p.check, Ok(()));
        same(&p, pos, yaw);
        assert_eq!(p.snap.unwrap().socket, "door_slot");
        w.push((3, p.piece));
        let again = aim(Door, pos + local(yaw, 0.9, 1.0, 0.0), 0, &w);
        assert!(again.check.is_err(), "porta duplicada");
    }
    let mut w = base(0.0);
    w.push((2, Structure::new(Wall, at(0.0, FLOOR, -1.5), 0.0)));
    let p = aim(Door, at(0.0, 1.0, -1.5), 0, &w);
    assert!(p.snap.is_none());
    assert_eq!(p.check, Err("Precisa de um batente"));
}

#[test]
fn hit_structure_wins_between_shared_sockets() {
    // As duas fundações oferecem a mesma borda em x = 1,5, com rotações opostas.
    let w = world(&[
        (Foundation, Vec3::ZERO, 0.0),
        (Foundation, at(3.0, 0.0, 0.0), 0.0),
    ]);
    let left = aim(Wall, at(1.2, FLOOR, 0.0), 0, &w);
    let right = aim(Wall, at(1.8, FLOOR, 0.0), 0, &w);
    assert_eq!(left.snap.unwrap().host, 1);
    assert_eq!(right.snap.unwrap().host, 2);
    same(&left, at(1.5, FLOOR, 0.0), -FRAC_PI_2);
    same(&right, at(1.5, FLOOR, 0.0), FRAC_PI_2);
}

#[test]
fn selection_is_stable_near_many_candidates() {
    let mut w = world(&[
        (Foundation, Vec3::ZERO, 0.0),
        (Foundation, at(3.0, 0.0, 0.0), 0.0),
        (Foundation, at(0.0, 0.0, 3.0), 0.0),
        (Foundation, at(3.0, 0.0, 3.0), 0.0),
    ]);
    let sweep = |w: &World| -> Vec<(u64, &'static str)> {
        (0..=60)
            .map(|i| {
                let target = at(1.2 + i as f32 * 0.01, FLOOR, 0.4);
                let c = aim(Wall, target, 0, w).snap.unwrap();
                (c.host, c.socket)
            })
            .collect()
    };
    let first = sweep(&w);
    let changes = first.windows(2).filter(|p| p[0] != p[1]).count();
    assert!(changes <= 1, "oscilou: {first:?}");
    w.reverse();
    assert_eq!(first, sweep(&w), "a ordem da consulta não pode importar");
}

#[test]
fn incompatible_sockets_are_ignored() {
    // Uma fundação não tem socket para porta, telhado ou triângulo.
    for kind in [Door, Slope, DoubleSlope, Gable] {
        let p = aim(kind, at(0.0, FLOOR, -1.4), 0, &base(0.0));
        assert!(p.snap.is_none(), "{kind:?}");
    }
}

#[test]
fn occupied_socket_is_skipped_and_duplicates_rejected() {
    let mut w = base(0.0);
    let first = aim(Wall, at(0.0, FLOOR, -1.2), 0, &w);
    w.push((2, first.piece));
    let (check, _) = validate(&first.piece, true, &w, &[]);
    assert_eq!(check, Err("Espaço ocupado"));
    let next = aim(Wall, at(0.0, FLOOR, -1.2), 0, &w);
    if let Some(c) = next.snap {
        assert!(c.pose.pos.distance(first.piece.pos) > 0.3);
    }
}

#[test]
fn free_mode_has_no_magnet_but_keeps_support_rules() {
    let w = base(0.0);
    let p = plan(Wall, ground(at(0.2, FLOOR, -1.3)), 0, true, &w, &[]);
    assert!(p.snap.is_none());
    same(&p, at(0.2, FLOOR, -1.3), 0.0);
    assert_eq!(p.check, Ok(()));
    let turned = plan(Wall, ground(at(0.2, FLOOR, -1.3)), 3, true, &w, &[]);
    same(&turned, at(0.2, FLOOR, -1.3), 3.0 * FREE_STEP);
    for kind in [Ceiling, Slope, DoubleSlope, Gable, DoubleGable] {
        let p = plan(kind, at(6.0, 0.0, 6.0), 0, true, &w, &[]);
        assert_eq!(p.check, Err("Sem sustentação"), "{kind:?}");
    }
    // Peça suspensa construída à mão também é recusada.
    let floating = Structure::new(Wall, at(6.0, 2.0, 6.0), 0.0);
    assert_eq!(
        validate(&floating, false, &w, &[]).0,
        Err("Sem sustentação")
    );
}

#[test]
fn vertical_stacking_with_and_without_a_floor() {
    for yaw in YAWS {
        let pos = local(yaw, 0.0, FLOOR, -1.5);
        let mut w = base(yaw);
        w.push((2, Structure::new(Wall, pos, yaw)));
        // Mirar a parte de cima da parede escolhe o socket do topo.
        let up = aim(Wall, pos + local(yaw, 0.0, 2.6, 0.0), 0, &w);
        assert_eq!(up.check, Ok(()));
        same(&up, pos + Vec3::Y * WALL_HEIGHT, yaw);

        let deck = aim(Ceiling, pos + local(yaw, 0.0, 2.8, 0.0), 0, &w);
        assert_eq!(deck.check, Ok(()));
        assert!((deck.piece.pos.y - UPPER).abs() < 1e-3);
        w.push((3, deck.piece));
        // Com o piso, a parede de cima apoia na borda dele.
        let edge = deck.piece.pos + local(deck.piece.yaw, 0.0, FLOOR, -1.4);
        let second = aim(Wall, edge, 0, &w);
        assert_eq!(second.check, Ok(()));
        assert!((second.piece.pos.y - (UPPER + FLOOR)).abs() < 1e-3);
    }
}

#[test]
fn floors_lose_stability_away_from_their_supports() {
    let mut w = base(0.0);
    w.push((2, Structure::new(Wall, at(0.0, FLOOR, -1.5), 0.0)));
    for i in 0..5 {
        let floor = Structure::new(Ceiling, at(i as f32 * CELL, UPPER, 0.0), 0.0);
        let check = validate(&floor, true, &w, &[]).0;
        assert_eq!(check.is_ok(), i < 3, "vão {i}: {check:?}");
        w.push((3 + i, floor));
    }
}

#[test]
fn every_rotation_mode() {
    let p = |turns| aim(Wall, at(0.0, FLOOR, -1.2), turns, &base(0.0)).piece.yaw;
    assert!((snap::wrap(p(1) - p(0)).abs() - PI).abs() < 1e-4);
    let q = |turns| {
        aim(Foundation, at(3.0, 0.0, 0.0), turns, &base(0.0))
            .piece
            .yaw
    };
    for turns in 0..4 {
        assert!(snap::wrap(q(turns) - f32::from(turns) * FRAC_PI_2).abs() < 1e-4);
    }
    static LOCKED: [SocketDef; 1] = [SocketDef {
        id: "fixo",
        socket_type: SocketType::WallFacade,
        accepts: &[Wall],
        pos: Vec3::ZERO,
        yaw: 0.5,
        provides_support: true,
        rotation: RotationMode::Locked,
        span: 1,
    }];
    let host = PieceDef {
        sockets: &LOCKED,
        ..*catalog::def(Foundation)
    };
    let placed = [host_at(1, Vec3::ZERO, 0.2, &host)];
    for turns in 0..4 {
        let c = snap::find(catalog::def(Wall), Vec3::ZERO, None, turns, &placed).unwrap();
        assert!((c.pose.yaw - 0.7).abs() < 1e-4);
    }
}

fn host_at(id: u64, pos: Vec3, yaw: f32, def: &PieceDef) -> Placed<'_> {
    Placed {
        id,
        pose: Pose { pos, yaw },
        def,
    }
}

// Nenhuma peça do jogo ocupa vários vãos ainda: estas existem só nos testes.
static TWO: [Vec2; 2] = [Vec2::new(-1.5, 0.0), Vec2::new(1.5, 0.0)];
static THREE: [Vec2; 3] = [
    Vec2::new(-3.0, 0.0),
    Vec2::new(0.0, 0.0),
    Vec2::new(3.0, 0.0),
];
static FOUR: [Vec2; 4] = [
    Vec2::new(-1.5, -1.5),
    Vec2::new(1.5, -1.5),
    Vec2::new(-1.5, 1.5),
    Vec2::new(1.5, 1.5),
];

fn wide(anchors: &'static [Vec2], kind: PieceKind, layout: Layout) -> PieceDef {
    PieceDef {
        anchors,
        layout: Some(layout),
        size: at(6.0, 3.0, 0.5),
        ..*catalog::def(kind)
    }
}

#[test]
fn wide_walls_need_every_support() {
    let found = catalog::def(Foundation);
    for (anchors, bays) in [(&TWO[..], 2), (&THREE[..], 3)] {
        let def = wide(anchors, Wall, Layout::EdgeLinear);
        for yaw in YAWS {
            let start = -(bays as f32 - 1.0) * 1.5;
            let row: Vec<Placed> = (0..bays)
                .map(|i| {
                    let pos = local(yaw, start + i as f32 * CELL, 0.0, 0.0);
                    host_at(i as u64 + 1, pos, yaw, found)
                })
                .collect();
            let target = local(yaw, 0.0, FLOOR, -1.5);
            let full = snap::find(&def, target, None, 0, &row).unwrap();
            let anchors = full.anchors.unwrap();
            assert_eq!((anchors.matched, anchors.required), (bays, bays));
            assert!(full.pose.pos.distance(target) < 1e-3, "{}", full.pose.pos);
            assert!(snap::colinear(full.pose.yaw, yaw));

            let hosts = snap::anchor_hosts(&def, full.pose, &row, false);
            let mut unique = hosts.clone();
            unique.dedup();
            assert_eq!(unique.len(), bays, "socket reutilizado");

            let missing = &row[1..];
            let partial = snap::find(&def, target, None, 0, missing).unwrap();
            assert!(!partial.anchors.unwrap().complete());
            assert!(!rules::free_anchors(&def, full.pose, missing).complete());
            assert!(rules::free_anchors(&def, full.pose, &row).complete());
        }
    }
}

#[test]
fn two_by_two_grid_and_full_span_socket() {
    let found = catalog::def(Foundation);
    let grid: Vec<Placed> = FOUR
        .iter()
        .enumerate()
        .map(|(i, a)| host_at(i as u64 + 1, at(a.x, 0.0, a.y), 0.0, found))
        .collect();
    let slab = wide(&FOUR, Ceiling, Layout::BayGrid);
    let pose = Pose {
        pos: Vec3::ZERO,
        yaw: 0.0,
    };
    assert!(rules::free_anchors(&slab, pose, &grid).complete());
    assert!(!rules::free_anchors(&slab, pose, &grid[..1]).complete());

    static SPAN: [SocketDef; 1] = [SocketDef {
        id: "vao_inteiro",
        socket_type: SocketType::WallFacade,
        accepts: &[Wall],
        pos: Vec3::new(0.0, 2.0, 0.0),
        yaw: 0.0,
        provides_support: true,
        rotation: RotationMode::Locked,
        span: 2,
    }];
    let host = PieceDef {
        sockets: &SPAN,
        anchors: &TWO,
        ..*found
    };
    let awning = wide(&TWO, Wall, Layout::FacadeLinear);
    let placed = [host_at(1, Vec3::ZERO, 0.0, &host)];
    let c = snap::find(&awning, at(0.0, 2.0, 0.0), None, 0, &placed).unwrap();
    assert!(c.anchors.unwrap().complete());
    assert_eq!(c.pose.pos, at(0.0, 2.0, 0.0));
}
