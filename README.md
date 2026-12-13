# devvo

Gerenciador de projetos de programação para Windows, em Rust nativo (egui).
Alterna entre projetos, mostra arquivos, alterações, conflitos, branches e
histórico do git, e tem terminal embutido por projeto.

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
    views/        uma parte da tela por arquivo (impl App)
    widgets.rs    peças desenhadas com o painter (botões, ícones, código)
    theme.rs      paleta e fontes
    worker.rs     mensagens das threads de trabalho
  terminal/     shell embutido: ConPTY (portable-pty) + vt100
    session.rs    processo, leitura da saída, tamanho, scrollback
    input.rs      teclas -> sequências xterm (puro, testado)
    palette.rs    cores ANSI/256/truecolor (puro, testado)
  domain/       sem UI, testável isoladamente
    git/          status, diff, branches, log, operações (CLI do git)
    files.rs      árvore, pré-visualização, busca de repositórios
    fuzzy.rs      busca aproximada da troca rápida
    config.rs     persistência
  platform/     integração com o Windows (processos, shells, barra de título)
tests/          integração: git em repositórios temporários, shell no ConPTY
```

O git é chamado pelo CLI (não libgit2) para ter o mesmo comportamento do
terminal: credenciais, hooks e mensagens. A execução fica separada do parsing,
e o parsing é testado com saídas reais.

## Atalhos

| Ação | Atalho |
|---|---|
| Trocar de projeto (busca) | Ctrl+P |
| Projeto anterior / próximo | Alt+↑ / Alt+↓ |
| Mostrar/ocultar terminal | Ctrl+J ou Ctrl+` |
| Novo terminal | Ctrl+Shift+T |
| Fechar terminal | Ctrl+Shift+W |
| Terminal anterior / próximo | Ctrl+PgUp / Ctrl+PgDn |
| Terminal externo | Ctrl+Shift+X |
| Explorer / editor | Ctrl+Shift+E / Ctrl+Shift+O |
| Abas | Ctrl+1 … Ctrl+4 |
| Atualizar | F5 |
| Configurações | Ctrl+, |

Atalhos que o shell usa (Ctrl+E, Ctrl+W...) ficam com Shift para continuarem
chegando ao terminal. No terminal: arraste para selecionar; Ctrl+C copia se
houver seleção, senão interrompe o processo; Ctrl+V cola.
