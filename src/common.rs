//! Componentes e mensagens compartilhados.
use bevy::prelude::*;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum GameSet {
    Input,
    Act,
    Resolve,
    Visual,
}

#[derive(Component)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Health {
    pub fn full(max: f32) -> Self {
        Self { current: max, max }
    }
    pub fn ratio(&self) -> f32 {
        (self.current / self.max).clamp(0.0, 1.0)
    }
}

/// Direção (no plano XZ) para onde o personagem olha.
#[derive(Component)]
pub struct Facing(pub Vec3);

/// Estado físico de reação a golpes.
#[derive(Component, Default)]
pub struct Reaction {
    pub knockback: Vec3,
    pub flash: f32,
    pub stagger: f32,
    pub slow: f32,
}

#[derive(Component, Default)]
pub struct Dead {
    pub time: f32,
}

#[derive(Message, Clone, Copy)]
pub struct Hit {
    pub target: Entity,
    pub amount: f32,
    pub push: Vec3,
    pub stagger: f32,
    pub slow: f32,
}

#[derive(Message, Clone, Copy, PartialEq, Debug)]
pub enum Sfx {
    Swing,
    Punch,
    Kick,
    Dash,
    Slam,
    Bolt,
    Hurt,
    Death,
    LevelUp,
    Potion,
    Build,
}

/// Pedidos de efeito visual feitos pela lógica.
#[derive(Message, Clone, Copy)]
pub enum Fx {
    Slash {
        pos: Vec3,
        dir: Vec3,
        heavy: bool,
    },
    Shockwave {
        pos: Vec3,
        radius: f32,
    },
    Afterimage {
        pos: Vec3,
    },
    Sparks {
        pos: Vec3,
    },
    Trail {
        pos: Vec3,
    },
    Number {
        pos: Vec3,
        amount: f32,
        on_player: bool,
    },
}

/// Distância ignorando a altura.
pub fn flat_distance(a: Vec3, b: Vec3) -> f32 {
    a.xz().distance(b.xz())
}

pub fn flat_dir(from: Vec3, to: Vec3) -> Vec3 {
    Vec3::new(to.x - from.x, 0.0, to.z - from.z).normalize_or_zero()
}
