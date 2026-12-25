//! Busca de encaixes, portada de `buildingSnap.ts` e `multiAnchorSnap.ts`.
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::{Vec2, Vec3};

use super::catalog::*;
use super::{PieceKind, rotate_xz, rules};

/// Alcance magnético de um socket a partir do ponto mirado (`BUILDING_SNAP_RADIUS`).
pub const SNAP_RADIUS: f32 = 2.15;
/// A distância vertical pesa um pouco menos na pontuação.
const VERTICAL_WEIGHT: f32 = 0.85;
/// Prioridade da estrutura sob o cursor.
const HIT_BIAS: f32 = -0.35;
/// Tolerâncias para um apoio coincidir com um socket.
const ANCHOR_XZ: f32 = 0.34;
const ANCHOR_Y: f32 = 0.28;
/// Empate: mantém o primeiro candidato na ordem estável das estruturas.
const TIE: f32 = 1e-4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    /// Centro da base.
    pub pos: Vec3,
    pub yaw: f32,
}

impl Pose {
    pub fn point(self, local: Vec3) -> Vec3 {
        let xz = rotate_xz(Vec2::new(local.x, local.z), self.yaw);
        self.pos + Vec3::new(xz.x, local.y, xz.y)
    }
}

/// Uma estrutura existente vista pelo motor de encaixe.
#[derive(Clone, Copy, Debug)]
pub struct Placed<'a> {
    pub id: u64,
    pub pose: Pose,
    pub def: &'a PieceDef,
}

impl Placed<'_> {
    /// Posição e rotação do socket no mundo.
    pub fn socket(&self, socket: &SocketDef) -> Pose {
        Pose {
            pos: self.pose.point(socket.pos),
            yaw: wrap(self.pose.yaw + socket.yaw),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Anchors {
    pub matched: usize,
    pub required: usize,
}

impl Anchors {
    pub fn complete(self) -> bool {
        self.matched == self.required
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub host: u64,
    pub host_kind: PieceKind,
    pub socket: &'static str,
    pub pose: Pose,
    /// Só para peças com vários apoios.
    pub anchors: Option<Anchors>,
}

pub fn wrap(angle: f32) -> f32 {
    let a = (angle + PI).rem_euclid(TAU) - PI;
    if a <= -PI + 1e-5 { PI } else { a }
}

/// Mesma direção ou oposta.
pub fn colinear(a: f32, b: f32) -> bool {
    let d = (b - a).rem_euclid(PI);
    d.min(PI - d) <= 10f32.to_radians()
}

fn same_direction(a: f32, b: f32) -> bool {
    wrap(b - a).abs() <= 10f32.to_radians()
}

fn rotation_offset(mode: RotationMode, turns: u8) -> f32 {
    match mode {
        RotationMode::Quarter => f32::from(turns % 4) * FRAC_PI_2,
        RotationMode::Flip180 => f32::from(turns % 2) * PI,
        RotationMode::Locked => 0.0,
    }
}

fn distance(a: Vec3, b: Vec3) -> f32 {
    let d = a - b;
    Vec3::new(d.x, d.y * VERTICAL_WEIGHT, d.z).length()
}

fn is_multi(def: &PieceDef) -> bool {
    def.anchors.len() >= 2
}

/// Há um piso assentado nesta altura, junto ao ponto? Então a parede de cima
/// deve ir na borda dele, e não direto no topo da parede de baixo.
fn floor_at_top(at: Vec3, placed: &[Placed]) -> bool {
    placed.iter().any(|p| {
        p.def.kind == PieceKind::Ceiling
            && (p.pose.pos.y - at.y).abs() <= 0.16
            && p.pose.pos.distance(Vec3::new(at.x, p.pose.pos.y, at.z)) <= 1.72
    })
}

fn orientation_fits(layout: Option<Layout>, yaw: f32, socket: &SocketDef, socket_yaw: f32) -> bool {
    match layout {
        None => true,
        Some(Layout::EdgeLinear) => colinear(yaw, socket_yaw),
        Some(Layout::FacadeLinear) => same_direction(yaw, socket_yaw),
        // Só o socket próprio de cada família restringe a orientação.
        Some(Layout::StairEdge) => {
            socket.socket_type != SocketType::FoundationEdge || colinear(yaw, socket_yaw)
        }
        Some(Layout::BayGrid) => {
            socket.socket_type != SocketType::RoofSide || colinear(yaw, socket_yaw)
        }
    }
}

/// Um único socket sustenta a peça inteira?
fn full_span(def: &PieceDef, socket: &SocketDef, yaw: f32, socket_yaw: f32) -> bool {
    is_multi(def)
        && usize::from(socket.span) >= def.anchors.len()
        && orientation_fits(def.layout, yaw, socket, socket_yaw)
}

/// Quantos apoios de uma peça em `pose` caem em sockets compatíveis e distintos.
/// Devolve também quem sustenta cada apoio.
pub fn anchor_hosts(
    def: &PieceDef,
    pose: Pose,
    placed: &[Placed],
    ignore_floor: bool,
) -> Vec<Option<(u64, &'static str)>> {
    let anchors: Vec<Vec3> = def
        .anchors
        .iter()
        .map(|a| pose.point(Vec3::new(a.x, 0.0, a.y)))
        .collect();
    let supporting = |p: &'_ SocketDef| p.provides_support && p.accepts.contains(&def.kind);

    for host in placed {
        for socket in host.def.sockets.iter().filter(|s| supporting(s)) {
            let at = host.socket(socket);
            if full_span(def, socket, pose.yaw, at.yaw)
                && at.pos.xz_distance(pose.pos) <= ANCHOR_XZ
                && (at.pos.y - pose.pos.y).abs() <= ANCHOR_Y
            {
                return vec![Some((host.id, socket.id)); anchors.len()];
            }
        }
    }

    let mut found: Vec<Option<(u64, &'static str)>> = Vec::with_capacity(anchors.len());
    for anchor in anchors {
        let mut best: Option<(f32, u64, &'static str)> = None;
        for host in placed {
            for socket in host.def.sockets.iter().filter(|s| supporting(s)) {
                if found.contains(&Some((host.id, socket.id))) {
                    continue;
                }
                let at = host.socket(socket);
                if !ignore_floor
                    && socket.socket_type == SocketType::WallTop
                    && def.layout == Some(Layout::EdgeLinear)
                    && floor_at_top(at.pos, placed)
                {
                    continue;
                }
                if !orientation_fits(def.layout, pose.yaw, socket, at.yaw) {
                    continue;
                }
                let (dxz, dy) = (at.pos.xz_distance(anchor), (at.pos.y - anchor.y).abs());
                if dxz > ANCHOR_XZ || dy > ANCHOR_Y {
                    continue;
                }
                let error = dxz + dy * 0.5;
                if best.is_none_or(|(e, ..)| error < e - TIE) {
                    best = Some((error, host.id, socket.id));
                }
            }
        }
        found.push(best.map(|(_, host, socket)| (host, socket)));
    }
    found
}

pub fn count(hosts: &[Option<(u64, &'static str)>]) -> Anchors {
    Anchors {
        matched: hosts.iter().flatten().count(),
        required: hosts.len(),
    }
}

/// Equivalente a `findBestSnapCandidate`: melhor encaixe perto de `point`.
/// `placed` precisa vir em ordem estável.
pub fn find(
    def: &PieceDef,
    point: Vec3,
    hit: Option<u64>,
    turns: u8,
    placed: &[Placed],
) -> Option<Candidate> {
    let mut best: Option<(f32, Candidate)> = None;
    let mut offer = |score: f32, candidate: Candidate| {
        if best.is_none_or(|(s, _)| score < s - TIE) {
            best = Some((score, candidate));
        }
    };
    for host in placed {
        for socket in host.def.sockets {
            if !socket.accepts.contains(&def.kind) {
                continue;
            }
            let at = host.socket(socket);
            let at_wall_top = socket.socket_type == SocketType::WallTop
                && (def.kind.is_wall() || def.layout == Some(Layout::EdgeLinear));
            if at_wall_top && floor_at_top(at.pos, placed) {
                continue;
            }
            let to_socket = distance(at.pos, point);
            if to_socket > SNAP_RADIUS {
                continue;
            }
            let yaw = wrap(at.yaw + rotation_offset(socket.rotation, turns));
            let candidate = |pose, anchors| Candidate {
                host: host.id,
                host_kind: host.def.kind,
                socket: socket.id,
                pose,
                anchors,
            };
            let aimed = |other: u64| hit == Some(other);
            if !is_multi(def) {
                let pose = Pose { pos: at.pos, yaw };
                if !rules::duplicate(def, pose, placed) {
                    let bias = if aimed(host.id) { HIT_BIAS } else { 0.0 };
                    offer(to_socket + bias, candidate(pose, None));
                }
                continue;
            }
            if full_span(def, socket, yaw, at.yaw) {
                let pose = Pose { pos: at.pos, yaw };
                if !rules::duplicate(def, pose, placed) {
                    let anchors = count(&anchor_hosts(def, pose, placed, false));
                    let bias = if aimed(host.id) { HIT_BIAS } else { 0.0 };
                    let missing = (anchors.required - anchors.matched) as f32;
                    offer(
                        missing * 100.0 + to_socket + bias,
                        candidate(pose, Some(anchors)),
                    );
                }
                continue;
            }
            // Em sockets de 90°, orientações alternativas entram com penalidade.
            let extra: &[u8] = if socket.rotation == RotationMode::Quarter {
                &[0, 1, 3, 2]
            } else {
                &[0]
            };
            for anchor in def.anchors {
                for &step in extra {
                    let yaw = wrap(yaw + f32::from(step) * FRAC_PI_2);
                    if !orientation_fits(def.layout, yaw, socket, at.yaw) {
                        continue;
                    }
                    let offset = rotate_xz(*anchor, yaw);
                    let pose = Pose {
                        pos: at.pos - Vec3::new(offset.x, 0.0, offset.y),
                        yaw,
                    };
                    if rules::duplicate(def, pose, placed) {
                        continue;
                    }
                    let hosts = anchor_hosts(def, pose, placed, false);
                    let anchors = count(&hosts);
                    if anchors.matched == 0 {
                        continue;
                    }
                    let missing = (anchors.required - anchors.matched) as f32;
                    let penalty = if step == 0 { 0.0 } else { 0.45 };
                    let bias = if aimed(host.id) || hosts.iter().flatten().any(|h| aimed(h.0)) {
                        HIT_BIAS
                    } else {
                        0.0
                    };
                    let blended = distance(pose.pos, point) * 0.65 + to_socket * 0.35;
                    offer(
                        missing * 100.0 + penalty + blended + bias,
                        candidate(pose, Some(anchors)),
                    );
                }
            }
        }
    }
    best.map(|(_, candidate)| candidate)
}

trait XzDistance {
    fn xz_distance(self, other: Vec3) -> f32;
}

impl XzDistance for Vec3 {
    fn xz_distance(self, other: Vec3) -> f32 {
        Vec2::new(self.x - other.x, self.z - other.z).length()
    }
}
