//! Construção modular: peças, encaixes por sockets, validação, colisão e consumo.
//!
//! - `catalog`: peças e sockets (dados);
//! - `snap`: busca de encaixes e múltiplos apoios;
//! - `rules`: sobreposição, duplicação e suporte estrutural;
//! - `raycast`: o que o cursor está apontando.
use bevy::prelude::*;

use crate::{
    common::*,
    config::BODY_RADIUS,
    inventory::{Inventory, ItemKind},
    player::{Intent, Player},
};

pub mod catalog;
pub mod raycast;
pub mod rules;
pub mod snap;

use snap::{Anchors, Candidate, Placed, Pose};

/// Lado de uma fundação, em metros (12 voxels de 0,25).
pub const CELL: f32 = 3.0;
pub const FLOOR: f32 = 0.25;
pub const WALL_HEIGHT: f32 = 3.0;
/// Altura em que tetos e triângulos se apoiam no primeiro andar.
pub const UPPER: f32 = FLOOR + WALL_HEIGHT;
pub const BUILD_REACH: f32 = 9.0;
pub const DOOR_REACH: f32 = 2.4;
/// Metade da largura do vão da porta.
const OPENING: f32 = 0.75;
const HALF_THICK: f32 = 0.25;
/// Passo de rotação fora do encaixe (22,5°).
pub const FREE_STEP: f32 = std::f32::consts::FRAC_PI_8;
const TURNS: u8 = 16;

/// Gira um vetor do plano (x, z) como `Quat::from_rotation_y(yaw)`.
pub fn rotate_xz(v: Vec2, yaw: f32) -> Vec2 {
    let (sin, cos) = yaw.sin_cos();
    Vec2::new(v.x * cos + v.y * sin, -v.x * sin + v.y * cos)
}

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

/// A câmera isométrica olha na direção (-1,-1,-1): o ponto do chão sob o cursor
/// deslocado em (h, h) é o ponto do plano de altura `h` sob o mesmo cursor.
pub fn aim_at_height(ground: Vec3, height: f32) -> Vec2 {
    ground.xz() + Vec2::splat(height)
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Structure {
    pub kind: PieceKind,
    /// Centro da base, em metros.
    pub pos: Vec3,
    /// Rotação em torno de Y, em radianos.
    pub yaw: f32,
    /// Só para portas.
    pub open: bool,
    /// Triângulo pequeno, que fecha a ponta de um teto /\\.
    pub small: bool,
}

/// Caixa girada no plano XZ que bloqueia corpos, golpes e projéteis.
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub center: Vec2,
    pub half: Vec2,
    pub yaw: f32,
}

impl Solid {
    fn local(&self, p: Vec2) -> Vec2 {
        rotate_xz(p - self.center, -self.yaw)
    }

    pub fn distance(&self, p: Vec2) -> f32 {
        let local = self.local(p);
        local.distance(local.clamp(-self.half, self.half))
    }
}

impl Structure {
    pub fn new(kind: PieceKind, pos: Vec3, yaw: f32) -> Self {
        Self {
            kind,
            pos,
            yaw,
            open: false,
            small: false,
        }
    }

    pub fn pose(&self) -> Pose {
        Pose {
            pos: self.pos,
            yaw: self.yaw,
        }
    }

    pub fn center(&self) -> Vec2 {
        self.pos.xz()
    }

    pub fn solids(&self) -> Vec<Solid> {
        let h = CELL / 2.0;
        // Trechos (centro, meia largura) ao longo do X local.
        let jamb = (h - OPENING) / 2.0;
        let parts: &[(f32, f32)] = match self.kind {
            PieceKind::Wall | PieceKind::WindowWall => &[(0.0, h)],
            PieceKind::Doorway => &[(-OPENING - jamb, jamb), (OPENING + jamb, jamb)],
            PieceKind::Door if !self.open => &[(0.0, OPENING)],
            PieceKind::Pillar => &[(0.0, HALF_THICK)],
            _ => &[],
        };
        parts
            .iter()
            .map(|&(x, half)| Solid {
                center: self.center() + rotate_xz(Vec2::new(x, 0.0), self.yaw),
                half: Vec2::new(half, HALF_THICK),
                yaw: self.yaw,
            })
            .collect()
    }
}

pub fn solids<'a>(structures: impl IntoIterator<Item = &'a Structure>) -> Vec<Solid> {
    // Colisões de movimento e combate são do nível térreo; paredes superiores
    // não devem bloquear o jogador que ainda está no chão.
    structures
        .into_iter()
        .filter(|s| s.pos.y < 1.0)
        .flat_map(Structure::solids)
        .collect()
}

/// Empurra um círculo para fora das caixas.
fn push_out(mut p: Vec2, radius: f32, rects: &[Solid]) -> Vec2 {
    for _ in 0..2 {
        for r in rects {
            // Resolve no espaço local da caixa e volta para o mundo.
            let local = r.local(p);
            let closest = local.clamp(-r.half, r.half);
            let delta = local - closest;
            let moved = if delta == Vec2::ZERO {
                // Centro dentro da caixa: sai pelo lado mais próximo.
                let exits = [
                    (local.x + r.half.x, Vec2::NEG_X),
                    (r.half.x - local.x, Vec2::X),
                    (local.y + r.half.y, Vec2::NEG_Y),
                    (r.half.y - local.y, Vec2::Y),
                ];
                let (depth, dir) = exits
                    .into_iter()
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap_or((0.0, Vec2::X));
                local + dir * (depth + radius)
            } else if delta.length_squared() < radius * radius {
                closest + delta.normalize() * radius
            } else {
                continue;
            };
            p = r.center + rotate_xz(moved, r.yaw);
        }
    }
    p
}

/// Move em passos curtos, deslizando nas caixas: nem a investida atravessa paredes.
pub fn sweep(from: Vec2, to: Vec2, radius: f32, rects: &[Solid]) -> Vec2 {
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
pub fn blocked(from: Vec3, to: Vec3, rects: &[Solid]) -> bool {
    if rects.is_empty() {
        return false;
    }
    let (a, b) = (from.xz(), to.xz());
    let steps = (a.distance(b) / 0.1).ceil().max(1.0) as u32;
    (0..=steps).any(|i| {
        let p = a.lerp(b, i as f32 / steps as f32);
        rects.iter().any(|r| r.distance(p) <= 0.0)
    })
}

pub fn floor_height(at: Vec3, structures: &[Structure]) -> f32 {
    let on = structures.iter().any(|s| {
        s.kind == PieceKind::Foundation
            && rotate_xz(at.xz() - s.center(), -s.yaw)
                .abs()
                .cmple(Vec2::splat(CELL * 0.5))
                .all()
    });
    if on { FLOOR } else { 0.0 }
}

/// As estruturas como o motor de encaixe as vê, em ordem estável.
fn placed(structures: &[(u64, Structure)]) -> Vec<Placed<'static>> {
    let mut placed: Vec<Placed> = structures
        .iter()
        .map(|(id, s)| Placed {
            id: *id,
            pose: s.pose(),
            def: catalog::def(s.kind),
        })
        .collect();
    placed.sort_by_key(|p| p.id);
    placed
}

/// A ponta de um teto /\\ cai sob este triângulo?
fn needs_small_gable(pose: Pose, structures: &[(u64, Structure)]) -> bool {
    structures.iter().any(|(_, roof)| {
        roof.kind == PieceKind::DoubleSlope
            && (roof.pos.y - pose.pos.y).abs() < 0.3
            && snap::colinear(roof.yaw, pose.yaw)
            && [-CELL * 0.5, CELL * 0.5].into_iter().any(|z| {
                let end = roof.center() + rotate_xz(Vec2::new(0.0, z), roof.yaw);
                end.distance(pose.pos.xz()) < 0.35
            })
    })
}

/// Regras de colocação, comuns ao encaixe e ao posicionamento livre.
/// `snapped` diz se a pose veio de um socket; `bodies` são jogador e inimigos.
pub fn validate(
    piece: &Structure,
    snapped: bool,
    structures: &[(u64, Structure)],
    bodies: &[Vec3],
) -> (Result<(), &'static str>, Option<Anchors>) {
    let def = catalog::def(piece.kind);
    let placed = placed(structures);
    let pose = piece.pose();
    let anchors = (def.anchors.len() >= 2).then(|| {
        if snapped {
            snap::count(&snap::anchor_hosts(def, pose, &placed, false))
        } else {
            rules::free_anchors(def, pose, &placed)
        }
    });
    let check = (|| {
        if !rules::inside_arena(def, pose) {
            return Err("Fora da arena");
        }
        if pose.pos.y < -0.7 {
            return Err("Abaixo do terreno");
        }
        let areas = if piece.kind == PieceKind::Foundation {
            vec![Solid {
                center: piece.center(),
                half: Vec2::splat(CELL / 2.0),
                yaw: piece.yaw,
            }]
        } else {
            piece.solids()
        };
        if pose.pos.y < 1.8
            && bodies
                .iter()
                .any(|b| areas.iter().any(|a| a.distance(b.xz()) < BODY_RADIUS))
        {
            return Err("Há alguém no caminho");
        }
        if rules::overlaps(def, pose, &placed) {
            return Err("Espaço ocupado");
        }
        if piece.kind == PieceKind::Door
            && !structures
                .iter()
                .any(|(_, s)| s.kind == PieceKind::Doorway && s.pos.distance(piece.pos) < 0.45)
        {
            return Err("Precisa de um batente");
        }
        if anchors.is_some_and(|a| !a.complete()) {
            return Err("Faltam apoios alinhados");
        }
        if !rules::supported(def, pose, &placed) {
            return Err("Sem sustentação");
        }
        Ok(())
    })();
    (check, anchors)
}

/// O resultado completo de um posicionamento. O preview mostra e a confirmação
/// constrói exatamente este `piece`.
#[derive(Clone, Copy, Debug)]
pub struct Preview {
    pub piece: Structure,
    pub check: Result<(), &'static str>,
    /// Encaixe usado; `None` é posicionamento contínuo.
    pub snap: Option<Candidate>,
    pub anchors: Option<Anchors>,
}

/// `ground` é o ponto do chão sob o cursor; `turns`, quantas vezes o R foi usado.
pub fn plan(
    kind: PieceKind,
    ground: Vec3,
    turns: u8,
    free: bool,
    structures: &[(u64, Structure)],
    bodies: &[Vec3],
) -> Preview {
    let placed = placed(structures);
    let hit = raycast::cast(ground, structures);
    let candidate = if free {
        None
    } else {
        snap::find(catalog::def(kind), hit.point, hit.id, turns, &placed)
    };
    let pose = candidate.map_or_else(
        || {
            let mut pos = hit.point;
            // Fundações sempre assentam no terreno.
            if kind == PieceKind::Foundation {
                pos.y = 0.0;
            }
            Pose {
                pos,
                yaw: snap::wrap(f32::from(turns % TURNS) * FREE_STEP),
            }
        },
        |c| c.pose,
    );
    let mut piece = Structure::new(kind, pose.pos, pose.yaw);
    piece.small = kind == PieceKind::Gable && needs_small_gable(pose, structures);
    let (check, anchors) = validate(&piece, candidate.is_some(), structures, bodies);
    Preview {
        piece,
        check,
        snap: candidate,
        anchors,
    }
}

/// Estado do modo construtor. A hotbar de construção só guarda o tipo da peça:
/// a quantidade continua no inventário.
#[derive(Resource)]
pub struct BuildState {
    pub active: bool,
    pub selected: usize,
    /// Quantas vezes o R foi usado (0 a 15).
    pub turns: u8,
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
            turns: 0,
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
        build.turns = (build.turns + 1) % TURNS;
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
    structures: Query<(Entity, &Structure)>,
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
    let all: Vec<(u64, Structure)> = structures.iter().map(|(e, s)| (e.to_bits(), *s)).collect();
    let at: Vec<Vec3> = bodies.iter().map(|t| t.translation).collect();
    let mut preview = plan(kind, aim, build.turns, build.free_snap, &all, &at);
    if inventory.count(ItemKind::Piece(kind)) == 0 {
        preview.check = Err("Sem peças no inventário");
    } else if preview.check != Err("Fora da arena")
        && preview.piece.center().distance(player.translation.xz()) > BUILD_REACH
    {
        preview.check = Err("Longe demais");
    }

    build.preview = Some(preview);
    if intent.attack && preview.check.is_ok() && inventory.consume(ItemKind::Piece(kind)) {
        commands.spawn(preview.piece);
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
            let height = piece.pos.y
                + match piece.kind {
                    PieceKind::Foundation => 0.75,
                    k if k.is_upper() => 1.0,
                    k if k.is_wall() || k == PieceKind::Pillar => WALL_HEIGHT * 0.5,
                    _ => 0.5,
                };
            let point = aim_at_height(aim, height);
            let delta = piece.center() - point;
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
            (distance <= radius && piece.center().distance(player_at) <= BUILD_REACH)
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
        .filter(|s| s.kind == PieceKind::Door && s.center().distance(at) <= DOOR_REACH)
        .min_by(|a, b| a.center().distance(at).total_cmp(&b.center().distance(at)));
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
            r.distance(p) < BODY_RADIUS
        })
    });
    if door.open && in_the_way {
        return;
    }
    door.open = !door.open;
    sfx.write(Sfx::Build);
}
