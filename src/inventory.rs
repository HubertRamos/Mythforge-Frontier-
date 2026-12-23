use bevy::prelude::*;

use crate::{
    common::*,
    player::{Intent, Player},
};

pub const COLUMNS: usize = 5;
pub const SLOTS: usize = 20;
/// Os três primeiros slots são os atalhos 1, 2 e 3.
pub const HOTBAR: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    Potion,
    GreatPotion,
    Crystal,
    Iron,
    Rune,
}

impl ItemKind {
    pub const ALL: [ItemKind; 5] = [
        Self::Potion,
        Self::GreatPotion,
        Self::Crystal,
        Self::Iron,
        Self::Rune,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Potion => "Poção",
            Self::GreatPotion => "Poção Maior",
            Self::Crystal => "Cristal",
            Self::Iron => "Minério de Ferro",
            Self::Rune => "Runa Antiga",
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
}

impl Default for Inventory {
    fn default() -> Self {
        let mut slots = [None; SLOTS];
        for (i, kind, quantity) in [
            (0, ItemKind::Potion, 5),
            (1, ItemKind::GreatPotion, 2),
            (5, ItemKind::Crystal, 12),
            (6, ItemKind::Iron, 30),
            (12, ItemKind::Rune, 1),
        ] {
            slots[i] = Some(Stack { kind, quantity });
        }
        Self {
            slots,
            selected: None,
            dragging: None,
        }
    }
}

impl Inventory {
    /// Move, empilha (mesmo item) ou troca.
    pub fn move_item(&mut self, from: usize, to: usize) {
        if from == to || self.slots[from].is_none() {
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

    pub fn add(&mut self, kind: ItemKind, quantity: u32) -> bool {
        if let Some(stack) = self.slots.iter_mut().flatten().find(|s| s.kind == kind) {
            stack.quantity += quantity;
        } else if let Some(empty) = self.slots.iter_mut().find(|s| s.is_none()) {
            *empty = Some(Stack { kind, quantity });
        } else {
            return false;
        }
        true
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
                use_item.in_set(GameSet::Act),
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

fn use_item(
    intent: Res<Intent>,
    mut inventory: ResMut<Inventory>,
    mut player: Query<&mut Health, (With<Player>, Without<Dead>)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let (Some(slot), Ok(mut health)) = (intent.use_slot, player.single_mut()) else {
        return;
    };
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
