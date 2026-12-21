# devvo

Gerenciador de projetos de programação para Windows, em Rust nativo (egui).
Alterna entre projetos, mostra arquivos, alterações, conflitos, branches e
histórico do git, e tem terminal embutido por projeto.

## Instalar

Baixe o `devvo-setup-<versão>.exe` da [última release](https://github.com/srviniaviz/devvo-projects/releases/latest).
Ele instala só para o seu usuário (sem administrador). O app procura versões
novas ao abrir e a cada 6 horas, e se atualiza com um clique: baixa o
instalador, confere o SHA-256 publicado na release, fecha e abre de novo. A
cópia portátil (`.zip`) só avisa e abre a página da release.

> Os binários não são assinados digitalmente, então o Windows SmartScreen pode
> pedir "Mais informações → Executar assim mesmo" na primeira instalação.

## Rodar

```powershell
cargo run              # debug
cargo build --release  # target\release\devvo.exe, sem janela de console
cargo test             # unitários + integração (git real e ConPTY real)
```

O projeto fixa Rust 1.95 em `rust-toolchain.toml` (exigido pelo egui 0.38);
o rustup baixa sozinho. A configuração fica em `%APPDATA%\devvo\config.json`
(ou no caminho da variável `DEVVO_CONFIG`, útil para testes).

## Arquitetura

As camadas de cima dependem das de baixo, nunca o contrário:

```
src/
  ui/           janela egui
    app.rs        estado, workers em segundo plano, polling, despacho de comandos
    commands.rs   comandos + atalhos (fonte única: teclado, dicas, configurações)
    terminals.rs  terminais por projeto (abas, foco, seleção)
    tools.rs      IA, scripts, busca, CPU/RAM dos terminais, Docker e Android
    views/        uma parte da tela por arquivo (impl App)
    widgets.rs    peças desenhadas com o painter (botões, ícones, código)
    theme.rs      paleta e fontes
    worker.rs     mensagens das threads de trabalho
  terminal/     shell embutido: ConPTY (portable-pty) + vt100
    session.rs    processo, leitura da saída, tamanho, scrollback
    input.rs      teclas -> sequências xterm (puro, testado)
    palette.rs    cores ANSI/256/truecolor (puro, testado)
  domain/       sem UI, testável isoladamente
    git/          status, diff, branches, log, troca segura, operações (CLI do git)
    files.rs      árvore, pré-visualização, busca de repositórios
    fuzzy.rs      busca aproximada da troca rápida
    agents.rs     Claude Code, Codex, Antigravity, Gemini: abrir e gerar commit
    scripts.rs    scripts do projeto (npm/pnpm/yarn, cargo, go, dotnet, make, compose)
    attention.rs  o que precisa de atenção em cada projeto
    search.rs     arquivos por nome e texto (git ls-files / git grep)
    links.rs      caminhos e URLs na saída do terminal
    docker.rs     containers, projetos compose e uso de recursos
    android.rs    emuladores (AVD): listar, iniciar, criar, editar, apagar
    config.rs     persistência
  platform/     integração com o Windows (processos, shells, barra de título, uso de CPU/RAM,
                ícone, auto-atualização)
tests/          integração: git e troca de branch em repositórios temporários, shell no ConPTY
                live.rs: contra o Docker/SDK/CLIs reais (`cargo test --test live -- --ignored --nocapture`)
```

O git é chamado pelo CLI (não libgit2) para ter o mesmo comportamento do
terminal: credenciais, hooks e mensagens. A execução fica separada do parsing,
e o parsing é testado com saídas reais.

## Troca de branch sem perder alterações

Com alterações não commitadas, o devvo pergunta o que fazer:

- **Guardar nesta branch** (padrão): tudo, inclusive arquivos novos e o que
  estava no stage, vai para uma stash marcada `devvo:autostash:<branch>`. Ao
  voltar para a branch, as alterações são restauradas sozinhas.
- **Levar junto**: `git switch` normal. Se as alterações conflitarem com a
  outra branch, o git recusa e nada muda.

Se a troca falhar, as alterações são devolvidas. Se restaurar gerar conflito,
a stash é mantida. Stashes criadas por você não são tocadas. Na aba Branches,
branches com alterações guardadas têm um selo, e o botão direito permite
restaurar ou descartar.

## Atalhos

| Ação | Atalho |
|---|---|
| Trocar de projeto (busca) | Ctrl+P |
| Trocar de branch (busca) | Ctrl+Shift+B |
| Projeto anterior / próximo | Alt+↑ / Alt+↓ |
| Novo terminal (abre mais um a cada vez) | Ctrl+Shift+' ou Ctrl+Shift+T |
| Mostrar/ocultar terminal | Ctrl+' ou Ctrl+J |
| Fechar terminal | Ctrl+Shift+W |
| Terminal anterior / próximo | Ctrl+PgUp / Ctrl+PgDn |
| Terminal externo | Ctrl+Shift+X |
| Explorer / editor | Ctrl+Shift+E / Ctrl+Shift+O |
| Abas | Ctrl+1 … Ctrl+5 |
| Abrir arquivo pelo nome | Ctrl+O |
| Buscar texto no projeto | Ctrl+Shift+F |
| Rodar script do projeto | Ctrl+Shift+R |
| Abrir agente de IA (o padrão das configurações) | Ctrl+Shift+I |
| O que precisa de atenção | Ctrl+Shift+A |
| Docker | Ctrl+Shift+D |
| Emuladores Android | Ctrl+Shift+M |
| Abrir caminho/URL da saída do terminal | Ctrl+clique |
| Atualizar | F5 |
| Configurações | Ctrl+, |

As teclas ' e ` são registradas pela posição também, então os atalhos de
terminal funcionam no ABNT2 e no americano. Atalhos que o shell usa (Ctrl+E, Ctrl+W...) ficam com Shift para continuarem
chegando ao terminal. No terminal: arraste para selecionar; Ctrl+C copia se
houver seleção, senão interrompe o processo; Ctrl+V cola.

## Ferramentas

- **IA**: o botão IA abre Claude Code (`claude`), Codex (`codex`), Antigravity
  (`agy`) ou Gemini (`gemini`) num terminal embutido; só aparecem os que estão no
  PATH. Na aba Alterações, "Gerar com …" manda o diff preparado para o agente
  escolhido (modo não interativo, Codex em sandbox somente leitura) e preenche a
  mensagem seguindo o estilo dos últimos commits.
- **Scripts**: lidos do `package.json` (com o gerenciador do lockfile),
  `Cargo.toml`, `go.mod`, projetos .NET, `Makefile` e compose. Cada um roda numa
  aba nova do terminal.
- **Terminal**: cada aba mostra a memória da árvore de processos do shell (o
  `pnpm dev` dentro dele conta), e a barra mostra CPU e RAM somadas. Ctrl+clique
  em `src/main.rs:42:7`, `arquivo.ts(10,5)` ou numa URL abre no editor/navegador.
- **Docker**: projetos compose com containers, portas, saúde, CPU e RAM; subir,
  parar, derrubar, reiniciar, remover e ver logs ao vivo num terminal.
- **Emuladores Android**: lê os AVDs do Android Studio; iniciar (normal, a frio
  ou apagando os dados), desligar, criar (imagem do sistema + perfil de aparelho),
  editar RAM/núcleos/armazenamento/gráficos e apagar.
- **Arquivos**: texto UTF-8 de até 1 MB abre editável (Ctrl+S salva mantendo
  CRLF/LF e BOM); criar, renomear e mandar para a Lixeira pela árvore.
- **GitHub**: a aba Pull requests mostra as PRs abertas do repositório (suas,
  pedindo sua revisão e as outras) com CI e revisão; e as notificações do GitHub
  viram notificações do Windows. O login vem do GitHub CLI (`gh auth login`) ou
  de um token clássico (`repo`, `notifications`) guardado no Gerenciador de
  Credenciais do Windows.

## CI/CD

- **CI** (`.github/workflows/ci.yml`), em todo push no `master` e em PRs:
  `cargo fmt --check`, `clippy -D warnings`, testes no Windows e um instalador
  de teste guardado como artefato por 7 dias.
- **Release** (`.github/workflows/release.yml`), ao enviar uma tag `vX.Y.Z`:
  confere se a tag bate com o `Cargo.toml`, testa, compila, gera instalador +
  zip + `SHA256SUMS.txt` (`installer/build.ps1`) e publica a GitHub Release
  com as notas montadas a partir dos commits.

Para publicar uma versão:

```powershell
# 1. suba a versão em Cargo.toml (ex.: 0.2.0) e faça commit
git tag v0.2.0
git push origin master v0.2.0
```

O instalador é o Inno Setup (`installer/devvo.iss`). O ícone é desenhado em
código (`src/platform/icon_art.rs`) e serve para a janela, o `.exe` (via
`build.rs`) e o instalador (`installer/devvo.ico`, mantido em dia por um teste).
