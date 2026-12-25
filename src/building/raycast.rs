//! Raio do cursor contra o volume real das peças (`buildingRaycast.ts`).
use bevy::math::{Vec2, Vec3};

use super::catalog::ROOF_HEIGHT;
use super::snap::Pose;
use super::{CELL, FLOOR, PieceKind, Structure, WALL_HEIGHT, rotate_xz};

/// Direção de visão da câmera isométrica ortográfica (ver `camera.rs`).
const VIEW: Vec3 = Vec3::splat(-0.577_350_26);

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub point: Vec3,
    pub id: Option<u64>,
}

/// Caixas locais `(mínimo, máximo)` que o cursor enxerga.
fn boxes(kind: PieceKind) -> Vec<(Vec3, Vec3)> {
    let b = |x0, y0, z0, x1, y1, z1| (Vec3::new(x0, y0, z0), Vec3::new(x1, y1, z1));
    let h = CELL * 0.5;
    let w = WALL_HEIGHT;
    let strips = |along_x: bool, height: fn(f32) -> f32| {
        (0..6)
            .map(|i| {
                let from = -h + i as f32 * CELL / 6.0;
                let to = from + CELL / 6.0;
                let top = height((from + to) * 0.5 / CELL + 0.5) * ROOF_HEIGHT + 0.5;
                if along_x {
                    b(from, 0.0, -h, to, top, h)
                } else {
                    b(-h, 0.0, from, h, top, to)
                }
            })
            .collect()
    };
    match kind {
        PieceKind::Foundation | PieceKind::Ceiling => vec![b(-h, 0.0, -h, h, FLOOR, h)],
        PieceKind::Pillar => vec![b(-0.25, 0.0, -0.25, 0.25, w, 0.25)],
        PieceKind::Wall | PieceKind::WindowWall => vec![b(-h, 0.0, -0.25, h, w, 0.25)],
        PieceKind::Doorway => vec![
            b(-h, 0.0, -0.25, -0.75, w, 0.25),
            b(0.75, 0.0, -0.25, h, w, 0.25),
            b(-0.75, 2.5, -0.25, 0.75, w, 0.25),
        ],
        PieceKind::Door => vec![b(-0.75, 0.0, -0.125, 0.75, 2.5, 0.125)],
        PieceKind::Slope => strips(false, |t| 1.0 - t),
        PieceKind::DoubleSlope => strips(true, |t| 1.0 - (2.0 * t - 1.0).abs()),
        PieceKind::Gable => strips(true, |t| t)
            .into_iter()
            .map(|(a, c)| (a.with_z(-0.25), c.with_z(0.25)))
            .collect(),
        PieceKind::DoubleGable => strips(true, |t| 1.0 - (2.0 * t - 1.0).abs())
            .into_iter()
            .map(|(a, c)| (a.with_z(-0.25), c.with_z(0.25)))
            .collect(),
    }
}

fn enter(origin: Vec3, dir: Vec3, (min, max): (Vec3, Vec3)) -> Option<f32> {
    let (a, b) = ((min - origin) / dir, (max - origin) / dir);
    let near = a.min(b).max_element();
    let far = a.max(b).min_element();
    (near <= far && far >= 0.0).then_some(near)
}

/// `ground` é o ponto do chão (y = 0) sob o cursor.
pub fn cast(ground: Vec3, structures: &[(u64, Structure)]) -> Hit {
    let origin = ground - VIEW * 70.0;
    let mut best: Option<(f32, u64)> = None;
    for (id, s) in structures {
        let pose: Pose = s.pose();
        let local = |v: Vec3| {
            let xz = rotate_xz(Vec2::new(v.x, v.z), -pose.yaw);
            Vec3::new(xz.x, v.y, xz.y)
        };
        let (o, d) = (local(origin - pose.pos), local(VIEW));
        for b in boxes(s.kind) {
            if let Some(t) = enter(o, d, b)
                // Faces coincidentes: vence o menor id, seja qual for a ordem da consulta.
                && best.is_none_or(|(n, other)| t < n - 1e-4 || (t <= n + 1e-4 && *id < other))
            {
                best = Some((t, *id));
            }
        }
    }
    match best {
        Some((t, id)) => Hit {
            point: origin + VIEW * t,
            id: Some(id),
        },
        None => Hit {
            point: ground,
            id: None,
        },
    }
}
