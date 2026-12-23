use bevy::prelude::*;

use crate::{
    building::{BuildState, PieceKind},
    combat::Weapon,
    common::*,
    player::{Intent, Player},
};

pub const COLUMNS: usize = 5;
pub const SLOTS: usize = 25;
/// Os seis primeiros slots são os atalhos 1 a 6 (o 7 é o modo construtor).
pub const HOTBAR: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    Potion,
    GreatPotion,
    Crystal,
    Iron,
    Rune,
    Sword,
    Piece(PieceKind),
}

impl ItemKind {
    /// Itens comuns; as peças vêm de `PieceKind::ALL`.
    pub const BASIC: [ItemKind; 6] = [
        Self::Potion,
        Self::GreatPotion,
        Self::Crystal,
        Self::Iron,
        Self::Rune,
        Self::Sword,
    ];

    /// Posição do ícone deste item.
    pub fn index(self) -> usize {
        match self {
            Self::Piece(p) => {
                Self::BASIC.len() + PieceKind::ALL.iter().position(|k| *k == p).unwrap_or(0)
            }
            other => Self::BASIC.iter().position(|k| *k == other).unwrap_or(0),
        }
    }
    pub fn is_piece(self) -> bool {
        matches!(self, Self::Piece(_))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Potion => "Poção",
            Self::GreatPotion => "Poção Maior",
            Self::Crystal => "Cristal",
            Self::Iron => "Minério de Ferro",
            Self::Rune => "Runa Antiga",
            Self::Sword => "Espada de Ferro",
            Self::Piece(p) => p.name(),
        }
    }
    pub fn heal(self) -> Option<f32> {
        match self {
            Self::Potion => Some(35.0),
            Self::GreatPotion => Some(80.0),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub kind: ItemKind,
    pub quantity: u32,
}

#[derive(Resource)]
pub struct Inventory {
    pub slots: [Option<Stack>; SLOTS],
    pub selected: Option<usize>,
    pub dragging: Option<usize>,
    /// Slot da hotbar em uso (0 a 5).
    pub active: usize,
}

impl Default for Inventory {
    fn default() -> Self {
        let mut slots = [None; SLOTS];
        for (i, kind, quantity) in [
            (0, ItemKind::Potion, 5),
            (1, ItemKind::GreatPotion, 2),
            (2, ItemKind::Sword, 1),
            (6, ItemKind::Crystal, 12),
            (7, ItemKind::Iron, 30),
            (12, ItemKind::Rune, 1),
        ] {
            slots[i] = Some(Stack { kind, quantity });
        }
        // Estoque inicial de peças, fora da hotbar normal.
        let free = [9, 10, 11, 13, 14, 15, 16, 17, 18, 20, 21];
        let amounts = [9, 8, 16, 6, 4, 4, 9, 6, 6, 6, 4];
        for ((i, piece), quantity) in free.into_iter().zip(PieceKind::ALL).zip(amounts) {
            slots[i] = Some(Stack {
                kind: ItemKind::Piece(piece),
                quantity,
            });
        }
        Self {
            slots,
            selected: None,
            dragging: None,
            active: 0,
        }
    }
}

impl Inventory {
    /// Move, empilha (mesmo item) ou troca.
    pub fn move_item(&mut self, from: usize, to: usize) {
        if from == to || self.slots[from].is_none() {
            return;
        }
        // Peças de construção nunca entram na hotbar normal (nem por troca).
        let piece = |i: usize| self.slots[i].is_some_and(|s| s.kind.is_piece());
        if (to < HOTBAR && piece(from)) || (from < HOTBAR && piece(to)) {
            return;
        }
        match (self.slots[from], &mut self.slots[to]) {
            (Some(a), Some(b)) if a.kind == b.kind => {
                b.quantity += a.quantity;
                self.slots[from] = None;
            }
            _ => self.slots.swap(from, to),
        }
    }

    /// Soltar o botão do mouse: arrastar move; clicar seleciona e um segundo clique move.
    pub fn release(&mut self, target: Option<usize>) {
        let (Some(from), Some(to)) = (self.dragging.take(), target) else {
            return;
        };
        if from != to {
            self.move_item(from, to);
            self.selected = None;
        } else if let Some(selected) = self.selected.take() {
            if selected != to {
                self.move_item(selected, to);
            }
        } else if self.slots[to].is_some() {
            self.selected = Some(to);
        }
    }

    /// Leva uma peça (arrastada ou selecionada) para a hotbar de construção.
    pub fn assign_build(&mut self, slot: usize, build: &mut BuildState) {
        let from = self.dragging.take();
        let from = self.selected.take().or(from);
        if let Some(ItemKind::Piece(piece)) = from.and_then(|i| self.slots[i]).map(|s| s.kind) {
            build.assign(slot, piece);
        }
    }

    pub fn add(&mut self, kind: ItemKind, quantity: u32) -> bool {
        if let Some(stack) = self.slots.iter_mut().flatten().find(|s| s.kind == kind) {
            stack.quantity += quantity;
        } else if let Some(empty) = self
            .slots
            .iter_mut()
            .skip(if kind.is_piece() { HOTBAR } else { 0 })
            .find(|s| s.is_none())
        {
            *empty = Some(Stack { kind, quantity });
        } else {
            return false;
        }
        true
    }

    pub fn count(&self, kind: ItemKind) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.kind == kind)
            .map(|s| s.quantity)
            .sum()
    }

    /// Gasta uma unidade; `false` se não houver.
    pub fn consume(&mut self, kind: ItemKind) -> bool {
        let slot = self
            .slots
            .iter()
            .position(|s| s.is_some_and(|s| s.kind == kind));
        if let Some(slot) = slot {
            self.take_one(slot);
        }
        slot.is_some()
    }

    pub fn weapon(&self) -> Weapon {
        match self.slots[self.active] {
            Some(Stack {
                kind: ItemKind::Sword,
                ..
            }) => Weapon::Sword,
            _ => Weapon::Unarmed,
        }
    }

    fn take_one(&mut self, slot: usize) {
        if let Some(stack) = &mut self.slots[slot] {
            stack.quantity -= 1;
            if stack.quantity == 0 {
                self.slots[slot] = None;
            }
        }
    }
}

#[derive(Resource, Default)]
pub struct InventoryOpen(pub bool);

pub fn is_closed(open: Res<InventoryOpen>) -> bool {
    !open.0
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Inventory>()
        .init_resource::<InventoryOpen>()
        .add_systems(
            Update,
            (
                toggle
                    .in_set(GameSet::Input)
                    .run_if(resource_exists::<ButtonInput<KeyCode>>),
                use_item
                    .in_set(GameSet::Act)
                    .before(crate::combat::player_attack),
            ),
        );
}

fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    mut open: ResMut<InventoryOpen>,
    mut inventory: ResMut<Inventory>,
) {
    let next = if keys.just_pressed(KeyCode::KeyE) {
        !open.0
    } else if keys.just_pressed(KeyCode::Escape) {
        false
    } else {
        return;
    };
    open.0 = next;
    inventory.selected = None;
    inventory.dragging = None;
}

/// 1 a 6 selecionam o slot; se for consumível, também é usado.
pub fn use_item(
    intent: Res<Intent>,
    build: Res<BuildState>,
    mut inventory: ResMut<Inventory>,
    mut player: Query<&mut Health, (With<Player>, Without<Dead>)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let (Some(slot), Ok(mut health)) = (intent.use_slot, player.single_mut()) else {
        return;
    };
    if build.active {
        return;
    }
    inventory.active = slot;
    let Some(heal) = inventory.slots[slot].and_then(|s| s.kind.heal()) else {
        return;
    };
    if health.current < health.max {
        health.current = (health.current + heal).min(health.max);
        inventory.take_one(slot);
        sfx.write(Sfx::Potion);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_swap_stack_and_click() {
        let mut inv = Inventory::default();
        inv.move_item(0, 19);
        assert!(inv.slots[0].is_none() && inv.slots[19].is_some());
        inv.move_item(19, 1);
        assert_eq!(inv.slots[1].unwrap().kind, ItemKind::Potion);
        assert_eq!(inv.slots[19].unwrap().kind, ItemKind::GreatPotion);
        inv.slots[3] = inv.slots[1];
        inv.move_item(3, 1);
        assert_eq!(inv.slots[1].unwrap().quantity, 10);
        // clique em A, depois clique em B
        for slot in [1, 8] {
            inv.dragging = Some(slot);
            inv.release(Some(slot));
        }
        assert_eq!(inv.slots[8].unwrap().kind, ItemKind::Potion);
    }
}
