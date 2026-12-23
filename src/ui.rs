//! HUD inferior, inventário, números de dano e mensagens.
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::UiGlobalTransform,
    window::PrimaryWindow,
};

use crate::{
    abilities::{Abilities, NAMES},
    common::*,
    config::COOLDOWNS,
    inventory::*,
    player::Player,
    progression::Progression,
};

const PANEL: Color = Color::srgba(0.07, 0.06, 0.09, 0.94);
const SLOT: Color = Color::srgb(0.14, 0.12, 0.17);
const GOLD: Color = Color::srgb(0.85, 0.68, 0.3);
const DIM: Color = Color::srgb(0.35, 0.3, 0.35);

#[derive(Component, Clone, Copy, PartialEq)]
enum Label {
    Level,
    Hp,
    Xp,
    Center,
    Info,
}

#[derive(Component)]
enum Bar {
    Hp,
    Xp,
    Cooldown(usize),
}

/// Ícone e quantidade ligados a um slot do inventário.
#[derive(Component)]
struct ItemIcon(usize);
#[derive(Component)]
struct ItemCount(usize);
#[derive(Component)]
struct CooldownText(usize);
#[derive(Component)]
struct InvSlot(usize);
#[derive(Component)]
struct InventoryPanel;

#[derive(Component)]
struct DamageNumber {
    at: Vec3,
    age: f32,
}

#[derive(Resource)]
struct Icons(Vec<Handle<Image>>);

#[derive(Resource, Default)]
struct Banner {
    time: f32,
    level: u32,
}

/// Desenho 8x8: cada '#' vira um pixel colorido.
fn icon(images: &mut Assets<Image>, rows: [&str; 8], color: [u8; 3]) -> Handle<Image> {
    let mut data = Vec::with_capacity(256);
    for pixel in rows.iter().flat_map(|row| row.bytes()) {
        match pixel {
            b'#' => data.extend([color[0], color[1], color[2], 255]),
            b'o' => data.extend([235, 235, 245, 255]),
            _ => data.extend([0, 0, 0, 0]),
        }
    }
    images.add(Image::new(
        Extent3d {
            width: 8,
            height: 8,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}

const BOTTLE: [&str; 8] = [
    "...oo...", "...oo...", "..o##o..", ".o####o.", "o#o####o", "o######o", ".o####o.", "..oooo..",
];
const GEM: [&str; 8] = [
    "...oo...", "..o##o..", ".o####o.", "o######o", ".######.", "..####..", "...##...", "........",
];
const ORE: [&str; 8] = [
    "........", "..###...", ".##o##..", ".######.", "###o####", "#####o##", ".######.", "........",
];
const RUNE: [&str; 8] = [
    ".######.", "###oo###", "##o##o##", "####o###", "###o####", "########", "###o####", ".######.",
];
const FIST: [&str; 8] = [
    "........", ".oooooo.", ".######.", "o######.", "o######.", ".######.", "..####..", "..####..",
];
const DASH: [&str; 8] = [
    "....#...", "oo..##..", "....###.", "ooo#####", "ooo#####", "....###.", "oo..##..", "....#...",
];
const WAVE: [&str; 8] = [
    "...oo...", "...oo...", "...oo...", ".#.oo.#.", "#......#", "#.####.#", ".#....#.", "..####..",
];
const LANCE: [&str; 8] = [
    "......oo", ".....o#o", "....##o.", "...##...", "..##....", ".##.....", "##......", "#.......",
];

pub fn plugin(app: &mut App) {
    app.init_resource::<Banner>()
        .add_systems(Startup, build)
        .add_systems(
            Update,
            (update_hud, update_inventory, drag_items, damage_numbers).in_set(GameSet::Visual),
        );
}

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        TextShadow::default(),
    )
}

fn corner(top: Option<f32>, left: Option<f32>, bottom: Option<f32>, right: Option<f32>) -> Node {
    let val = |v: Option<f32>| v.map_or(Val::Auto, px);
    Node {
        position_type: PositionType::Absolute,
        top: val(top),
        left: val(left),
        bottom: val(bottom),
        right: val(right),
        ..default()
    }
}

fn slot(size: f32, border: Color) -> impl Bundle {
    (
        Node {
            width: px(size),
            height: px(size),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(6)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(SLOT),
        BorderColor::all(border),
    )
}

fn picture(image: Handle<Image>, size: f32) -> impl Bundle {
    (
        ImageNode::new(image),
        Node {
            width: px(size),
            height: px(size),
            ..default()
        },
    )
}

fn bar(parent: &mut ChildSpawnerCommands, kind: Bar, label: Label, color: Color, height: f32) {
    parent.spawn((
        Node {
            width: px(450),
            height: px(height),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(px(1)),
            ..default()
        },
        BackgroundColor(Color::BLACK),
        BorderColor::all(DIM),
        children![
            (
                kind,
                Node {
                    width: percent(100),
                    height: percent(100),
                    ..corner(Some(0.0), Some(0.0), None, None)
                },
                BackgroundColor(color),
            ),
            (label, text("", height - 5.0, Color::WHITE)),
        ],
    ));
}

fn build(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
) {
    // A fonte padrão do Bevy não tem acentos; esta substitui a padrão.
    let font = include_bytes!("../assets/fonts/DejaVuSansMono-Bold.ttf");
    if let Err(error) = fonts.insert(AssetId::default(), Font::from_bytes(font.to_vec())) {
        error!("fonte não carregada: {error}");
    }
    // Ordem de ItemKind::ALL, seguida dos quatro golpes.
    let art = [
        (BOTTLE, [210, 45, 60]),
        (BOTTLE, [150, 60, 220]),
        (GEM, [60, 210, 235]),
        (ORE, [130, 130, 145]),
        (RUNE, [190, 140, 60]),
        (FIST, [225, 165, 120]),
        (DASH, [90, 160, 255]),
        (WAVE, [255, 140, 40]),
        (LANCE, [60, 220, 240]),
    ];
    let icons: Vec<_> = art
        .into_iter()
        .map(|(rows, c)| icon(&mut images, rows, c))
        .collect();
    let empty = Handle::<Image>::default();

    commands.spawn((
        corner(Some(10.0), Some(12.0), None, None),
        children![text(
            "WASD mover | Clique: combo | Z X C habilidades\nE inventário | 1-3 usar item | R reiniciar",
            14.0,
            Color::srgb(0.85, 0.85, 0.9)
        )],
    ));
    commands.spawn((
        Node {
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..corner(Some(150.0), Some(0.0), None, None)
        },
        children![(Label::Center, text("", 34.0, GOLD))],
    ));

    commands
        .spawn(Node {
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..corner(None, Some(0.0), Some(10.0), None)
        })
        .with_children(|root| {
            root.spawn((
                Node {
                    padding: UiRect::all(px(12)),
                    column_gap: px(16),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(12)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(GOLD),
            ))
            .with_children(|panel| {
                panel.spawn((
                    slot(76.0, GOLD),
                    children![(Label::Level, text("", 20.0, GOLD))],
                ));
                panel
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6),
                        ..default()
                    })
                    .with_children(|column| {
                        bar(
                            column,
                            Bar::Hp,
                            Label::Hp,
                            Color::srgb(0.7, 0.12, 0.15),
                            22.0,
                        );
                        bar(
                            column,
                            Bar::Xp,
                            Label::Xp,
                            Color::srgb(0.45, 0.3, 0.8),
                            16.0,
                        );
                        column
                            .spawn(Node {
                                column_gap: px(5),
                                justify_content: JustifyContent::Center,
                                ..default()
                            })
                            .with_children(|row| {
                                for (i, key) in ["LMB", "Z", "X", "C", "1", "2", "3"]
                                    .into_iter()
                                    .enumerate()
                                {
                                    row.spawn(slot(60.0, DIM)).with_children(|s| {
                                        if i < 4 {
                                            s.spawn(picture(icons[5 + i].clone(), 32.0));
                                        } else {
                                            s.spawn((
                                                ItemIcon(i - 4),
                                                picture(empty.clone(), 32.0),
                                            ));
                                            s.spawn((
                                                ItemCount(i - 4),
                                                corner(None, None, Some(0.0), Some(3.0)),
                                                text("", 14.0, Color::WHITE),
                                            ));
                                        }
                                        if (1..4).contains(&i) {
                                            s.spawn((
                                                Bar::Cooldown(i - 1),
                                                Node {
                                                    width: percent(100),
                                                    height: percent(0),
                                                    ..corner(None, Some(0.0), Some(0.0), None)
                                                },
                                                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.75)),
                                            ));
                                            s.spawn((
                                                CooldownText(i - 1),
                                                corner(None, None, Some(1.0), Some(3.0)),
                                                text(NAMES[i - 1], 10.0, Color::WHITE),
                                            ));
                                        }
                                        s.spawn((
                                            corner(Some(0.0), Some(3.0), None, None),
                                            text(key, 12.0, GOLD),
                                        ));
                                    });
                                }
                            });
                    });
            });
        });

    commands
        .spawn((
            InventoryPanel,
            Visibility::Hidden,
            Node {
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..corner(Some(90.0), Some(0.0), None, None)
            },
            GlobalZIndex(10),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(10),
                    padding: UiRect::all(px(16)),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(12)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(GOLD),
            ))
            .with_children(|panel| {
                panel.spawn(text("INVENTÁRIO (jogo pausado)", 20.0, GOLD));
                panel
                    .spawn(Node {
                        width: px(COLUMNS as f32 * 70.0),
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: px(6),
                        row_gap: px(6),
                        ..default()
                    })
                    .with_children(|grid| {
                        for i in 0..SLOTS {
                            grid.spawn((
                                InvSlot(i),
                                slot(64.0, if i < HOTBAR { GOLD } else { DIM }),
                            ))
                            .with_children(|s| {
                                s.spawn((ItemIcon(i), picture(empty.clone(), 40.0)));
                                s.spawn((
                                    ItemCount(i),
                                    corner(None, None, Some(1.0), Some(4.0)),
                                    text("", 15.0, Color::WHITE),
                                ));
                            });
                        }
                    });
                panel.spawn((Label::Info, text("", 14.0, Color::WHITE)));
                panel.spawn(text(
                    "Arraste, ou clique na origem e no destino. E / Esc fecha.",
                    12.0,
                    DIM.lighter(0.3),
                ));
            });
        });
    commands.insert_resource(Icons(icons));
}

#[allow(clippy::too_many_arguments)]
fn update_hud(
    time: Res<Time>,
    progression: Res<Progression>,
    inventory: Res<Inventory>,
    icons: Res<Icons>,
    mut banner: ResMut<Banner>,
    player: Query<(&Health, &Abilities, Has<Dead>), With<Player>>,
    mut bars: Query<(&Bar, &mut Node)>,
    mut labels: Query<(&Label, &mut Text), Without<CooldownText>>,
    mut cooldowns: Query<(&CooldownText, &mut Text), Without<ItemCount>>,
    mut item_icons: Query<(&ItemIcon, &mut ImageNode)>,
    mut counts: Query<(&ItemCount, &mut Text), (Without<Label>, Without<CooldownText>)>,
) {
    let Ok((health, abilities, dead)) = player.single() else {
        return;
    };
    if banner.level == 0 {
        banner.level = progression.level;
    }
    if progression.level > banner.level {
        banner.level = progression.level;
        banner.time = 2.5;
    }
    banner.time = (banner.time - time.delta_secs()).max(0.0);

    for (bar, mut node) in &mut bars {
        match *bar {
            Bar::Hp => node.width = percent(health.ratio() * 100.0),
            Bar::Xp => {
                node.width =
                    percent(progression.xp as f32 / progression.xp_to_next() as f32 * 100.0)
            }
            Bar::Cooldown(i) => node.height = percent(abilities.cooldown[i] / COOLDOWNS[i] * 100.0),
        }
    }
    for (label, mut text) in &mut labels {
        let value = match label {
            Label::Level => format!("NV {}", progression.level),
            Label::Hp => format!("HP {:.0} / {:.0}", health.current.ceil(), health.max),
            Label::Xp => format!("EXP {} / {}", progression.xp, progression.xp_to_next()),
            Label::Center if dead => "VOCÊ CAIU - pressione R".into(),
            Label::Center if banner.time > 0.0 => format!("NÍVEL {}!", banner.level),
            Label::Center => String::new(),
            Label::Info => continue,
        };
        if text.0 != value {
            text.0 = value;
        }
    }
    for (CooldownText(i), mut text) in &mut cooldowns {
        let left = abilities.cooldown[*i];
        text.0 = if left > 0.0 {
            format!("{left:.1}s")
        } else {
            NAMES[*i].into()
        };
    }
    for (ItemIcon(i), mut image) in &mut item_icons {
        match inventory.slots[*i] {
            Some(stack) => {
                let index = ItemKind::ALL
                    .iter()
                    .position(|k| *k == stack.kind)
                    .unwrap_or(0);
                image.image = icons.0[index].clone();
                image.color = Color::WHITE;
            }
            None => image.color = Color::NONE,
        }
    }
    for (ItemCount(i), mut text) in &mut counts {
        text.0 = inventory.slots[*i].map_or(String::new(), |s| s.quantity.to_string());
    }
}

fn update_inventory(
    open: Res<InventoryOpen>,
    inventory: Res<Inventory>,
    mut panel: Query<&mut Visibility, With<InventoryPanel>>,
    mut slots: Query<(&InvSlot, &mut BorderColor)>,
    mut labels: Query<(&Label, &mut Text)>,
) {
    for mut visibility in &mut panel {
        *visibility = if open.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (InvSlot(i), mut border) in &mut slots {
        let color = if inventory.selected == Some(*i) {
            Color::WHITE
        } else if *i < HOTBAR {
            GOLD
        } else {
            DIM
        };
        *border = BorderColor::all(color);
    }
    let info = inventory.selected.and_then(|i| inventory.slots[i]).map_or(
        "Slots dourados = atalhos 1, 2 e 3".into(),
        |s| match s.kind.heal() {
            Some(heal) => format!("{} x{} (cura {heal:.0})", s.kind.name(), s.quantity),
            None => format!("{} x{}", s.kind.name(), s.quantity),
        },
    );
    for (label, mut text) in &mut labels {
        if *label == Label::Info && text.0 != info {
            text.0.clone_from(&info);
        }
    }
}

fn drag_items(
    mouse: Res<ButtonInput<MouseButton>>,
    open: Res<InventoryOpen>,
    window: Query<&Window, With<PrimaryWindow>>,
    slots: Query<(&InvSlot, &ComputedNode, &UiGlobalTransform)>,
    mut inventory: ResMut<Inventory>,
) {
    let cursor = window
        .single()
        .ok()
        .and_then(|w| w.physical_cursor_position());
    let (true, Some(cursor)) = (open.0, cursor) else {
        return;
    };
    let hovered = slots
        .iter()
        .find(|(_, node, transform)| node.contains_point(**transform, cursor))
        .map(|(slot, ..)| slot.0);
    if mouse.just_pressed(MouseButton::Left) {
        inventory.dragging = hovered;
    }
    if mouse.just_released(MouseButton::Left) {
        inventory.release(hovered);
    }
}

fn damage_numbers(
    mut commands: Commands,
    time: Res<Time>,
    mut messages: MessageReader<Fx>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut numbers: Query<(Entity, &mut DamageNumber, &mut Node)>,
) {
    for fx in messages.read() {
        if let Fx::Number {
            pos,
            amount,
            on_player,
        } = *fx
        {
            let color = if on_player {
                Color::srgb(1.0, 0.3, 0.25)
            } else {
                Color::srgb(1.0, 0.92, 0.3)
            };
            commands.spawn((
                DamageNumber { at: pos, age: 0.0 },
                corner(Some(-100.0), Some(-100.0), None, None),
                text(format!("{amount:.0}"), 22.0, color),
            ));
        }
    }
    let Ok((camera, transform)) = camera.single() else {
        return;
    };
    for (entity, mut number, mut node) in &mut numbers {
        number.age += time.delta_secs();
        if let Ok(screen) =
            camera.world_to_viewport(transform, number.at + Vec3::Y * (0.6 + number.age * 1.5))
        {
            node.left = px(screen.x - 10.0);
            node.top = px(screen.y - 10.0);
        }
        if number.age > 0.7 {
            commands.entity(entity).despawn();
        }
    }
}
