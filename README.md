# MythForge Frontier

Protótipo de RPG de ação 3D com câmera isométrica, em Rust + Bevy 0.20.1.

![Onda Sísmica em ação](docs/screenshot.png)

## Como rodar

Requer [Rust](https://rustup.rs) **1.97.1 ou mais novo** (`rustup update stable`).

- **Windows:** instale também o "Desktop development with C++" (Visual Studio Build Tools).
- **macOS:** `xcode-select --install`.
- **Ubuntu/Debian:** `sudo apt install build-essential pkg-config libasound2-dev libudev-dev`
  e um driver Vulkan (`mesa-vulkan-drivers`). Em Wayland o jogo roda via XWayland.

```bash
cargo run --release   # jogar
cargo test            # testes (não precisam de janela nem de GPU)
```

A primeira compilação demora alguns minutos.

## Controles

| Tecla | Ação |
|---|---|
| WASD | Mover |
| Botão esquerdo | Combo do item em uso (espada: corte, revés, estocada; senão soco, cruzado, chute). No modo construtor, posiciona a peça |
| Z | Investida: avança, fere quem estiver no caminho e fica invulnerável (4 s) |
| X | Onda Sísmica: dano em área, empurra e interrompe (8 s) |
| C | Lança Arcana: projétil que atravessa e deixa lento (6 s) |
| 1 a 6 | Selecionar o slot (consumíveis são usados); no modo construtor, escolher a peça |
| 7 | Entrar no modo construtor / sair |
| R | Girar a peça (modo construtor) |
| F | Abrir ou fechar a porta próxima |
| E | Abrir/fechar inventário (pausa o jogo) |
| Esc | Fechar inventário |
| R | Reiniciar depois de morrer (mantém nível e itens) |

O inimigo dá 60 de EXP e 1 poção, e reaparece após 5 s. O nível `n` pede `100 × n` de EXP
e cada nível dá +10 de vida e +10% de dano.

## Construção

Tecla 7 ativa o modo construtor (sem ataques nem habilidades). Os slots 1 a 6 passam a
mostrar peças; para trocar, abra o inventário (E) e leve uma peça até a fileira de
construção. A prévia fica verde quando a posição é válida e vermelha quando não é, com o
motivo acima da hotbar. Cada peça posta sai do inventário.

- Fundações vão no chão, em grade de 3 m. Pilares e paredes exigem fundação.
- A porta exige um batente. Tetos exigem parede ou pilar (ou um teto vizinho apoiado).
- O triângulo se ajusta à ponta do teto `/\`; coloque o teto antes dele.

## Organização

| Arquivo (`src/`) | Responsabilidade |
|---|---|
| `config.rs` | Todo o balanceamento |
| `player.rs`, `combat.rs`, `abilities.rs`, `enemy.rs` | Regras de jogo |
| `progression.rs`, `inventory.rs` | EXP, níveis e itens |
| `building.rs`, `building_view.rs` | Encaixe e regras de construção; malhas e prévia |
| `voxel_models.rs`, `animation.rs`, `arena.rs`, `camera.rs` | Cena 3D |
| `ui.rs`, `effects.rs`, `audio.rs` | HUD, efeitos e som |

`LogicPlugin` não depende de janela nem de GPU, por isso o combate é testado de ponta a ponta.
Modelos, ícones e sons são gerados por código; o único arquivo externo é a fonte
DejaVu Sans Mono (licença em `assets/fonts/`), usada por causa dos acentos.

Para GPU integrada: sem sombras dinâmicas (há sombras falsas), sem pós-processamento,
e cada parte do corpo é uma única malha só com as faces visíveis.

## Limitações conhecidas

- Um inimigo por vez, sem desvio de obstáculos (ele desliza nas paredes, mas não contorna).
- Construção com um só andar, sem demolir peças nem repor estoque.
- Não há ferramentas; a única arma é a Espada de Ferro.
- Nada é salvo entre execuções.
- Sem menu, pausa dedicada, controle (gamepad) ou remapeamento de teclas.
- Cristal, minério e runa são itens de teste, sem uso.
- O HUD tem tamanho fixo e não se adapta a janelas muito pequenas.
