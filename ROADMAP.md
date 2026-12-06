# KMusic — Roadmap de Desenvolvimento

> Guia vivo para manter foco, continuidade entre sessões e invariantes de segurança do projeto.

## Contexto do Ambiente e Invariantes

- **Workspace local:** `C:\Users\viros\Downloads\KMusic`
- **Ambiente local:** Windows + PowerShell 5.1 + Git + Python 3 + Node.js + `gh` CLI autenticado (sem `rustc`, `cargo`, `pnpm` ou MSVC Build Tools locais; logs e acompanhamento do CI feitos via `gh`).
  - **Validação e compilação:** executadas no GitHub Actions (`checks.yml`, `windows-build.yml`, `security-audit.yml`).
  - **Formatação:** seguir sempre `rustfmt.toml` (`max_width = 100`, `use_small_heuristics = "Max"`).
- **Invariantes de Segurança (não negociáveis):**
  1. **Sempre cliente web oficial:** carregar somente `https://music.youtube.com/` dentro da WebView2 oficial. Nunca usar InnerTube nem `libmpv`.
  2. **Zero extração de credenciais:** nunca capturar, copiar ou armazenar cookies Google em banco/arquivo próprio.
  3. **IPC com validação de origem:** qualquer comando Tauri chamado pelo frontend/bridge deve validar que o host da WebView é `music.youtube.com`.
  4. **Temas somente em CSS:** nunca carregar JS remoto de temas nem executar scripts arbitrários da pasta de temas.
  5. **Sem auto-updater embutido:** builds pessoais via GitHub Actions com `SHA256SUMS.txt` e `cargo audit`.

---

## Fase 0 — Setup e Fundação (Concluída)

- [x] Estrutura inicial do repositório (`Cargo.toml`, `rustfmt.toml`, `src-tauri`, `frontend`).
- [x] Workflows do GitHub Actions (`checks.yml`, `windows-build.yml`, `security-audit.yml`).
- [x] Skill de entrada `.agents/skills/kmusic-workspace/SKILL.md` e script `scripts/sync-skills.ps1`.
- [x] Ícones minimalistas gerados em `src-tauri/icons/`.

---

## Fase 1 — MVP Funcional (Estado Atual — Pronto para Primeiro Build no CI)

- [x] Janela principal apontando diretamente para `https://music.youtube.com/` com single-instance.
- [x] Motor de temas estilo Vencord (`themes/*.css` + `quick.css`) com limite de tamanho por arquivo (`512 KiB`), prevenção contra path traversal e *hot-reload* via `notify`.
- [x] Tema padrão `kmusic-clean.css` (remoção de bloat visual e banners promocionais) + `midnight-amoled.css` (exemplo opt-in).
- [x] Ícone na bandeja (tray) com submenu dinâmico de temas, atalho para abrir `themes/` / `quick.css`, e opção "Close to Tray".
- [x] Discord Rich Presence estritamente opt-in (`discord_rpc_enabled` + `discord_app_id` em `config.json`), lendo estado via `bridge.js` somente em `music.youtube.com`.
- [x] **Próximo passo prático:** Concluído no commit `6dc8823` (`Checks` e `Windows build` verdes no GitHub Actions).

---

## Fase 2 — Experiência de Temas estilo Vencord (In-App)

- [x] **Painel de Temas in-app (`Ctrl+Shift+T` ou janela auxiliar Tauri):**
  - Listar temas de `themes/`, ligar/desligar com um clique, reordenar prioridade (ordem de cascata CSS via `theme_order` em `config.json`, drag-and-drop e botões `↑`/`↓`).
  - Mostrar metadados opcionais do cabeçalho CSS (`/* @name ... @author ... @description ... @version ... */`), igual ao padrão Vencord/BetterDiscord.
  - *Status:* implementado na Fase 2.1 (`f398f56`) e validado no CI verde do commit `272f876` (`Checks` run `47665387650`).
- [x] **Editor de QuickCSS integrado (`Ctrl+Shift+Q` ou aba QuickCSS no Painel de Temas):**
  - Editor CSS embutido na janela local `"themes"` com realce de sintaxe O(n), numeração de linhas, `Tab`/`Shift+Tab`, `Ctrl+S`, preview ao vivo com debounce na WebView2 oficial, salvamento atômico (`512 KiB` max) e restauração automática ao fechar sem salvar.
  - *Status:* implementado na Fase 2.2 (`e9ca839`), com `Checks` 100% verde (`Format check`, `Unit tests` e `Clippy`) no commit `272f876` (run `47665387650`); próximo passo: **Presets modulares de remoção de bloat** (Fase 2.3).
- [ ] **Presets modulares de remoção de bloat:**
  - Toggles independentes (ex.: ocultar Shorts/Samples, ocultar barra de pesquisa expandida, compactar barra lateral, ocultar selos de upgrade).

---

## Fase 3 — Integração Nativa com o Windows

- [ ] **Controles na barra de tarefas (Thumbnail Toolbar):** botões Anterior / Play-Pause / Próxima direto na pré-visualização da janela do Windows.
- [ ] **Atalhos globais de mídia:** play/pause, próxima, anterior via `tauri-plugin-global-shortcut` (opt-in).
- [ ] **Cores adaptativas pela capa da música:** extrair paleta dominante da capa atual e injetar variáveis CSS (`--kmusic-accent`, `--kmusic-bg-tint`) na página.
- [ ] **Modo Mini-Player (*Always-on-Top*):** atalho para encolher a janela para um player compacto flutuante.
- [ ] **Iniciar com o Windows (opt-in):** integração segura via `tauri-plugin-autostart`.

---

## Fase 4 — Segurança, Privacidade e Higiene Contínua

- [ ] **Limpar dados de sessão / Logout completo:** comando no tray para limpar cache/dados da WebView2 quando desejado.
- [ ] **Validação mais estrita de CSS:** sanitização/alerta caso algum tema tente usar `@import url("http://...")` externo não-HTTPS ou fontes remotas indesejadas.
- [ ] **Monitoramento contínuo:** manter `security-audit.yml` verde e atualizar `tauri` / dependências regularmente.

---

## Fase 5 — Sugestões e Polimento Extra

- [ ] **Scrobbling opt-in:** Last.fm e ListenBrainz com credenciais locais criptografadas via Windows DPAPI.
- [ ] **Modo Teatro / Letras em destaque:** CSS focado para tela cheia / segunda tela.
- [ ] **Perfis de tema por horário ou tema do Windows:** alternar automaticamente entre tema claro/escuro/AMOLED conforme preferência do sistema.
