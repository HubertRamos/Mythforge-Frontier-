//! Construção modular: grade, encaixes, validação, colisão e consumo de peças.
use bevy::prelude::*;

use crate::{
    common::*,
    config::BODY_RADIUS,
    inventory::{Inventory, ItemKind},
    player::{Intent, Player},
};

/// Lado de uma fundação, em metros (12 voxels de 0,25).
pub const CELL: f32 = 3.0;
pub const FLOOR: f32 = 0.25;
pub const WALL_HEIGHT: f32 = 3.0;
/// Altura em que tetos e triângulos se apoiam.
pub const UPPER: f32 = FLOOR + WALL_HEIGHT;
pub const BUILD_REACH: f32 = 9.0;
pub const DOOR_REACH: f32 = 2.4;
/// Metade da largura do vão da porta.
const OPENING: f32 = 0.75;
const HALF_THICK: f32 = 0.25;
/// Células válidas em cada eixo (a arena vai de -12 a 12 m).
const CELLS: std::ops::Range<i32> = -4..4;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PieceKind {
    Foundation,
    Pillar,
    Wall,
    WindowWall,
    Doorway,
    Door,
    Ceiling,
    Slope,
    DoubleSlope,
    Gable,
    DoubleGable,
}

impl PieceKind {
    pub const ALL: [PieceKind; 11] = [
        Self::Foundation,
        Self::Pillar,
        Self::Wall,
        Self::WindowWall,
        Self::Doorway,
        Self::Door,
        Self::Ceiling,
        Self::Slope,
        Self::DoubleSlope,
        Self::Gable,
        Self::DoubleGable,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Foundation => "Fundação",
            Self::Pillar => "Pilar",
            Self::Wall => "Parede",
            Self::WindowWall => "Parede com Janela",
            Self::Doorway => "Batente de Porta",
            Self::Door => "Porta",
            Self::Ceiling => "Teto Reto",
            Self::Slope => "Teto Inclinado /",
            Self::DoubleSlope => "Teto Duplo /\\",
            Self::Gable => "Triângulo de Telhado",
            Self::DoubleGable => "Triângulo Duplo",
        }
    }

    pub fn is_wall(self) -> bool {
        matches!(self, Self::Wall | Self::WindowWall | Self::Doorway)
    }
    /// Teto ou telhado (ocupa uma célula no nível de cima).
    pub fn is_roof(self) -> bool {
        matches!(self, Self::Ceiling | Self::Slope | Self::DoubleSlope)
    }
    pub fn is_upper(self) -> bool {
        self.is_roof() || matches!(self, Self::Gable | Self::DoubleGable)
    }
}

/// Eixo ao longo do qual uma aresta da grade corre.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Axis {
    X,
    Z,
}

impl Axis {
    fn step(self) -> IVec2 {
        match self {
            Self::X => IVec2::X,
            Self::Z => IVec2::Y,
        }
    }
}

/// Onde a peça se encaixa. Os vetores são índices da grade (x, z).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Anchor {
    Cell(IVec2),
    Corner(IVec2),
    /// Aresta que começa no vértice dado.
    Edge(IVec2, Axis),
    /// Duas arestas seguidas a partir do vértice dado.
    Span(IVec2, Axis),
    /// Posição contínua com validação normal (fallback do snap automático).
    World(Vec2),
    /// Posição contínua sem assistência nem exigência de suporte (modo livre).
    Free(Vec2),
}

impl Anchor {
    /// Centro da peça no plano XZ, em metros.
    pub fn center(self) -> Vec2 {
        match self {
            Self::Cell(c) => (c.as_vec2() + 0.5) * CELL,
            Self::Corner(v) => v.as_vec2() * CELL,
            Self::Edge(v, axis) => (v.as_vec2() + axis.step().as_vec2() * 0.5) * CELL,
            Self::Span(v, axis) => (v + axis.step()).as_vec2() * CELL,
            Self::World(point) | Self::Free(point) => point,
        }
    }

    fn edges(self) -> Vec<(IVec2, Axis)> {
        match self {
            Self::Edge(v, a) => vec![(v, a)],
            Self::Span(v, a) => vec![(v, a), (v + a.step(), a)],
            Self::World(_) | Self::Free(_) => Vec::new(),
            _ => Vec::new(),
        }
    }

    fn inside_arena(self) -> bool {
        let cell = |c: IVec2| CELLS.contains(&c.x) && CELLS.contains(&c.y);
        let vertex = |v: IVec2| {
            (CELLS.start..=CELLS.end).contains(&v.x) && (CELLS.start..=CELLS.end).contains(&v.y)
        };
        match self {
            Self::Cell(c) => cell(c),
            Self::Corner(v) => vertex(v),
            Self::World(p) | Self::Free(p) => {
                p.abs().cmple(Vec2::splat(CELLS.end as f32 * CELL)).all()
            }
            _ => self
                .edges()
                .iter()
                .all(|(v, a)| vertex(*v) && vertex(*v + a.step())),
        }
    }
}

/// Converte o ponto sob o cursor no encaixe compatível com a peça.
pub fn snap(kind: PieceKind, point: Vec2) -> Anchor {
    let u = point / CELL;
    let edge = || {
        let off = (u - u.round()).abs();
        if off.x < off.y {
            (IVec2::new(u.x.round() as i32, u.y.floor() as i32), Axis::Z)
        } else {
            (IVec2::new(u.x.floor() as i32, u.y.round() as i32), Axis::X)
        }
    };
    match kind {
        PieceKind::Foundation | PieceKind::Ceiling | PieceKind::Slope | PieceKind::DoubleSlope => {
            Anchor::Cell(u.floor().as_ivec2())
        }
        PieceKind::Pillar => Anchor::Corner(u.round().as_ivec2()),
        _ => {
            let (v, axis) = edge();
            Anchor::Edge(v, axis)
        }
    }
}

/// Rotaciona uma coordenada local XZ conforme a orientação da estrutura.
fn rotate_local(point: Vec2, rot: u8) -> Vec2 {
    Mat2::from_angle(std::f32::consts::FRAC_PI_2 * f32::from(rot % 4)) * point
}

/// Procura sockets geométricos nas estruturas existentes. O ponto livre continua
/// sendo o fallback; o snap só intervém quando encontra uma conexão compatível.
pub fn find_auto_snap(
    kind: PieceKind,
    point: Vec2,
    requested_rot: u8,
    level: i32,
    all: &[Structure],
) -> Option<(Vec2, u8)> {
    let mut best: Option<(Vec2, u8, f32)> = None;
    let mut consider = |candidate: Vec2, rot: u8, radius: f32| {
        let distance = candidate.distance(point);
        if distance <= radius && best.is_none_or(|(_, _, score)| distance < score) {
            best = Some((candidate, rot % 4, distance));
        }
    };

    for host in all {
        let center = host.anchor.center();
        let host_rot = host.rot % 4;
        match kind {
            PieceKind::Foundation if host.kind == PieceKind::Foundation => {
                // Quatro sockets laterais: fundações vizinhas ficam encostadas,
                // mesmo quando a primeira foi posicionada fora da grade.
                for offset in [
                    Vec2::new(CELL, 0.0),
                    Vec2::new(-CELL, 0.0),
                    Vec2::new(0.0, CELL),
                    Vec2::new(0.0, -CELL),
                ] {
                    consider(
                        center + rotate_local(offset, host_rot),
                        host_rot.wrapping_add(requested_rot),
                        2.0,
                    );
                }
            }
            PieceKind::Wall | PieceKind::WindowWall | PieceKind::Doorway
                if host.kind == PieceKind::Foundation && level == 0 =>
            {
                // Quatro sockets de borda no topo da fundação.
                for (offset, edge_rot) in [
                    (Vec2::new(0.0, -CELL * 0.5), 0),
                    (Vec2::new(0.0, CELL * 0.5), 0),
                    (Vec2::new(-CELL * 0.5, 0.0), 1),
                    (Vec2::new(CELL * 0.5, 0.0), 1),
                ] {
                    consider(
                        center + rotate_local(offset, host_rot),
                        host_rot
                            .wrapping_add(edge_rot)
                            .wrapping_add((requested_rot % 2) * 2),
                        1.85,
                    );
                }
            }
            PieceKind::Wall | PieceKind::WindowWall | PieceKind::Doorway
                if host.kind.is_wall() && host.level + 1 == level =>
            {
                // Socket superior da parede: permite empilhar o próximo nível.
                consider(center, host.rot.wrapping_add((requested_rot % 2) * 2), 1.5);
            }
            PieceKind::Pillar if host.kind == PieceKind::Foundation && level == 0 => {
                // Quatro sockets de canto, alinhados à rotação da fundação.
                for offset in [
                    Vec2::new(-CELL * 0.5, -CELL * 0.5),
                    Vec2::new(CELL * 0.5, -CELL * 0.5),
                    Vec2::new(-CELL * 0.5, CELL * 0.5),
                    Vec2::new(CELL * 0.5, CELL * 0.5),
                ] {
                    consider(
                        center + rotate_local(offset, host_rot),
                        host_rot.wrapping_add(requested_rot),
                        1.55,
                    );
                }
            }
            PieceKind::Pillar if host.kind == PieceKind::Pillar && host.level + 1 == level => {
                consider(center, host.rot, 1.5);
            }
            PieceKind::Wall | PieceKind::WindowWall | PieceKind::Doorway
                if host.kind.is_wall() && host.level == level =>
            {
                let direction = rotate_local(Vec2::X, host.rot) * (CELL * 0.5);
                consider(
                    center + direction,
                    host.rot.wrapping_add((requested_rot % 2) * 2),
                    1.55,
                );
                consider(
                    center - direction,
                    host.rot.wrapping_add((requested_rot % 2) * 2),
                    1.55,
                );
            }
            PieceKind::Pillar if host.kind.is_wall() && host.level == level => {
                let direction = rotate_local(Vec2::X, host.rot) * (CELL * 0.5);
                consider(center + direction, host.rot, 1.55);
                consider(center - direction, host.rot, 1.55);
            }
            PieceKind::Door if host.kind == PieceKind::Doorway && host.level == level => {
                consider(center, host.rot.wrapping_add(requested_rot), 1.25);
            }
            // Tetos e telhados mantêm a grade modular já usada pelo protótipo.
            _ => {}
        }
    }

    best.map(|(position, rot, _)| (position, rot))
}

/// A câmera isométrica olha na direção (-1,-1,-1): o ponto do chão sob o cursor
/// deslocado em (h, h) é o ponto do plano de altura `h` sob o mesmo cursor.
pub fn aim_at_height(ground: Vec3, height: f32) -> Vec2 {
    ground.xz() + Vec2::splat(height)
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Structure {
    pub kind: PieceKind,
    pub anchor: Anchor,
    /// Quartos de volta.
    pub rot: u8,
    /// Nível vertical: 0 é o térreo; cada nível acrescenta uma altura de parede.
    pub level: i32,
    /// Só para portas.
    pub open: bool,
    /// Triângulo pequeno, que fecha a ponta de um teto /\.
    pub small: bool,
}

impl Structure {
    pub fn new(kind: PieceKind, anchor: Anchor, rot: u8) -> Self {
        Self {
            kind,
            anchor,
            rot,
            level: 0,
            open: false,
            small: false,
        }
    }

    pub fn new_at_level(kind: PieceKind, anchor: Anchor, rot: u8, level: i32) -> Self {
        Self {
            level,
            ..Self::new(kind, anchor, rot)
        }
    }

    pub fn yaw(&self) -> f32 {
        use std::f32::consts::{FRAC_PI_2, PI};
        if matches!(self.anchor, Anchor::Free(_) | Anchor::World(_)) {
            return -FRAC_PI_2 * f32::from(self.rot % 4);
        }
        match self.anchor {
            Anchor::Edge(_, axis) | Anchor::Span(_, axis) => {
                let base = if axis == Axis::Z { -FRAC_PI_2 } else { 0.0 };
                base + PI * f32::from(self.rot % 2)
            }
            _ => -FRAC_PI_2 * f32::from(self.rot),
        }
    }

    /// Caixas (plano XZ) que bloqueiam corpos, golpes e projéteis no térreo.
    pub fn solids(&self) -> Vec<Rect> {
        let c = self.anchor.center();
        let along = |axis: Axis, from: f32, to: f32| {
            let (a, t) = (axis.step().as_vec2(), Vec2::splat(HALF_THICK));
            let t = t * (Vec2::ONE - a);
            Rect::from_corners(c + a * from - t, c + a * to + t)
        };
        let half = CELL / 2.0;
        match (self.kind, self.anchor) {
            (PieceKind::Wall | PieceKind::WindowWall, Anchor::Edge(_, a)) => {
                vec![along(a, -half, half)]
            }
            (PieceKind::Doorway, Anchor::Edge(_, a)) => {
                vec![along(a, -half, -OPENING), along(a, OPENING, half)]
            }
            (PieceKind::Door, Anchor::Edge(_, a)) if !self.open => {
                vec![along(a, -OPENING, OPENING)]
            }
            (PieceKind::Pillar, _) => {
                vec![Rect::from_center_half_size(c, Vec2::splat(HALF_THICK))]
            }
            (PieceKind::Doorway, Anchor::Free(_) | Anchor::World(_)) => {
                let angle = self.yaw();
                let along = Vec2::new(angle.cos(), -angle.sin());
                let normal = Vec2::new(-along.y, along.x) * HALF_THICK;
                let half = along * (CELL / 2.0);
                vec![
                    Rect::from_corners(c - half - normal, c - along * OPENING + normal),
                    Rect::from_corners(c + along * OPENING - normal, c + half + normal),
                ]
            }
            (k, Anchor::Free(_) | Anchor::World(_))
                if (k.is_wall() && k != PieceKind::Doorway)
                    || (k == PieceKind::Door && !self.open) =>
            {
                let angle = self.yaw();
                let along = Vec2::new(angle.cos(), -angle.sin());
                let normal = Vec2::new(-along.y, along.x) * HALF_THICK;
                let half = along
                    * (if k == PieceKind::Door {
                        OPENING
                    } else {
                        CELL / 2.0
                    });
                vec![Rect::from_corners(c - half - normal, c + half + normal)]
            }
            _ => Vec::new(),
        }
    }
}

pub fn solids<'a>(structures: impl IntoIterator<Item = &'a Structure>) -> Vec<Rect> {
    // Colisões de movimento e combate são do nível térreo; paredes superiores
    // não devem bloquear o jogador que ainda está no chão.
    structures
        .into_iter()
        .filter(|s| s.level == 0)
        .flat_map(Structure::solids)
        .collect()
}

/// Empurra um círculo para fora das caixas.
fn push_out(mut p: Vec2, radius: f32, rects: &[Rect]) -> Vec2 {
    for _ in 0..2 {
        for r in rects {
            let closest = p.clamp(r.min, r.max);
            let delta = p - closest;
            if delta == Vec2::ZERO {
                // Centro dentro da caixa: sai pelo lado mais próximo.
                let exits = [
                    (p.x - r.min.x, Vec2::NEG_X),
                    (r.max.x - p.x, Vec2::X),
                    (p.y - r.min.y, Vec2::NEG_Y),
                    (r.max.y - p.y, Vec2::Y),
                ];
                let (depth, dir) = exits
                    .into_iter()
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap_or((0.0, Vec2::X));
                p += dir * (depth + radius);
            } else if delta.length_squared() < radius * radius {
                p = closest + delta.normalize() * radius;
            }
        }
    }
    p
}

/// Move em passos curtos, deslizando nas caixas: nem a investida atravessa paredes.
pub fn sweep(from: Vec2, to: Vec2, radius: f32, rects: &[Rect]) -> Vec2 {
    if rects.is_empty() {
        return to;
    }
    let steps = (from.distance(to) / 0.2).ceil().max(1.0);
    let delta = (to - from) / steps;
    let mut p = from;
    for _ in 0..steps as u32 {
        p = push_out(p + delta, radius, rects);
    }
    p
}

/// Há parede entre os dois pontos?
pub fn blocked(from: Vec3, to: Vec3, rects: &[Rect]) -> bool {
    if rects.is_empty() {
        return false;
    }
    let (a, b) = (from.xz(), to.xz());
    let steps = (a.distance(b) / 0.1).ceil().max(1.0) as u32;
    (0..=steps).any(|i| {
        let p = a.lerp(b, i as f32 / steps as f32);
        rects.iter().any(|r| r.contains(p))
    })
}

pub fn floor_height(at: Vec3, structures: &[Structure]) -> f32 {
    let on = structures.iter().any(|s| {
        if s.kind != PieceKind::Foundation {
            return false;
        }
        let local = Mat2::from_angle(-std::f32::consts::FRAC_PI_2 * f32::from(s.rot % 4))
            * (at.xz() - s.anchor.center());
        local.abs().cmple(Vec2::splat(CELL * 0.5)).all()
    });
    if on { FLOOR } else { 0.0 }
}

fn foundation_at(cell: IVec2, all: &[Structure]) -> bool {
    let center = Anchor::Cell(cell).center();
    all.iter()
        .any(|s| s.kind == PieceKind::Foundation && s.anchor.center().distance(center) < 0.12)
}

fn wall_on(edge: (IVec2, Axis), all: &[Structure], level: i32) -> bool {
    let center = Anchor::Edge(edge.0, edge.1).center();
    all.iter()
        .any(|s| s.kind.is_wall() && s.level == level && s.anchor.center().distance(center) < 0.12)
}

fn pillar_on(corner: IVec2, all: &[Structure], level: i32) -> bool {
    let center = Anchor::Corner(corner).center();
    all.iter().any(|s| {
        s.kind == PieceKind::Pillar && s.level == level && s.anchor.center().distance(center) < 0.12
    })
}

/// Células dos dois lados de uma aresta.
fn beside((v, axis): (IVec2, Axis)) -> [IVec2; 2] {
    let normal = match axis {
        Axis::X => IVec2::Y,
        Axis::Z => IVec2::X,
    };
    [v, v - normal]
}

/// Célula com parede numa borda ou pilar num canto.
fn held(cell: IVec2, all: &[Structure], level: i32) -> bool {
    let edges = [
        (cell, Axis::X),
        (cell + IVec2::Y, Axis::X),
        (cell, Axis::Z),
        (cell + IVec2::X, Axis::Z),
    ];
    let corners = [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE];
    edges.into_iter().any(|e| wall_on(e, all, level))
        || corners.into_iter().any(|c| pillar_on(cell + c, all, level))
}

fn roof_at(cell: IVec2, all: &[Structure]) -> Option<&Structure> {
    all.iter()
        .find(|s| s.kind.is_roof() && s.anchor == Anchor::Cell(cell))
}

/// Há um teto /\ cuja ponta cai nesta aresta?
pub fn needs_small_gable(anchor: Anchor, all: &[Structure]) -> bool {
    let Anchor::Edge(v, axis) = anchor else {
        return false;
    };
    // Cumeeira em Z (rot par) tem pontas em arestas X, e vice-versa.
    let ends = if axis == Axis::X { 0 } else { 1 };
    beside((v, axis)).into_iter().any(|c| {
        roof_at(c, all).is_some_and(|s| s.kind == PieceKind::DoubleSlope && s.rot % 2 == ends)
    })
}

/// Regras de encaixe. `bodies` são as posições de jogador e inimigos.
pub fn validate(piece: &Structure, all: &[Structure], bodies: &[Vec3]) -> Result<(), &'static str> {
    let Structure {
        kind,
        anchor,
        level,
        ..
    } = *piece;
    if !anchor.inside_arena() {
        return Err("Fora da arena");
    }
    let taken = all.iter().any(|s| {
        if kind.is_roof() {
            return s.kind.is_roof() && s.anchor == anchor && s.level == level;
        }
        if matches!(kind, PieceKind::Gable | PieceKind::DoubleGable) {
            return matches!(s.kind, PieceKind::Gable | PieceKind::DoubleGable)
                && s.anchor.edges().iter().any(|e| anchor.edges().contains(e))
                && s.level == level;
        }
        if kind.is_wall() {
            return s.kind.is_wall() && s.anchor == anchor && s.level == level;
        }
        s.kind == kind && s.anchor == anchor && s.level == level
    });
    if taken {
        return Err("Espaço ocupado");
    }
    let duplicate_free_pose = matches!(anchor, Anchor::Free(_) | Anchor::World(_))
        && all.iter().any(|other| {
            if other.level != level {
                return false;
            }
            let same_position = other.anchor.center().distance(anchor.center()) < 0.12;
            if !same_position {
                return false;
            }
            if kind.is_wall() {
                other.kind.is_wall()
            } else if kind.is_roof() {
                other.kind.is_roof()
            } else {
                other.kind == kind
            }
        });
    if duplicate_free_pose {
        return Err("Espaço ocupado");
    }
    let supported = if matches!(anchor, Anchor::Free(_)) {
        true
    } else if matches!(anchor, Anchor::World(_)) {
        match kind {
            PieceKind::Foundation => true,
            PieceKind::Wall | PieceKind::WindowWall | PieceKind::Doorway if level == 0 => {
                all.iter().any(|host| {
                    if host.kind == PieceKind::Foundation {
                        let c = host.anchor.center();
                        [
                            Vec2::new(0.0, -CELL * 0.5),
                            Vec2::new(0.0, CELL * 0.5),
                            Vec2::new(-CELL * 0.5, 0.0),
                            Vec2::new(CELL * 0.5, 0.0),
                        ]
                        .into_iter()
                        .any(|offset| {
                            (c + rotate_local(offset, host.rot)).distance(anchor.center()) < 0.12
                        })
                    } else if host.kind.is_wall() && host.level == level {
                        let d = rotate_local(Vec2::X, host.rot) * (CELL * 0.5);
                        (host.anchor.center() + d).distance(anchor.center()) < 0.12
                            || (host.anchor.center() - d).distance(anchor.center()) < 0.12
                    } else {
                        false
                    }
                })
            }
            PieceKind::Wall | PieceKind::WindowWall | PieceKind::Doorway if level > 0 => {
                all.iter().any(|host| {
                    host.kind.is_wall()
                        && host.level + 1 == level
                        && host.anchor.center().distance(anchor.center()) < 0.12
                })
            }
            PieceKind::Pillar if level == 0 => all.iter().any(|host| {
                if host.kind == PieceKind::Foundation {
                    let c = host.anchor.center();
                    [
                        Vec2::new(-CELL * 0.5, -CELL * 0.5),
                        Vec2::new(CELL * 0.5, -CELL * 0.5),
                        Vec2::new(-CELL * 0.5, CELL * 0.5),
                        Vec2::new(CELL * 0.5, CELL * 0.5),
                    ]
                    .into_iter()
                    .any(|offset| {
                        (c + rotate_local(offset, host.rot)).distance(anchor.center()) < 0.12
                    })
                } else if host.kind.is_wall() && host.level == level {
                    let d = rotate_local(Vec2::X, host.rot) * (CELL * 0.5);
                    (host.anchor.center() + d).distance(anchor.center()) < 0.12
                        || (host.anchor.center() - d).distance(anchor.center()) < 0.12
                } else {
                    false
                }
            }),
            PieceKind::Pillar if level > 0 => all.iter().any(|host| {
                host.kind == PieceKind::Pillar
                    && host.level + 1 == level
                    && host.anchor.center().distance(anchor.center()) < 0.12
            }),
            PieceKind::Door => all.iter().any(|host| {
                host.kind == PieceKind::Doorway
                    && host.level == level
                    && host.anchor.center().distance(anchor.center()) < 0.12
            }),
            _ => false,
        }
    } else {
        match (kind, anchor) {
            (PieceKind::Foundation, _) => true,
            (PieceKind::Pillar, Anchor::Corner(v)) if level == 0 => {
                [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE]
                    .into_iter()
                    .any(|c| foundation_at(v - c, all))
            }
            (PieceKind::Pillar, Anchor::Corner(v)) if level > 0 => pillar_on(v, all, level - 1),
            (PieceKind::Door, Anchor::Edge(v, a)) => all.iter().any(|s| {
                s.kind == PieceKind::Doorway && s.anchor == Anchor::Edge(v, a) && s.level == level
            }),
            (PieceKind::Wall | PieceKind::WindowWall | PieceKind::Doorway, Anchor::Edge(v, a))
                if level == 0 =>
            {
                beside((v, a)).into_iter().any(|c| foundation_at(c, all))
            }
            (PieceKind::Wall | PieceKind::WindowWall | PieceKind::Doorway, Anchor::Edge(v, a))
                if level > 0 =>
            {
                wall_on((v, a), all, level - 1)
                    || pillar_on(v, all, level - 1)
                    || pillar_on(v + a.step(), all, level - 1)
            }
            (_, Anchor::Cell(c)) => {
                held(c, all, level)
                    || [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y]
                        .into_iter()
                        .any(|d| roof_at(c + d, all).is_some() && held(c + d, all, level))
            }
            _ => anchor.edges().into_iter().all(|e| {
                wall_on(e, all, level) || beside(e).into_iter().any(|c| roof_at(c, all).is_some())
            }),
        }
    };
    if !supported {
        return Err(match kind {
            PieceKind::Door => "Precisa de um batente",
            PieceKind::Pillar => "Precisa de uma fundação",
            k if k.is_upper() => "Sem sustentação",
            _ => "Precisa de uma fundação",
        });
    }
    let areas = match (kind, anchor) {
        (PieceKind::Foundation, _) => vec![Rect::from_center_half_size(
            anchor.center(),
            Vec2::splat(CELL / 2.0),
        )],
        _ => piece.solids(),
    };
    let inside = |b: &Vec3| {
        areas
            .iter()
            .any(|r| b.xz().distance(b.xz().clamp(r.min, r.max)) < BODY_RADIUS)
    };
    if level == 0 && bodies.iter().any(inside) {
        return Err("Há alguém no caminho");
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub struct Preview {
    pub piece: Structure,
    pub check: Result<(), &'static str>,
}

/// Estado do modo construtor. A hotbar de construção só guarda o tipo da peça:
/// a quantidade continua no inventário.
#[derive(Resource)]
pub struct BuildState {
    pub active: bool,
    pub selected: usize,
    pub rot: u8,
    pub free_snap: bool,
    pub bar: [Option<PieceKind>; 6],
    pub preview: Option<Preview>,
    /// Peça sob a mira, destacada como alvo de remoção.
    pub remove_target: Option<Entity>,
}

impl Default for BuildState {
    fn default() -> Self {
        use PieceKind::*;
        Self {
            active: false,
            selected: 0,
            rot: 0,
            free_snap: false,
            bar: [Foundation, Wall, WindowWall, Doorway, Door, Ceiling].map(Some),
            preview: None,
            remove_target: None,
        }
    }
}

impl BuildState {
    /// Coloca uma peça num slot de construção, trocando se ela já estiver em outro.
    pub fn assign(&mut self, slot: usize, kind: PieceKind) {
        if let Some(other) = self.bar.iter().position(|k| *k == Some(kind)) {
            self.bar[other] = self.bar[slot];
        }
        self.bar[slot] = Some(kind);
    }

    pub fn piece(&self) -> Option<PieceKind> {
        self.bar[self.selected]
    }
}

pub fn not_building(build: Res<BuildState>) -> bool {
    !build.active
}

pub fn plugin(app: &mut App) {
    app.init_resource::<BuildState>().add_systems(
        Update,
        (mode, place, remove_structure, doors)
            .chain()
            .in_set(GameSet::Act)
            .before(crate::inventory::use_item),
    );
}

/// Tecla 7 alterna o modo; 1 a 6 escolhem a peça; R gira.
fn mode(
    intent: Res<Intent>,
    mut build: ResMut<BuildState>,
    mut player: Query<(&mut Player, Has<Dead>)>,
) {
    let Ok((mut player, dead)) = player.single_mut() else {
        return;
    };
    if dead {
        build.active = false;
    } else if intent.toggle_build {
        build.active = !build.active;
        player.combo.cancel();
    }
    if !build.active {
        build.preview = None;
        return;
    }
    if let Some(slot) = intent.use_slot {
        build.selected = slot;
    }
    if intent.rotate {
        build.rot = (build.rot + 1) % 4;
    }
    if intent.toggle_free_build {
        // Como no MF original: G alterna apenas a assistência automática de snap.
        build.free_snap = !build.free_snap;
    }
}

fn place(
    mut commands: Commands,
    intent: Res<Intent>,
    mut build: ResMut<BuildState>,
    mut inventory: ResMut<Inventory>,
    structures: Query<&Structure>,
    player: Query<&Transform, With<Player>>,
    bodies: Query<&Transform, (With<Health>, Without<Dead>)>,
    mut sfx: MessageWriter<Sfx>,
) {
    build.preview = None;
    let (true, Some(kind), Some(aim), Ok(player)) =
        (build.active, build.piece(), intent.aim, player.single())
    else {
        return;
    };
    let all: Vec<Structure> = structures.iter().copied().collect();
    let at: Vec<Vec3> = bodies.iter().map(|t| t.translation).collect();
    let vertical_piece = kind.is_wall() || kind == PieceKind::Pillar;
    let max_level = if vertical_piece && !build.free_snap {
        5
    } else {
        0
    };
    let mut chosen: Option<(Structure, Result<(), &'static str>)> = None;
    for level in 0..=max_level {
        let height = if kind.is_upper() {
            UPPER + level as f32 * WALL_HEIGHT
        } else {
            FLOOR + level as f32 * WALL_HEIGHT
        };
        let point = aim_at_height(aim, height);
        let auto_snap = if !build.free_snap {
            find_auto_snap(kind, point, build.rot, level, &all)
        } else {
            None
        };
        let (anchor, piece_rot) = if let Some((position, rotation)) = auto_snap {
            (Anchor::World(position), rotation)
        } else if kind.is_upper() && !build.free_snap {
            // Telhados continuam usando os encaixes modulares de célula/aresta.
            (snap(kind, point), build.rot)
        } else {
            // Sem socket compatível, qualquer peça pode ser posicionada no terreno.
            (
                if build.free_snap {
                    Anchor::Free(point)
                } else {
                    Anchor::World(point)
                },
                build.rot,
            )
        };
        let mut piece = Structure::new_at_level(kind, anchor, piece_rot, level);
        piece.small = kind == PieceKind::Gable && needs_small_gable(anchor, &all);
        let check = if inventory.count(ItemKind::Piece(kind)) == 0 {
            Err("Sem peças no inventário")
        } else if anchor.inside_arena()
            && anchor.center().distance(player.translation.xz()) > BUILD_REACH
        {
            Err("Longe demais")
        } else {
            validate(&piece, &all, &at)
        };
        if chosen.is_none() || check.is_ok() {
            chosen = Some((piece, check));
        }
        if check.is_ok() {
            // O nível mais alto com suporte vence, permitindo empilhar paredes e pilares.
            continue;
        }
    }
    let (piece, check) = chosen.expect("ao menos um nível de construção");

    build.preview = Some(Preview { piece, check });
    if intent.attack && check.is_ok() && inventory.consume(ItemKind::Piece(kind)) {
        commands.spawn(piece);
        // A prévia volta no próximo quadro, já considerando a peça nova.
        build.preview = None;
        sfx.write(Sfx::Build);
    }
}

/// Seleciona continuamente a peça mais próxima do ponto mirado; Q confirma a remoção.
fn remove_structure(
    mut commands: Commands,
    intent: Res<Intent>,
    mut build: ResMut<BuildState>,
    player: Query<&Transform, With<Player>>,
    structures: Query<(Entity, &Structure)>,
    mut sfx: MessageWriter<Sfx>,
) {
    build.remove_target = None;
    if !build.active {
        return;
    }
    let (Some(aim), Ok(player)) = (intent.aim, player.single()) else {
        return;
    };
    let player_at = player.translation.xz();
    let target = structures
        .iter()
        .filter_map(|(entity, piece)| {
            let height = if piece.kind.is_upper() {
                UPPER + piece.level as f32 * WALL_HEIGHT + 1.0
            } else if piece.kind.is_wall() || piece.kind == PieceKind::Pillar {
                FLOOR + piece.level as f32 * WALL_HEIGHT + WALL_HEIGHT * 0.5
            } else {
                FLOOR + piece.level as f32 * WALL_HEIGHT + 0.5
            };
            let point = aim_at_height(aim, height);
            let delta = piece.anchor.center() - point;
            // A tolerância acompanha o tamanho real aproximado da peça:
            // paredes e fundações são fáceis de apontar sem exigir o centro exato.
            let radius = match piece.kind {
                PieceKind::Pillar => 0.9,
                PieceKind::Door => 1.25,
                PieceKind::Wall
                | PieceKind::WindowWall
                | PieceKind::Doorway
                | PieceKind::Gable
                | PieceKind::DoubleGable => 1.8,
                PieceKind::Foundation
                | PieceKind::Ceiling
                | PieceKind::Slope
                | PieceKind::DoubleSlope => 2.2,
            };
            let distance = delta.length();
            (distance <= radius && piece.anchor.center().distance(player_at) <= BUILD_REACH)
                .then_some((entity, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(entity, _)| entity);
    build.remove_target = target;

    if intent.remove_structure {
        if let Some(entity) = target {
            commands.entity(entity).despawn();
            build.remove_target = None;
            sfx.write(Sfx::Build);
        }
    }
}

/// F abre ou fecha a porta mais próxima.
fn doors(
    intent: Res<Intent>,
    player: Query<&Transform, (With<Player>, Without<Dead>)>,
    bodies: Query<&Transform, (With<Health>, Without<Dead>)>,
    mut structures: Query<&mut Structure>,
    mut sfx: MessageWriter<Sfx>,
) {
    let (true, Ok(player)) = (intent.interact, player.single()) else {
        return;
    };
    let at = player.translation.xz();
    let nearest = structures
        .iter_mut()
        .filter(|s| s.kind == PieceKind::Door && s.anchor.center().distance(at) <= DOOR_REACH)
        .min_by(|a, b| {
            a.anchor
                .center()
                .distance(at)
                .total_cmp(&b.anchor.center().distance(at))
        });
    let Some(mut door) = nearest else {
        return;
    };
    let closed = Structure {
        open: false,
        ..*door
    };
    let in_the_way = bodies.iter().any(|b| {
        closed.solids().iter().any(|r| {
            let p = b.translation.xz();
            p.distance(p.clamp(r.min, r.max)) < BODY_RADIUS
        })
    });
    if door.open && in_the_way {
        return;
    }
    door.open = !door.open;
    sfx.write(Sfx::Build);
}
