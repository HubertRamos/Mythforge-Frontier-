//! Colisão, duplicação e suporte, portados de `buildingValidation.ts` e
//! `structuralIntegrity.ts`.
use bevy::math::{Vec2, Vec3, Vec3Swizzles};

use super::catalog::*;
use super::snap::{Anchors, Placed, Pose, anchor_hosts, count};
use super::{PieceKind, rotate_xz};

/// Metade do lado da arena.
pub const ARENA: f32 = 12.0;
/// Folga descontada de cada lado ao testar sobreposição.
const SHRINK: f32 = 0.22;

/// Peças da mesma família não podem dividir o mesmo lugar.
fn family(kind: PieceKind) -> u8 {
    use PieceKind::*;
    match kind {
        Foundation => 0,
        Pillar => 1,
        Wall | WindowWall | Doorway => 2,
        Door => 3,
        Ceiling => 4,
        Slope | DoubleSlope => 5,
        Gable | DoubleGable => 6,
    }
}

fn world_anchors(def: &PieceDef, pose: Pose) -> impl Iterator<Item = Vec3> + '_ {
    def.anchors
        .iter()
        .map(move |a| pose.point(Vec3::new(a.x, 0.0, a.y)))
}

pub fn duplicate(def: &PieceDef, pose: Pose, placed: &[Placed]) -> bool {
    placed
        .iter()
        .filter(|p| family(p.def.kind) == family(def.kind))
        .any(|p| {
            world_anchors(def, pose).any(|a| {
                world_anchors(p.def, p.pose)
                    .any(|b| a.xz().distance(b.xz()) < 0.35 && (a.y - b.y).abs() < 0.35)
            })
        })
}

pub fn half_extents(def: &PieceDef) -> Vec2 {
    (Vec2::new(def.size.x, def.size.z) * 0.5 - SHRINK).max(Vec2::splat(0.1))
}

/// Teste de eixos separadores entre duas caixas giradas no plano XZ.
fn boxes_overlap(a: Vec2, ha: Vec2, ya: f32, b: Vec2, hb: Vec2, yb: f32) -> bool {
    let axes = |yaw| [rotate_xz(Vec2::X, yaw), rotate_xz(Vec2::Y, yaw)];
    let (ax, bx) = (axes(ya), axes(yb));
    ax.into_iter().chain(bx).all(|axis| {
        let reach = |half: Vec2, own: [Vec2; 2]| {
            half.x * own[0].dot(axis).abs() + half.y * own[1].dot(axis).abs()
        };
        (b - a).dot(axis).abs() < reach(ha, ax) + reach(hb, bx) - 1e-4
    })
}

pub fn overlaps(def: &PieceDef, pose: Pose, placed: &[Placed]) -> bool {
    let (low, high) = (pose.pos.y + 0.12, pose.pos.y + def.size.y - 0.12);
    placed.iter().any(|p| {
        // A porta mora dentro do batente.
        let pair = (def.kind, p.def.kind);
        if matches!(
            pair,
            (PieceKind::Door, PieceKind::Doorway) | (PieceKind::Doorway, PieceKind::Door)
        ) {
            return false;
        }
        if high <= p.pose.pos.y + 0.12 || low >= p.pose.pos.y + p.def.size.y - 0.12 {
            return false;
        }
        let (a, b) = (pose.pos.xz(), p.pose.pos.xz());
        a.distance(b) < 0.32 && (pose.pos.y - p.pose.pos.y).abs() < 0.32
            || boxes_overlap(
                a,
                half_extents(def),
                pose.yaw,
                b,
                half_extents(p.def),
                p.pose.yaw,
            )
    })
}

pub fn inside_arena(def: &PieceDef, pose: Pose) -> bool {
    let half = half_extents(def);
    world_anchors(def, pose).all(|a| {
        [
            Vec2::new(1.0, 1.0),
            Vec2::new(1.0, -1.0),
            Vec2::new(-1.0, 1.0),
            Vec2::new(-1.0, -1.0),
        ]
        .into_iter()
        .all(|corner| {
            (a.xz() + rotate_xz(half * corner, pose.yaw))
                .abs()
                .cmple(Vec2::splat(ARENA))
                .all()
        })
    })
}

/// Apoiada direto no terreno (plano, em y = 0).
fn grounded(def: &PieceDef, pose: Pose) -> bool {
    def.on_terrain && pose.pos.y.abs() <= 0.32
}

fn socket_lands(from: &Placed, to: &Placed) -> bool {
    from.def
        .sockets
        .iter()
        .filter(|s| s.provides_support && s.accepts.contains(&to.def.kind))
        .any(|s| {
            let at = from.socket(s).pos;
            let near = |p: Vec3| at.xz().distance(p.xz()) <= 0.35 && (at.y - p.y).abs() <= 0.28;
            usize::from(s.span) >= to.def.anchors.len() && near(to.pose.pos)
                || world_anchors(to.def, to.pose).any(near)
        })
}

/// Contato de repouso: a base de uma peça sobre o topo de outra.
fn rests_on(upper: &Placed, lower: &Placed) -> bool {
    use PieceKind::*;
    if upper.def.kind == Foundation
        || !matches!(
            lower.def.kind,
            Foundation | Ceiling | Pillar | Wall | WindowWall | Doorway
        )
        || (upper.pose.pos.y - lower.pose.pos.y - lower.def.size.y).abs() > 0.26
    {
        return false;
    }
    let delta = upper.pose.pos - lower.pose.pos;
    let local = rotate_xz(delta.xz(), -lower.pose.yaw).abs();
    let extra = |span: f32| if span > 3.5 { span * 0.45 } else { 0.0 };
    local.x <= lower.def.size.x * 0.52 + 0.15 + extra(upper.def.size.x)
        && local.y <= (lower.def.size.z * 0.52 + 0.15).max(1.65) + extra(upper.def.size.z)
}

fn connected(a: &Placed, b: &Placed) -> bool {
    let (lower, upper) = if a.pose.pos.y <= b.pose.pos.y {
        (a, b)
    } else {
        (b, a)
    };
    socket_lands(a, b) || socket_lands(b, a) || rests_on(upper, lower)
}

/// Estabilidade que `from` transmite a `to`; o suporte não desce, exceto até fundações.
fn transmitted(from: &Placed, to: &Placed, stability: f32) -> f32 {
    use PieceKind::Foundation;
    if to.pose.pos.y < from.pose.pos.y - 0.35 && to.def.kind != Foundation {
        return 0.0;
    }
    let penalty = match to.def.role {
        _ if from.def.kind == Foundation && to.def.kind == Foundation => 0.18,
        SupportRole::VerticalSupport | SupportRole::SpanSupport => {
            if (to.pose.pos.y - from.pose.pos.y).abs() > 0.15 {
                0.16
            } else {
                0.28
            }
        }
        SupportRole::Attachment => 0.05,
        _ if matches!(
            from.def.role,
            SupportRole::Anchor | SupportRole::VerticalSupport | SupportRole::SpanSupport
        ) =>
        {
            0.18
        }
        _ => 0.36,
    };
    stability - penalty
}

/// Estabilidade (0 a 1) de cada estrutura, propagada a partir do terreno.
pub fn stabilities(placed: &[Placed]) -> Vec<f32> {
    let mut stability: Vec<f32> = placed
        .iter()
        .map(|p| if grounded(p.def, p.pose) { 1.0 } else { 0.0 })
        .collect();
    loop {
        let mut changed = false;
        for i in 0..placed.len() {
            if stability[i] <= 0.05 {
                continue;
            }
            for j in 0..placed.len() {
                if i == j {
                    continue;
                }
                let next = transmitted(&placed[i], &placed[j], stability[i]);
                if next > stability[j] + 1e-4 && next > 0.05 && connected(&placed[i], &placed[j]) {
                    stability[j] = next;
                    changed = true;
                }
            }
        }
        if !changed {
            return stability;
        }
    }
}

/// Uma peça nova em `pose` teria sustentação?
pub fn supported(def: &PieceDef, pose: Pose, placed: &[Placed]) -> bool {
    if grounded(def, pose) {
        return true;
    }
    let new = Placed {
        id: u64::MAX,
        pose,
        def,
    };
    placed
        .iter()
        .zip(stabilities(placed))
        .any(|(p, s)| s > 0.05 && transmitted(p, &new, s) > 0.05 && connected(p, &new))
}

/// Apoios de uma peça larga fora do snap (`evaluateMultiAnchorFreeSupport`):
/// sockets exatos, superfícies em todos os vãos ou terreno em todos os vãos.
pub fn free_anchors(def: &PieceDef, pose: Pose, placed: &[Placed]) -> Anchors {
    use PieceKind::*;
    let hosts = anchor_hosts(def, pose, placed, true);
    if count(&hosts).complete() {
        return count(&hosts);
    }
    let stability = stabilities(placed);
    let mut used: Vec<u64> = hosts.iter().flatten().map(|h| h.0).collect();
    let mut matched = 0;
    for (anchor, socket) in world_anchors(def, pose).zip(&hosts) {
        if socket.is_some() {
            matched += 1;
            continue;
        }
        if def.layout == Some(Layout::FacadeLinear) {
            continue;
        }
        let resting = placed.iter().zip(&stability).find(|(p, s)| {
            let top = p.pose.pos.y + p.def.size.y;
            let local = rotate_xz(anchor.xz() - p.pose.pos.xz(), -p.pose.yaw).abs();
            **s > 0.05
                && matches!(
                    p.def.kind,
                    Foundation | Ceiling | Pillar | Wall | WindowWall | Doorway
                )
                && used.iter().filter(|id| **id == p.id).count() < p.def.anchors.len()
                && (anchor.y - top).abs() <= 0.28
                && local.x <= p.def.size.x * 0.5 + 0.12
                && local.y <= (p.def.size.z * 0.5 + 0.18).max(0.35)
        });
        if let Some((p, _)) = resting {
            used.push(p.id);
            matched += 1;
        }
    }
    let required = def.anchors.len();
    // Terreno só vale se nenhum vão estiver apoiado em estrutura: nada de balanço parcial.
    if matched == 0 && def.on_terrain {
        matched = world_anchors(def, pose)
            .filter(|a| a.y.abs() <= 0.32)
            .count();
    }
    Anchors { matched, required }
}
