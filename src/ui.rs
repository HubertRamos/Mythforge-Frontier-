//! HUD inferior, inventário, números de dano e mensagens.
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::UiGlobalTransform,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use crate::{
    abilities::{Abilities, NAMES},
    building::BuildState,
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
/// Posições em `Icons`, depois dos itens (6 comuns + 11 peças).
const FIST_ICON: usize = 17;
const TABLE_ICON: usize = 21;

#[derive(Component, Clone, Copy, PartialEq)]
enum Label {
    Level,
    Hp,
    Xp,
    Center,
    Info,
    /// Nome do item em uso ou estado da construção, sobre a hotbar.
    Hint,
}

#[derive(Component)]
enum Bar {
    Hp,
    Xp,
    Cooldown(usize),
}

/// Ícone e quantidade de um slot; `true` = hotbar na tela (mostra peças no modo construtor).
#[derive(Component)]
struct ItemIcon(usize, bool);
#[derive(Component)]
struct ItemCount(usize, bool);
#[derive(Component)]
struct CooldownText(usize);
#[derive(Component)]
struct InvSlot(usize);
#[derive(Component)]
struct InventoryPanel;
/// Slots 1 a 6 da hotbar na tela.
#[derive(Component)]
struct HudSlot(usize);
/// O slot 7, da mesa de construção.
#[derive(Component)]
struct TableSlot;
/// Linha do inventário com a hotbar de construção.
#[derive(Component)]
struct BuildRow;
#[derive(Component)]
struct BuildSlot(usize);
#[derive(Component)]
struct BuildIcon(usize);
#[derive(Component)]
struct CombatPanel;
#[derive(Component)]
struct BuildHelp;
#[derive(Component)]
struct Crosshair;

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
const SWORD: [&str; 8] = [
    "......oo", ".....ooo", "....ooo.", "#..ooo..", ".#ooo...", "..##....", ".##.#...", "##...#..",
];
const TABLE: [&str; 8] = [
    "..o.....", ".ooo..o.", "########", "########", ".#.##.#.", ".#....#.", ".######.", ".#....#.",
];
/// Um desenho por peça, na ordem de `PieceKind::ALL`.
const PIECES: [[&str; 8]; 11] = [
    [
        "........", "........", "........", "oooooooo", "########", "########", "#......#",
        "........",
    ],
    [
        "..oooo..", "...##...", "...##...", "...##...", "...##...", "...##...", "...##...",
        "..oooo..",
    ],
    [
        "oooooooo", "########", "oooooooo", "########", "oooooooo", "########", "oooooooo",
        "########",
    ],
    [
        "########", "########", "##oooo##", "##o..o##", "##o..o##", "##oooo##", "########",
        "########",
    ],
    [
        "########", "########", "##oooo##", "##o..o##", "##o..o##", "##o..o##", "##o..o##",
        "##o..o##",
    ],
    [
        ".oooooo.", ".######.", ".#oooo#.", ".######.", ".####o#.", ".######.", ".#oooo#.",
        ".######.",
    ],
    [
        "........", "........", "oooooooo", "########", "........", ".#....#.", ".#....#.",
        "........",
    ],
    [
        "......oo", ".....o##", "....o##.", "...o##..", "..o##...", ".o##....", "o##.....",
        "##......",
    ],
    [
        "........", "...oo...", "..o##o..", ".o#..#o.", "o#....#o", "#......#", "........",
        "........",
    ],
    [
        "........", "......o#", "....oo##", "..oo####", "oo######", "########", "........",
        "........",
    ],
    [
        "........", "........", "...oo...", "..o##o..", ".o####o.", "o######o", "########",
        "........",
    ],
];
const LANCE: [&str; 8] = [
    "......oo", ".....o#o", "....##o.", "...##...", "..##....", ".##.....", "##......", "#.......",
];

pub fn plugin(app: &mut App) {
    app.init_resource::<Banner>()
        .add_systems(Startup, build)
        .add_systems(
            Update,
            (
                update_hud,
                update_action_panels,
                update_crosshair,
                cursor_visibility,
                update_inventory,
                drag_items,
                damage_numbers,
            )
                .in_set(GameSet::Visual),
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
            width: px(236),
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
    // Ordem de ItemKind::index, depois punho, habilidades e mesa.
    let wood = [190, 135, 75];
    let art: Vec<_> = [
        (BOTTLE, [210, 45, 60]),
        (BOTTLE, [150, 60, 220]),
        (GEM, [60, 210, 235]),
        (ORE, [130, 130, 145]),
        (RUNE, [190, 140, 60]),
        (SWORD, [150, 100, 60]),
    ]
    .into_iter()
    .chain(PIECES.map(|rows| (rows, wood)))
    .chain([
        (FIST, [225, 165, 120]),
        (DASH, [90, 160, 255]),
        (WAVE, [255, 140, 40]),
        (LANCE, [60, 220, 240]),
        (TABLE, wood),
    ])
    .collect();
    let icons: Vec<_> = art
        .into_iter()
        .map(|(rows, c)| icon(&mut images, rows, c))
        .collect();
    let empty = Handle::<Image>::default();

    commands.spawn((
        corner(Some(10.0), Some(12.0), None, None),
        children![text(
            "WASD mover | Clique: atacar | Z X C habilidades\nE inventário | 1-6 selecionar | 7 construir | G encaixe livre | F porta | R reiniciar",
            14.0,
            Color::srgb(0.85, 0.85, 0.9)
        )],
    ));
    commands.spawn((
        Crosshair,
        Node {
            position_type: PositionType::Absolute,
            width: px(18.0),
            height: px(18.0),
            ..default()
        },
        children![
            (
                Node {
                    position_type: PositionType::Absolute,
                    width: px(2.0),
                    height: px(18.0),
                    left: px(8.0),
                    ..default()
                },
                BackgroundColor(Color::WHITE)
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    width: px(18.0),
                    height: px(2.0),
                    top: px(8.0),
                    ..default()
                },
                BackgroundColor(Color::WHITE)
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    width: px(4.0),
                    height: px(4.0),
                    left: px(7.0),
                    top: px(7.0),
                    ..default()
                },
                BackgroundColor(GOLD)
            ),
        ],
    ));
    commands.spawn((
        Node {
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..corner(Some(150.0), Some(0.0), None, None)
        },
        children![(Label::Center, text("", 34.0, GOLD))],
    ));
    commands.spawn((
        Node {
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..corner(None, Some(0.0), Some(86.0), None)
        },
        children![(Label::Hint, text("", 14.0, Color::WHITE))],
    ));

    // Inferior esquerdo: nível, HP e EXP.
    commands
        .spawn(panel(corner(None, Some(10.0), Some(10.0), None)))
        .with_children(|p| {
            p.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                ..default()
            })
            .with_children(|column| {
                column.spawn((Label::Level, text("", 16.0, GOLD)));
                bar(
                    column,
                    Bar::Hp,
                    Label::Hp,
                    Color::srgb(0.7, 0.12, 0.15),
                    20.0,
                );
                bar(
                    column,
                    Bar::Xp,
                    Label::Xp,
                    Color::srgb(0.45, 0.3, 0.8),
                    15.0,
                );
            });
        });

    // Centro: hotbar de 7 slots.
    commands
        .spawn(Node {
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..corner(None, Some(0.0), Some(10.0), None)
        })
        .with_children(|root| {
            root.spawn(panel(Node::default())).with_children(|row| {
                for i in 0..HOTBAR {
                    row.spawn((HudSlot(i), slot(56.0, DIM))).with_children(|s| {
                        s.spawn((ItemIcon(i, true), picture(empty.clone(), 32.0)));
                        s.spawn((
                            ItemCount(i, true),
                            corner(None, None, Some(0.0), Some(3.0)),
                            text("", 13.0, Color::WHITE),
                        ));
                        s.spawn(key_label(format!("{}", i + 1)));
                    });
                }
                row.spawn((TableSlot, slot(56.0, GOLD))).with_children(|s| {
                    s.spawn(picture(icons[TABLE_ICON].clone(), 36.0));
                    s.spawn(key_label("7".into()));
                    s.spawn((
                        corner(None, Some(3.0), Some(0.0), None),
                        text("Construir", 8.0, GOLD),
                    ));
                });
            });
        });

    // Inferior direito: golpes do equipamento e habilidades.
    commands
        .spawn((
            CombatPanel,
            panel(corner(None, None, Some(10.0), Some(10.0))),
        ))
        .with_children(|row| {
            row.spawn(Node {
                width: px(4),
                ..default()
            });
            for (i, key) in ["Z", "X", "C"].into_iter().enumerate() {
                row.spawn(slot(58.0, DIM)).with_children(|s| {
                    s.spawn(picture(icons[FIST_ICON + 1 + i].clone(), 28.0));
                    s.spawn((
                        Bar::Cooldown(i),
                        Node {
                            width: percent(100),
                            height: percent(0),
                            ..corner(None, Some(0.0), Some(0.0), None)
                        },
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.75)),
                    ));
                    s.spawn((
                        CooldownText(i),
                        corner(None, Some(2.0), Some(0.0), None),
                        text(NAMES[i], 9.0, Color::WHITE),
                    ));
                    s.spawn(key_label(key.into()));
                });
            }
        });
    commands
        .spawn((
            BuildHelp,
            Visibility::Hidden,
            panel(corner(None, None, Some(10.0), Some(10.0))),
        ))
        .with_children(|p| {
            p.spawn(text(
                "MODO CONSTRUTOR\nLMB posicionar\nR girar  G livre  F porta\n7 sair",
                13.0,
                GOLD,
            ));
        });

    commands
        .spawn((
            InventoryPanel,
            Visibility::Hidden,
            Node {
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..corner(Some(50.0), Some(0.0), None, None)
            },
            GlobalZIndex(10),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(8),
                    padding: UiRect::all(px(12)),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(12)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor::all(GOLD),
            ))
            .with_children(|panel| {
                panel.spawn(text("INVENTÁRIO (jogo pausado)", 18.0, GOLD));
                panel
                    .spawn(Node {
                        width: px(COLUMNS as f32 * 64.0),
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: px(5),
                        row_gap: px(5),
                        ..default()
                    })
                    .with_children(|grid| {
                        for i in 0..SLOTS {
                            grid.spawn((
                                InvSlot(i),
                                slot(58.0, if i < HOTBAR { GOLD } else { DIM }),
                            ))
                            .with_children(|s| {
                                s.spawn((ItemIcon(i, false), picture(empty.clone(), 36.0)));
                                s.spawn((
                                    ItemCount(i, false),
                                    corner(None, None, Some(1.0), Some(4.0)),
                                    text("", 14.0, Color::WHITE),
                                ));
                            });
                        }
                    });
                panel
                    .spawn((
                        BuildRow,
                        Node {
                            column_gap: px(5),
                            ..default()
                        },
                    ))
                    .with_children(|row| {
                        for i in 0..6 {
                            row.spawn((BuildSlot(i), slot(52.0, GOLD)))
                                .with_children(|s| {
                                    s.spawn((BuildIcon(i), picture(empty.clone(), 32.0)));
                                    s.spawn(key_label(format!("{}", i + 1)));
                                });
                        }
                    });
                panel.spawn((Label::Info, text("", 13.0, Color::WHITE)));
                panel.spawn(text(
                    "Arraste, ou clique na origem e no destino. E / Esc fecha.",
                    12.0,
                    DIM.lighter(0.3),
                ));
            });
        });
    commands.insert_resource(Icons(icons));
}

fn panel(node: Node) -> impl Bundle {
    (
        Node {
            padding: UiRect::all(px(6)),
            column_gap: px(4),
            align_items: AlignItems::Center,
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(10)),
            ..node
        },
        BackgroundColor(PANEL),
        BorderColor::all(GOLD),
    )
}

fn key_label(key: String) -> impl Bundle {
    (
        corner(Some(0.0), Some(3.0), None, None),
        text(key, 11.0, GOLD),
    )
}

#[allow(clippy::too_many_arguments)]
fn update_hud(
    time: Res<Time>,
    progression: Res<Progression>,
    inventory: Res<Inventory>,
    build: Res<BuildState>,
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
    let hint = if build.active {
        match (build.piece(), build.preview) {
            (Some(piece), preview) => {
                let left = inventory.count(ItemKind::Piece(piece));
                let status = preview.and_then(|p| p.check.err()).unwrap_or("");
                let mut mode = match preview.and_then(|p| p.snap) {
                    _ if build.free_snap => "POSICIONAMENTO LIVRE".to_string(),
                    Some(c) => {
                        format!("ENCAIXE: {} ({})", c.host_kind.name(), c.socket)
                    }
                    None => "SEM ENCAIXE".to_string(),
                };
                if let Some(a) = preview.and_then(|p| p.anchors) {
                    mode += &format!(" apoios {}/{}", a.matched, a.required);
                }
                format!("{} x{left}  [{mode}] {status}", piece.name())
            }
            (None, _) => "Slot vazio: abra o inventário (E)".into(),
        }
    } else {
        inventory.slots[inventory.active].map_or("Desarmado".into(), |s| s.kind.name().to_string())
    };
    for (label, mut text) in &mut labels {
        let value = match label {
            Label::Level => format!("NÍVEL {}", progression.level),
            Label::Hp => format!("HP {:.0} / {:.0}", health.current.ceil(), health.max),
            Label::Xp => format!("EXP {} / {}", progression.xp, progression.xp_to_next()),
            Label::Hint => hint.clone(),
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
    // Na tela, os slots 1 a 6 mostram peças no modo construtor.
    let shown = |i: usize| -> Option<(ItemKind, u32)> {
        let kind = ItemKind::Piece(build.bar[i]?);
        Some((kind, inventory.count(kind)))
    };
    let content = |i: usize, hud: bool| -> Option<(ItemKind, u32)> {
        if hud && build.active {
            shown(i)
        } else {
            inventory.slots[i].map(|s| (s.kind, s.quantity))
        }
    };
    for (ItemIcon(i, hud), mut image) in &mut item_icons {
        match content(*i, *hud) {
            Some((kind, quantity)) => {
                image.image = icons.0[kind.index()].clone();
                image.color = if quantity == 0 {
                    Color::srgba(1.0, 1.0, 1.0, 0.25)
                } else {
                    Color::WHITE
                };
            }
            None => image.color = Color::NONE,
        }
    }
    for (ItemCount(i, hud), mut text) in &mut counts {
        text.0 = content(*i, *hud).map_or(String::new(), |(_, q)| q.to_string());
    }
}

/// Destaques da hotbar, golpes do equipamento e troca de painel no modo construtor.
#[allow(clippy::type_complexity)]
fn update_action_panels(
    inventory: Res<Inventory>,
    build: Res<BuildState>,
    mut borders: Query<
        (&mut BorderColor, Option<&HudSlot>, Option<&TableSlot>),
        Or<(With<HudSlot>, With<TableSlot>)>,
    >,
    mut combat: Query<&mut Visibility, (With<CombatPanel>, Without<BuildHelp>)>,
    mut help: Query<&mut Visibility, With<BuildHelp>>,
) {
    for (mut border, hud, table) in &mut borders {
        let selected = if build.active {
            build.selected
        } else {
            inventory.active
        };
        let color = match (hud, table) {
            (Some(HudSlot(i)), _) if *i == selected => Color::WHITE,
            (_, Some(_)) if build.active => Color::WHITE,
            (_, Some(_)) => GOLD,
            _ => DIM,
        };
        *border = BorderColor::all(color);
    }
    for mut v in &mut combat {
        *v = if build.active {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }
    for mut v in &mut help {
        *v = if build.active {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

#[allow(clippy::type_complexity)]
fn update_inventory(
    open: Res<InventoryOpen>,
    inventory: Res<Inventory>,
    build: Res<BuildState>,
    icons: Res<Icons>,
    mut panel: Query<&mut Visibility, With<InventoryPanel>>,
    mut row: Query<&mut Node, With<BuildRow>>,
    mut build_icons: Query<(&BuildIcon, &mut ImageNode)>,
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
    for mut node in &mut row {
        node.display = if build.active {
            Display::Flex
        } else {
            Display::None
        };
    }
    for (BuildIcon(i), mut image) in &mut build_icons {
        match build.bar[*i] {
            Some(piece) => {
                image.image = icons.0[ItemKind::Piece(piece).index()].clone();
                image.color = Color::WHITE;
            }
            None => image.color = Color::NONE,
        }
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
    let default = if build.active {
        "Leve uma peça até a fileira de construção"
    } else {
        "Slots dourados = atalhos 1 a 6"
    };
    let info = inventory
        .selected
        .and_then(|i| inventory.slots[i])
        .map_or(default.into(), |s| match s.kind.heal() {
            Some(heal) => format!("{} x{} (cura {heal:.0})", s.kind.name(), s.quantity),
            None => format!("{} x{}", s.kind.name(), s.quantity),
        });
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
    build_slots: Query<(&BuildSlot, &ComputedNode, &UiGlobalTransform)>,
    mut build: ResMut<BuildState>,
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
        let over_build = build_slots
            .iter()
            .find(|(_, node, transform)| node.contains_point(**transform, cursor))
            .map(|(slot, ..)| slot.0);
        match over_build {
            Some(slot) if build.active => inventory.assign_build(slot, &mut build),
            _ => inventory.release(hovered),
        }
    }
}

fn cursor_visibility(
    open: Res<InventoryOpen>,
    build: Res<BuildState>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if let Ok(mut cursor) = cursor.single_mut() {
        // O cursor fica livre e visível durante todo o modo de construção.
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = open.0 || build.active;
    }
}

fn update_crosshair(
    build: Res<BuildState>,
    player: Query<&Transform, With<Player>>,
    camera: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut crosshair: Query<&mut Node, With<Crosshair>>,
) {
    let (Ok(player), Ok((camera, transform)), Ok(window), Ok(mut node)) = (
        player.single(),
        camera.single(),
        window.single(),
        crosshair.single_mut(),
    ) else {
        return;
    };
    if build.active {
        node.display = Display::None;
        return;
    }
    if let Ok(screen) = camera.world_to_viewport(transform, player.translation) {
        let x = screen.x + 34.0;
        let y = screen.y - 80.0;
        node.left = px(x - 9.0);
        node.top = px(y - 9.0);
        node.display = if x >= 0.0 && y >= 0.0 && x < window.width() && y < window.height() {
            Display::Flex
        } else {
            Display::None
        };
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
