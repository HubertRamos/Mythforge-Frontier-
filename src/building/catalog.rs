//! Definições de peças e sockets, portadas de `buildingCatalog.ts` do original.
//! Coordenadas locais da peça: X ao longo da largura, Z para a profundidade, Y para cima,
//! com a origem no centro da base. Toda regra de compatibilidade mora nestes dados.
use std::f32::consts::{FRAC_PI_2, PI};

use bevy::math::{Vec2, Vec3};

use super::PieceKind::{self, *};
use super::{CELL, FLOOR, WALL_HEIGHT};

const HALF: f32 = CELL * 0.5;
const H: f32 = WALL_HEIGHT;
/// Subida dos telhados.
pub const ROOF_HEIGHT: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SocketType {
    FoundationSide,
    FoundationTopCenter,
    FoundationEdge,
    FoundationCorner,
    PillarTop,
    PillarFloor,
    PillarWall,
    WallTop,
    WallFloor,
    WallSide,
    WallCorner,
    /// Fachada: aceita toldos largos. Nenhuma peça atual a usa.
    WallFacade,
    DoorSlot,
    FloorSide,
    FloorTop,
    FloorEdge,
    FloorCorner,
    RoofSide,
}

/// Como o R age sobre uma peça encaixada no socket.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RotationMode {
    /// Incrementos de 90°.
    Quarter,
    /// Inversão de 180°.
    Flip180,
    /// Orientação fixa.
    Locked,
}

#[derive(Clone, Copy, Debug)]
pub struct SocketDef {
    pub id: &'static str,
    pub socket_type: SocketType,
    pub accepts: &'static [PieceKind],
    pub pos: Vec3,
    pub yaw: f32,
    pub provides_support: bool,
    pub rotation: RotationMode,
    /// Quantos vãos o socket sustenta sozinho (1 = socket comum).
    pub span: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SupportRole {
    Anchor,
    VerticalSupport,
    SpanSupport,
    Dependent,
    Attachment,
}

/// Família de alinhamento das peças que ocupam vários vãos.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    EdgeLinear,
    BayGrid,
    StairEdge,
    FacadeLinear,
}

#[derive(Clone, Copy, Debug)]
pub struct PieceDef {
    pub kind: PieceKind,
    /// Largura, altura e profundidade.
    pub size: Vec3,
    pub role: SupportRole,
    pub on_terrain: bool,
    /// Apoios locais (x, z). Peças de um vão têm só a origem.
    pub anchors: &'static [Vec2],
    pub layout: Option<Layout>,
    pub sockets: &'static [SocketDef],
}

const fn s(
    id: &'static str,
    socket_type: SocketType,
    accepts: &'static [PieceKind],
    [x, y, z]: [f32; 3],
    yaw: f32,
    rotation: RotationMode,
) -> SocketDef {
    SocketDef {
        id,
        socket_type,
        accepts,
        pos: Vec3::new(x, y, z),
        yaw,
        provides_support: true,
        rotation,
        span: 1,
    }
}

use RotationMode::{Flip180, Quarter};
use SocketType as T;

const WALLS: &[PieceKind] = &[Wall, WindowWall, Doorway];
/// Sobre paredes e pisos também vão os triângulos.
const WALLS_GABLES: &[PieceKind] = &[Wall, WindowWall, Doorway, Gable, DoubleGable];
/// Pisos (o "teto reto") e telhados.
const DECKS: &[PieceKind] = &[Ceiling, Slope, DoubleSlope];
const ROOFS: &[PieceKind] = &[Slope, DoubleSlope];

const FOUNDATION: &[SocketDef] = &[
    s(
        "side_n",
        T::FoundationSide,
        &[Foundation],
        [0.0, 0.0, -CELL],
        0.0,
        Quarter,
    ),
    s(
        "side_s",
        T::FoundationSide,
        &[Foundation],
        [0.0, 0.0, CELL],
        0.0,
        Quarter,
    ),
    s(
        "side_e",
        T::FoundationSide,
        &[Foundation],
        [CELL, 0.0, 0.0],
        0.0,
        Quarter,
    ),
    s(
        "side_w",
        T::FoundationSide,
        &[Foundation],
        [-CELL, 0.0, 0.0],
        0.0,
        Quarter,
    ),
    s(
        "deck_n",
        T::FoundationSide,
        &[Ceiling],
        [0.0, 0.0, -CELL],
        0.0,
        Quarter,
    ),
    s(
        "deck_s",
        T::FoundationSide,
        &[Ceiling],
        [0.0, 0.0, CELL],
        PI,
        Quarter,
    ),
    s(
        "deck_e",
        T::FoundationSide,
        &[Ceiling],
        [CELL, 0.0, 0.0],
        -FRAC_PI_2,
        Quarter,
    ),
    s(
        "deck_w",
        T::FoundationSide,
        &[Ceiling],
        [-CELL, 0.0, 0.0],
        FRAC_PI_2,
        Quarter,
    ),
    s(
        "top_center",
        T::FoundationTopCenter,
        &[Pillar],
        [0.0, FLOOR, 0.0],
        0.0,
        Quarter,
    ),
    s(
        "edge_n",
        T::FoundationEdge,
        WALLS,
        [0.0, FLOOR, -HALF],
        0.0,
        Flip180,
    ),
    s(
        "edge_s",
        T::FoundationEdge,
        WALLS,
        [0.0, FLOOR, HALF],
        PI,
        Flip180,
    ),
    s(
        "edge_e",
        T::FoundationEdge,
        WALLS,
        [HALF, FLOOR, 0.0],
        -FRAC_PI_2,
        Flip180,
    ),
    s(
        "edge_w",
        T::FoundationEdge,
        WALLS,
        [-HALF, FLOOR, 0.0],
        FRAC_PI_2,
        Flip180,
    ),
    s(
        "corner_nw",
        T::FoundationCorner,
        &[Pillar],
        [-HALF, FLOOR, -HALF],
        0.0,
        Quarter,
    ),
    s(
        "corner_ne",
        T::FoundationCorner,
        &[Pillar],
        [HALF, FLOOR, -HALF],
        0.0,
        Quarter,
    ),
    s(
        "corner_sw",
        T::FoundationCorner,
        &[Pillar],
        [-HALF, FLOOR, HALF],
        0.0,
        Quarter,
    ),
    s(
        "corner_se",
        T::FoundationCorner,
        &[Pillar],
        [HALF, FLOOR, HALF],
        0.0,
        Quarter,
    ),
];

const PILLAR: &[SocketDef] = &[
    s("top", T::PillarTop, &[Pillar], [0.0, H, 0.0], 0.0, Quarter),
    s(
        "floor_nw",
        T::PillarFloor,
        DECKS,
        [-HALF, H, -HALF],
        0.0,
        Quarter,
    ),
    s(
        "floor_ne",
        T::PillarFloor,
        DECKS,
        [HALF, H, -HALF],
        0.0,
        Quarter,
    ),
    s(
        "floor_sw",
        T::PillarFloor,
        DECKS,
        [-HALF, H, HALF],
        0.0,
        Quarter,
    ),
    s(
        "floor_se",
        T::PillarFloor,
        DECKS,
        [HALF, H, HALF],
        0.0,
        Quarter,
    ),
    s(
        "wall_e",
        T::PillarWall,
        WALLS,
        [HALF, 0.0, 0.0],
        0.0,
        Flip180,
    ),
    s(
        "wall_w",
        T::PillarWall,
        WALLS,
        [-HALF, 0.0, 0.0],
        0.0,
        Flip180,
    ),
    s(
        "wall_n",
        T::PillarWall,
        WALLS,
        [0.0, 0.0, -HALF],
        FRAC_PI_2,
        Flip180,
    ),
    s(
        "wall_s",
        T::PillarWall,
        WALLS,
        [0.0, 0.0, HALF],
        FRAC_PI_2,
        Flip180,
    ),
];

macro_rules! wall_sockets {
    ($($extra:expr),*) => {
        &[
            s("top_wall", T::WallTop, WALLS_GABLES, [0.0, H, 0.0], 0.0, Flip180),
            s("top_floor_in", T::WallFloor, DECKS, [0.0, H, HALF], 0.0, Quarter),
            s("top_floor_out", T::WallFloor, DECKS, [0.0, H, -HALF], PI, Quarter),
            s("side_left", T::WallSide, WALLS, [-CELL, 0.0, 0.0], 0.0, Flip180),
            s("side_right", T::WallSide, WALLS, [CELL, 0.0, 0.0], 0.0, Flip180),
            s("corner_left", T::WallCorner, &[Pillar], [-HALF, 0.0, 0.0], 0.0, Quarter),
            s("corner_right", T::WallCorner, &[Pillar], [HALF, 0.0, 0.0], 0.0, Quarter),
            $($extra),*
        ]
    };
}
const WALL: &[SocketDef] = wall_sockets!();
const DOORWAY: &[SocketDef] = wall_sockets!(s(
    "door_slot",
    T::DoorSlot,
    &[Door],
    [0.0, 0.0, 0.0],
    0.0,
    Flip180
));

const CEILING: &[SocketDef] = &[
    s(
        "side_n",
        T::FloorSide,
        &[Ceiling],
        [0.0, 0.0, -CELL],
        0.0,
        Quarter,
    ),
    s(
        "side_s",
        T::FloorSide,
        &[Ceiling],
        [0.0, 0.0, CELL],
        PI,
        Quarter,
    ),
    s(
        "side_e",
        T::FloorSide,
        &[Ceiling],
        [CELL, 0.0, 0.0],
        -FRAC_PI_2,
        Quarter,
    ),
    s(
        "side_w",
        T::FloorSide,
        &[Ceiling],
        [-CELL, 0.0, 0.0],
        FRAC_PI_2,
        Quarter,
    ),
    s(
        "top_center",
        T::FloorTop,
        ROOFS,
        [0.0, FLOOR, 0.0],
        0.0,
        Quarter,
    ),
    s(
        "edge_n",
        T::FloorEdge,
        WALLS_GABLES,
        [0.0, FLOOR, -HALF],
        0.0,
        Flip180,
    ),
    s(
        "edge_s",
        T::FloorEdge,
        WALLS_GABLES,
        [0.0, FLOOR, HALF],
        PI,
        Flip180,
    ),
    s(
        "edge_e",
        T::FloorEdge,
        WALLS_GABLES,
        [HALF, FLOOR, 0.0],
        -FRAC_PI_2,
        Flip180,
    ),
    s(
        "edge_w",
        T::FloorEdge,
        WALLS_GABLES,
        [-HALF, FLOOR, 0.0],
        FRAC_PI_2,
        Flip180,
    ),
    s(
        "corner_nw",
        T::FloorCorner,
        &[Pillar],
        [-HALF, FLOOR, -HALF],
        0.0,
        Quarter,
    ),
    s(
        "corner_ne",
        T::FloorCorner,
        &[Pillar],
        [HALF, FLOOR, -HALF],
        0.0,
        Quarter,
    ),
    s(
        "corner_sw",
        T::FloorCorner,
        &[Pillar],
        [-HALF, FLOOR, HALF],
        0.0,
        Quarter,
    ),
    s(
        "corner_se",
        T::FloorCorner,
        &[Pillar],
        [HALF, FLOOR, HALF],
        0.0,
        Quarter,
    ),
];

/// Água única (`roof` no original): o lado alto é -Z.
const SLOPE: &[SocketDef] = &[
    s(
        "side_left",
        T::RoofSide,
        &[Slope],
        [-CELL, 0.0, 0.0],
        0.0,
        Quarter,
    ),
    s(
        "side_right",
        T::RoofSide,
        &[Slope],
        [CELL, 0.0, 0.0],
        0.0,
        Quarter,
    ),
    s(
        "ridge_pair",
        T::RoofSide,
        &[Slope],
        [0.0, 0.0, -CELL],
        PI,
        Quarter,
    ),
];

/// Duas águas (`roof_gable`): a cumeeira corre em Z.
const DOUBLE_SLOPE: &[SocketDef] = &[
    s(
        "side_n",
        T::RoofSide,
        &[DoubleSlope],
        [0.0, 0.0, -CELL],
        0.0,
        Quarter,
    ),
    s(
        "side_s",
        T::RoofSide,
        &[DoubleSlope],
        [0.0, 0.0, CELL],
        0.0,
        Quarter,
    ),
];

const ONE_BAY: &[Vec2] = &[Vec2::ZERO];

const fn piece(
    kind: PieceKind,
    [w, h, d]: [f32; 3],
    role: SupportRole,
    on_terrain: bool,
    sockets: &'static [SocketDef],
) -> PieceDef {
    PieceDef {
        kind,
        size: Vec3::new(w, h, d),
        role,
        on_terrain,
        anchors: ONE_BAY,
        layout: None,
        sockets,
    }
}

use SupportRole as R;

/// Mesma ordem de `PieceKind::ALL`.
static PIECES: [PieceDef; 11] = [
    piece(Foundation, [CELL, FLOOR, CELL], R::Anchor, true, FOUNDATION),
    piece(Pillar, [0.5, H, 0.5], R::VerticalSupport, true, PILLAR),
    piece(Wall, [CELL, H, 0.5], R::SpanSupport, true, WALL),
    piece(WindowWall, [CELL, H, 0.5], R::SpanSupport, true, WALL),
    piece(Doorway, [CELL, H, 0.5], R::SpanSupport, true, DOORWAY),
    piece(Door, [1.5, 2.5, 0.25], R::Attachment, false, &[]),
    piece(Ceiling, [CELL, FLOOR, CELL], R::Dependent, false, CEILING),
    piece(Slope, [CELL, ROOF_HEIGHT, CELL], R::Dependent, false, SLOPE),
    piece(
        DoubleSlope,
        [CELL, ROOF_HEIGHT, CELL],
        R::Dependent,
        false,
        DOUBLE_SLOPE,
    ),
    piece(Gable, [CELL, ROOF_HEIGHT, 0.5], R::Dependent, false, &[]),
    piece(
        DoubleGable,
        [CELL, ROOF_HEIGHT, 0.5],
        R::Dependent,
        false,
        &[],
    ),
];

pub fn def(kind: PieceKind) -> &'static PieceDef {
    let def = &PIECES[kind as usize];
    debug_assert_eq!(def.kind, kind);
    def
}
