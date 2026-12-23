//! Valores de balanceamento. Mude aqui sem tocar na lógica.

pub const ARENA_HALF: f32 = 12.0;
pub const BODY_RADIUS: f32 = 0.45;

pub const PLAYER_HP: f32 = 100.0;
pub const PLAYER_SPEED: f32 = 5.5;
pub const HP_PER_LEVEL: f32 = 10.0;
pub const DAMAGE_PER_LEVEL: f32 = 0.10;

#[derive(Clone, Copy)]
pub struct AttackDef {
    pub duration: f32,
    /// Janela (em segundos desde o início) em que o golpe causa dano.
    pub active: (f32, f32),
    pub damage: f32,
    /// Distância do centro da hitbox à frente do jogador.
    pub reach: f32,
    pub radius: f32,
    pub push: f32,
    /// A partir de `ENEMY_INTERRUPT` segundos o golpe interrompe o inimigo.
    pub stagger: f32,
}

const fn attack(
    duration: f32,
    active: (f32, f32),
    damage: f32,
    reach: f32,
    radius: f32,
    push: f32,
    stagger: f32,
) -> AttackDef {
    AttackDef {
        duration,
        active,
        damage,
        reach,
        radius,
        push,
        stagger,
    }
}

/// Soco direito, soco esquerdo, chute.
pub const COMBO: [AttackDef; 3] = [
    attack(0.30, (0.10, 0.18), 10.0, 1.00, 0.70, 2.0, 0.15),
    attack(0.34, (0.12, 0.21), 14.0, 1.05, 0.75, 3.0, 0.20),
    attack(0.56, (0.24, 0.36), 30.0, 1.25, 1.00, 10.0, 0.60),
];
/// Corte, revés, estocada.
pub const SWORD_COMBO: [AttackDef; 3] = [
    attack(0.36, (0.14, 0.23), 18.0, 1.45, 0.90, 2.5, 0.20),
    attack(0.38, (0.14, 0.24), 20.0, 1.45, 0.90, 3.0, 0.25),
    attack(0.52, (0.22, 0.32), 34.0, 1.90, 0.70, 8.0, 0.55),
];
/// Tempo para clicar de novo depois que um golpe termina.
pub const COMBO_WINDOW: f32 = 0.55;

/// Recargas de Z, X e C.
pub const COOLDOWNS: [f32; 3] = [4.0, 8.0, 6.0];
pub const DASH_TIME: f32 = 0.22;
pub const DASH_SPEED: f32 = 21.0;
pub const DASH_DAMAGE: f32 = 22.0;
pub const SLAM_TIME: f32 = 0.70;
pub const SLAM_IMPACT: f32 = 0.40;
pub const SLAM_RADIUS: f32 = 3.6;
pub const SLAM_DAMAGE: f32 = 35.0;
pub const CAST_TIME: f32 = 0.40;
pub const CAST_RELEASE: f32 = 0.20;
pub const BOLT_SPEED: f32 = 14.0;
pub const BOLT_LIFE: f32 = 1.1;
pub const BOLT_DAMAGE: f32 = 18.0;
pub const SLOW_TIME: f32 = 3.0;
pub const SLOW_FACTOR: f32 = 0.45;

pub const ENEMY_HP: f32 = 150.0;
pub const ENEMY_SPEED: f32 = 3.0;
pub const ENEMY_DETECT: f32 = 9.0;
pub const ENEMY_LEASH: f32 = 15.0;
pub const ENEMY_RANGE: f32 = 1.6;
pub const ENEMY_ATTACK_TIME: f32 = 1.0;
pub const ENEMY_IMPACT: f32 = 0.60;
pub const ENEMY_DAMAGE: f32 = 12.0;
pub const ENEMY_COOLDOWN: f32 = 1.4;
pub const ENEMY_INTERRUPT: f32 = 0.35;
pub const ENEMY_XP: u32 = 60;
pub const ENEMY_RESPAWN: f32 = 5.0;
