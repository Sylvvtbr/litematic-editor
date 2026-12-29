# <img src="icone.png" width="52" alt="Ícone do Editor de Litematic"> Editor de Schematic / Litematic

[English](README.md)

Programa desktop em **Rust** para trocar os materiais de um arquivo `.litematic`
(Minecraft Java Edition, formato do mod Litematica), mantendo a estrutura do
schematic intacta.

## Edições

| Executável | Descrição |
| --- | --- |
| `litematic-editor.exe` | **Versão principal** — inclui o visualizador 3D em tempo real com texturas oficiais do Minecraft |
| `litematic-editor-lite.exe` | **Versão leve** — compacta, sem o visualizador 3D (~11 MB) |

Ambas compartilham o mesmo editor de materiais, a checklist de itens e o progresso salvo automaticamente.

## Compatibilidade

Atualmente compatível com a versão atual do **Minecraft Java Edition 26.4.1**
(catálogo integral de 1.311 blocos, com nomes em português do Brasil e inglês).
Schematics de outras versões continuam legíveis desde que os IDs dos blocos
existan no catálogo; blocos de versões mais antigas ou mods são preservados caso
não sejam substituídos.

## Como usar

No topo há duas abas: **Lista de Materiais** (edição da schematic) e
**Checklist de Itens** (calculadora de coleta).

### Aba Lista de Materiais

1. Execute `target/release/litematic-editor.exe` (ou `cargo run --release`).
2. Clique no botão de pasta (ou arraste um `.litematic` para a janela, ou passe o
   caminho como argumento) para carregar a schematic.
3. No meio da tela aparecem duas listas com **scroll sincronizado**:
   - **Originais:** blocos usados na schematic (sem propriedades/estados, agrupados
     por ID base; ar é omitido).
   - **Suas Escolhas:** clique em qualquer linha para abrir o seletor de blocos.
4. No seletor, digite o nome em português, inglês ou o ID técnico
   (ex.: `tijolos`, `stone_bricks`, `deepslate`) e escolha o bloco substituto.
   Use `↑`/`↓` + `Enter`, ou clique. "Restaurar original" desfaz a troca da linha.
5. Marque **Exportar lista de materiais como .Json** ao lado de **Salvar Como...**
   para gerar também um `.json` compatível com o Litematica junto do `.litematic`
   salvo (considerando as substituições e as regras de contagem de itens do mod
   para portas, lajes duplas, velas, neve, etc.).
6. Clique em **Salvar Como...** para abrir a janela padrão do Windows e escolher
   nome e local do novo `.litematic`. O arquivo original não é alterado.

### Aba Checklist de Itens

1. Clique no botão de pasta ao lado de **Json dos Materiais** para adicionar um ou
   mais `.json` exportados pelo Litematica (também pode arrastá-los para a janela
   ou passá-los como argumento).
2. Para cada JSON carregado, informe **Vezes Construída** para multiplicar todos
   os seus itens (ex.: `3` para coletar materiais de três cópias).
3. Os materiais são somados e listados com caixa de seleção, ícone e quantidade.
   Marque os itens conforme for coletando; **Limpar marcas** zera as marcações.
4. Passe o mouse sobre um item para ver um overlay com a decomposição da
   quantidade em Shulkerboxes (27 stacks de 64), Stacks (64) e itens soltos —
   por exemplo: `4 Shulkerbox + 1 Stack + 1 item = 6977`.
5. O progresso é **salvo automaticamente** em
   `%APPDATA%/LitematicEditor/checklist_state.json` (todas as listas de materiais
   carregadas, seus multiplicadores e itens marcados) e restaurado ao reabrir o
   programa. Também é possível usar **Exportar checklist...** para gerar um arquivo
   portátil e importá-lo depois pelo mesmo botão de pasta **Json dos Materiais**
   (ou arrastando o arquivo para a janela).

### Visualizador 3D (versão principal)

Um render 3D compacto fica **no lado direito da aba Lista de Materiais**, com as
texturas oficiais 16×16 dos blocos e um chão com grade. Toda substituição de
material feita no programa aparece **em tempo real**, sem recarregar a schematic.

- **Arrastar com botão esquerdo:** girar o modelo
- **Scroll do mouse:** aproximar / afastar
- **Arrastar com botão direito ou do meio:** mover a câmera
- **Botões ao lado do viewport:** resetar câmera, presets isométrica/topo/frente/lateral,
  zoom +/−, grade, ortográfica ↔ perspectiva, blocos transparentes, corte por camada,
  além de um slider de altura abaixo do viewport.

### Idioma

Português do Brasil e Inglês, detectados automaticamente pela linguagem da
interface do Windows (`GetUserDefaultUILanguage`). No canto superior direito há
um seletor para trocar manualmente ou voltar a *Automático*.
Também é possível forçar via `LITEMATIC_LANG=pt-BR` / `en` ou `--pt-br` / `--en`.

## Planos para o futuro

- [x] Pré-visualizador 3D da schematic (texturas oficiais, grade, girar/zoom)
- [x] Alterações de materiais em tempo real no visualizador
- [x] Gerador de planner de coleta de itens (checklist com multiplicadores e decomposição em packs)
- [ ] Suporte para Mods (Se possível)
- [ ] Futura integração in-game com mods

## O que é preservado / ajustado ao salvar

- `BlockStates` (posições e índices da paleta), `Position`, `Size`,
  `Metadata`, `Entities`, `PendingBlockTicks`, `PendingFluidTicks` e demais tags
  NBT são preservados.
- Cada entrada da `BlockStatePalette` com o ID substituído recebe o novo `Name`.
  As `Properties` são filtradas para manter apenas propriedades válidas no bloco
  novo e completar as obrigatórias com valores padrão válidos.
- `TileEntities` cujo `id` foi substituído têm o `id` atualizado quando o bloco
  novo possui block entity; caso contrário, a tile entity obsoleta é removida.
- `TotalBlocks` e `TimeModified` do `Metadata` são atualizados.
- Suporta `.litematic` em NBT gzip (padrão), NBT cru e ZIP contendo `schematic.nbt`.

## Dados embutidos

O executável é único e funciona offline:

- `assets/blocks.json`: catálogo integral de **1.311 blocos** do Minecraft Java
  26.4.1 com nome em inglês, nome em PT-BR (tradução oficial) e propriedades
  permitidas por bloco.
- `assets/icons.bin`: **1.311 ícones PNG 48×48** empacotados, gerados a partir de
  [Owen1212055/mc-assets](https://github.com/Owen1212055/mc-assets) (renders de
  itens, 1.154 blocos) e do catálogo Crafting Codex para os 157 blocos sem forma
  de item.
- `assets/window_icon.png` / `window_icon.ico`: versão redimensionada do ícone do
  projeto, embutida na janela e no executável Windows.

Para regenerar os dados (precisa de Python 3 + Pillow e acesso à internet na
primeira execução):

```powershell
python tools\build_catalog.py
```

Os downloads brutos são guardados em `tools\cache\`.

## Créditos e autoria

- O ícone (`icone.png`) foi **baseado no ícone original do mod Litematica**, mas
  foi **feito à mão por mim**.
- O código deste projeto foi desenvolvido **com auxílio de inteligência artificial**.
- Catálogo e traduções: [misode/mcmeta](https://github.com/misode/mcmeta),
  [PrismarineJS/minecraft-data](https://github.com/PrismarineJS/minecraft-data),
  [Crafting Codex](https://craftingcodex.com/tools/items/block-ids) e
  [Owen1212055/mc-assets](https://github.com/Owen1212055/mc-assets).

## Compilação

Requer Rust (toolchain estável) e, no Windows, o MSVC Build Tools para `winres`.
O projeto é um workspace Cargo com um crate `core` compartilhado e as duas edições.
Compile cada edição em um comando separado para o Cargo não unificar a feature
`wgpu` na versão leve:

```powershell
cargo test --workspace
cargo build --release -p litematic-editor        # principal (3D), ~18 MB
cargo build --release -p litematic-editor-lite   # leve, ~11 MB
```

## Licença

Distribuído sob a licença **MIT**. Veja [LICENSE](LICENSE) para os detalhes.

## Arquivos do projeto

| Arquivo | Função |
| --- | --- |
| `crates/core/src/` | UI compartilhada (egui/eframe), NBT, catálogo, i18n, listas de materiais, checklist |
| `crates/viewer3d/src/` | Renderizador wgpu 3D, câmera, atlas de texturas e controles do viewport |
| `crates/full/src/main.rs` | Binário da versão principal (`litematic-editor.exe`) |
| `crates/lite/src/main.rs` | Binário da versão leve (`litematic-editor-lite.exe`) |
| `tools/build_catalog.py` | Gera `assets/blocks.json`, `assets/icons.bin` e ícone da janela |
| `tools/build_atlas.py` | Gera `assets/block_atlas.png` e `assets/block_textures.json` a partir dos assets oficiais |
