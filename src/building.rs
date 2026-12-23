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
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anchor {
    Cell(IVec2),
    Corner(IVec2),
    /// Aresta que começa no vértice dado.
    Edge(IVec2, Axis),
    /// Duas arestas seguidas a partir do vértice dado.
    Span(IVec2, Axis),
}

impl Anchor {
    /// Centro da peça no plano XZ, em metros.
    pub fn center(self) -> Vec2 {
        match self {
            Self::Cell(c) => (c.as_vec2() + 0.5) * CELL,
            Self::Corner(v) => v.as_vec2() * CELL,
            Self::Edge(v, axis) => (v.as_vec2() + axis.step().as_vec2() * 0.5) * CELL,
            Self::Span(v, axis) => (v + axis.step()).as_vec2() * CELL,
        }
    }

    fn edges(self) -> Vec<(IVec2, Axis)> {
        match self {
            Self::Edge(v, a) => vec![(v, a)],
            Self::Span(v, a) => vec![(v, a), (v + a.step(), a)],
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
        PieceKind::DoubleGable => {
            let (mut v, axis) = edge();
            match axis {
                Axis::X => v.x = u.x.round() as i32 - 1,
                Axis::Z => v.y = u.y.round() as i32 - 1,
            }
            Anchor::Span(v, axis)
        }
        _ => {
            let (v, axis) = edge();
            Anchor::Edge(v, axis)
        }
    }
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
            open: false,
            small: false,
        }
    }

    pub fn yaw(&self) -> f32 {
        use std::f32::consts::{FRAC_PI_2, PI};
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
            _ => Vec::new(),
        }
    }
}

pub fn solids<'a>(structures: impl IntoIterator<Item = &'a Structure>) -> Vec<Rect> {
    structures.into_iter().flat_map(Structure::solids).collect()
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
    let cell = Anchor::Cell((at.xz() / CELL).floor().as_ivec2());
    let on = structures
        .iter()
        .any(|s| s.kind == PieceKind::Foundation && s.anchor == cell);
    if on { FLOOR } else { 0.0 }
}

fn foundation_at(cell: IVec2, all: &[Structure]) -> bool {
    all.iter()
        .any(|s| s.kind == PieceKind::Foundation && s.anchor == Anchor::Cell(cell))
}

fn wall_on(edge: (IVec2, Axis), all: &[Structure]) -> bool {
    all.iter()
        .any(|s| s.kind.is_wall() && s.anchor == Anchor::Edge(edge.0, edge.1))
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
fn held(cell: IVec2, all: &[Structure]) -> bool {
    let edges = [
        (cell, Axis::X),
        (cell + IVec2::Y, Axis::X),
        (cell, Axis::Z),
        (cell + IVec2::X, Axis::Z),
    ];
    let corners = [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE];
    edges.into_iter().any(|e| wall_on(e, all))
        || corners.into_iter().any(|c| {
            all.iter()
                .any(|s| s.kind == PieceKind::Pillar && s.anchor == Anchor::Corner(cell + c))
        })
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
    let Structure { kind, anchor, .. } = *piece;
    if !anchor.inside_arena() {
        return Err("Fora da arena");
    }
    let taken = all.iter().any(|s| {
        if kind.is_roof() {
            return s.kind.is_roof() && s.anchor == anchor;
        }
        if matches!(kind, PieceKind::Gable | PieceKind::DoubleGable) {
            return matches!(s.kind, PieceKind::Gable | PieceKind::DoubleGable)
                && s.anchor.edges().iter().any(|e| anchor.edges().contains(e));
        }
        if kind.is_wall() {
            return s.kind.is_wall() && s.anchor == anchor;
        }
        s.kind == kind && s.anchor == anchor
    });
    if taken {
        return Err("Espaço ocupado");
    }
    let supported = match (kind, anchor) {
        (PieceKind::Foundation, _) => true,
        (PieceKind::Pillar, Anchor::Corner(v)) => [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE]
            .into_iter()
            .any(|c| foundation_at(v - c, all)),
        (PieceKind::Door, Anchor::Edge(v, a)) => all
            .iter()
            .any(|s| s.kind == PieceKind::Doorway && s.anchor == Anchor::Edge(v, a)),
        (PieceKind::Wall | PieceKind::WindowWall | PieceKind::Doorway, Anchor::Edge(v, a)) => {
            beside((v, a)).into_iter().any(|c| foundation_at(c, all))
        }
        (_, Anchor::Cell(c)) => {
            held(c, all)
                || [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y]
                    .into_iter()
                    .any(|d| roof_at(c + d, all).is_some() && held(c + d, all))
        }
        _ => anchor
            .edges()
            .into_iter()
            .all(|e| wall_on(e, all) || beside(e).into_iter().any(|c| roof_at(c, all).is_some())),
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
    if bodies.iter().any(inside) {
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
    pub bar: [Option<PieceKind>; 6],
    pub preview: Option<Preview>,
}

impl Default for BuildState {
    fn default() -> Self {
        use PieceKind::*;
        Self {
            active: false,
            selected: 0,
            rot: 0,
            bar: [Foundation, Wall, WindowWall, Doorway, Door, Ceiling].map(Some),
            preview: None,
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
        (mode, place, doors)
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
    let height = if kind.is_upper() { UPPER } else { FLOOR };
    let anchor = snap(kind, aim_at_height(aim, height));
    let mut piece = Structure::new(kind, anchor, build.rot);
    piece.small = kind == PieceKind::Gable && needs_small_gable(anchor, &all);
    let at: Vec<Vec3> = bodies.iter().map(|t| t.translation).collect();
    let check = if inventory.count(ItemKind::Piece(kind)) == 0 {
        Err("Sem peças no inventário")
    } else if anchor.inside_arena()
        && anchor.center().distance(player.translation.xz()) > BUILD_REACH
    {
        Err("Longe demais")
    } else {
        validate(&piece, &all, &at)
    };
    build.preview = Some(Preview { piece, check });
    if intent.attack && check.is_ok() && inventory.consume(ItemKind::Piece(kind)) {
        commands.spawn(piece);
        // A prévia volta no próximo quadro, já considerando a peça nova.
        build.preview = None;
        sfx.write(Sfx::Build);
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
