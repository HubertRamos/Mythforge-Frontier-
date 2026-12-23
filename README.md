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
| Botão esquerdo | Combo: soco, soco, chute (mira no cursor) |
| Z | Investida: avança, fere quem estiver no caminho e fica invulnerável (4 s) |
| X | Onda Sísmica: dano em área, empurra e interrompe (8 s) |
| C | Lança Arcana: projétil que atravessa e deixa lento (6 s) |
| 1, 2, 3 | Usar o item dos três primeiros slots |
| E | Abrir/fechar inventário (pausa o jogo) |
| Esc | Fechar inventário |
| R | Reiniciar depois de morrer (mantém nível e itens) |

O inimigo dá 60 de EXP e 1 poção, e reaparece após 5 s. O nível `n` pede `100 × n` de EXP
e cada nível dá +10 de vida e +10% de dano.

## Organização

| Arquivo (`src/`) | Responsabilidade |
|---|---|
| `config.rs` | Todo o balanceamento |
| `player.rs`, `combat.rs`, `abilities.rs`, `enemy.rs` | Regras de jogo |
| `progression.rs`, `inventory.rs` | EXP, níveis e itens |
| `voxel_models.rs`, `animation.rs`, `arena.rs`, `camera.rs` | Cena 3D |
| `ui.rs`, `effects.rs`, `audio.rs` | HUD, efeitos e som |

`LogicPlugin` não depende de janela nem de GPU, por isso o combate é testado de ponta a ponta.
Modelos, ícones e sons são gerados por código; o único arquivo externo é a fonte
DejaVu Sans Mono (licença em `assets/fonts/`), usada por causa dos acentos.

Para GPU integrada: sem sombras dinâmicas (há sombras falsas), sem pós-processamento,
e cada parte do corpo é uma única malha só com as faces visíveis.

## Limitações conhecidas

- Um inimigo por vez, sem desvio de obstáculos (a arena é livre).
- Nada é salvo entre execuções.
- Sem menu, pausa dedicada, controle (gamepad) ou remapeamento de teclas.
- Cristal, minério e runa são itens de teste, sem uso.
- O HUD tem tamanho fixo e não se adapta a janelas muito pequenas.
