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

## Fase 2 — Experiência de Temas estilo Vencord (Concluída)

- [x] **Painel de Temas in-app (`Ctrl+Shift+T` ou janela auxiliar Tauri):**
  - Listar temas de `themes/`, ligar/desligar com um clique, reordenar prioridade (ordem de cascata CSS via `theme_order` em `config.json`, drag-and-drop e botões `↑`/`↓`).
  - Mostrar metadados opcionais do cabeçalho CSS (`/* @name ... @author ... @description ... @version ... */`), igual ao padrão Vencord/BetterDiscord.
  - *Status:* implementado na Fase 2.1 (`f398f56`) e validado no CI verde do commit `272f876` (`Checks` run `47665387650`).
- [x] **Editor de QuickCSS integrado (`Ctrl+Shift+Q` ou aba QuickCSS no Painel de Temas):**
  - Editor CSS embutido na janela local `"themes"` com realce de sintaxe O(n), numeração de linhas, `Tab`/`Shift+Tab`, `Ctrl+S`, preview ao vivo com debounce na WebView2 oficial, salvamento atômico (`512 KiB` max) e restauração automática ao fechar sem salvar.
  - *Status:* implementado na Fase 2.2 (`e9ca839`), com `Checks` 100% verde (`Format check`, `Unit tests` e `Clippy`) no commit `272f876` (run `47665387650`).
- [x] **Presets modulares de remoção de bloat (`Bloat Presets` no Painel de Temas / bandeja):**
  - 8 toggles independentes somente em CSS (`src-tauri/src/presets.rs`), persistidos em `enabled_presets` no `config.json` e aplicados entre os temas ativos e o `quick.css`: ocultar prompts de upgrade/Premium (ativo por padrão), ocultar Shorts/Samples, compactar barra lateral, compactar barra de pesquisa, ocultar Podcasts, ocultar chips de humor da Home, ocultar botão Cast e ocultar alternador Música/Vídeo.
  - Aba dedicada **Bloat Presets** (`Ctrl+Shift+B` dentro da janela `"themes"` e atalho no tray), ações *Reset Defaults* / *Disable All* e comandos IPC (`kmusic_presets_toggle`, `kmusic_presets_reset`) restritos à janela `"themes"` com validação estrita por allowlist.
  - *Status:* implementado na Fase 2.3 (`f57346c`) e validado 100% verde no CI (`Format check`, `Unit tests` e `Clippy`) no commit `b83fbdc` (`Checks` run `47666480682`); **Fase 2 concluída — próximo passo: Fase 3 (Integração Nativa com o Windows)**.

---

## Fase 3 — Integração Nativa com o Windows (Concluída)

- [x] **Controles na barra de tarefas (Thumbnail Toolbar):** botões Anterior / Play-Pause / Próxima direto na pré-visualização da janela do Windows.
  - Implementado em `src-tauri/src/taskbar.rs` via `ITaskbarList3` + subclassing Win32 (`windows = "0.61"`), com 3 botões (ícones RGBA 32×32 gerados em Rust puro), sincronização ao vivo de Play/Pause via `kmusic_update_media`, recuperação automática em `TaskbarButtonCreated` e despacho seguro ao DOM oficial de `music.youtube.com` em `bridge.js`.
  - *Status:* implementado na Fase 3.1 (`26a33f0`) e validado 100% verde em `Checks` (`17cc549`, run `47667955821`: `Format check`, `Unit tests` e `Clippy`) e `Security audit` (`26a33f0`, run `47667575402`).
- [x] **Atalhos globais de mídia:** play/pause, próxima, anterior via `tauri-plugin-global-shortcut` (opt-in).
  - Implementado em `src-tauri/src/shortcuts.rs` (`MediaTrackPrevious`, `MediaPlayPause`, `MediaTrackNext`) com flag opt-in `global_media_shortcuts_enabled: false` por padrão em `config.json`, toggle **Global Media Shortcuts** no tray (`src-tauri/src/tray.rs`) e zero capabilities expostas para WebViews.
  - *Status:* implementado na Fase 3.2 (`74ecb24`) e validado 100% verde em `Checks` (run `47668876250`: `Format check`, `Unit tests` e `Clippy`) e `Security audit` (run `47668876280`).
- [x] **Cores adaptativas pela capa da música:** extrair paleta dominante da capa atual e injetar variáveis CSS (`--kmusic-accent`, `--kmusic-bg-tint`) na página.
  - Implementado em `src-tauri/src/adaptive.rs` (`reqwest` blocking sem cookies + `native-tls` + `image` pure-Rust para JPEG/PNG/WebP), opt-in (`adaptive_colors_enabled: false` por padrão em `config.json`), com validação estrita de URL HTTPS contra allowlist de CDNs oficiais do YouTube/Google, resolução DNS validada contra IPs privados/reservados (prevenção de SSRF + pinning via `resolve_to_addrs`), redirecionamentos desabilitados, limites de bytes/dimensões (`2 MiB`, `2048×2048`, `16 MiB` alloc) e injeção segura via `textContent` em `#kmusic-adaptive`, com toggles no tray e no Painel de Temas.
  - *Status:* implementado na Fase 3.3 (`c624fa0`) e validado 100% verde em `Checks` (run `47670738806`: `Format check`, `Unit tests` e `Clippy`) e `Security audit` (run `47670071219`).
- [x] **Modo Mini-Player (*Always-on-Top*):** atalho para encolher a janela para um player compacto flutuante.
  - Implementado em `src-tauri/src/mini_player.rs` (estado `MiniPlayerState`, salvamento/restauração de geometria + maximização, posicionamento no canto inferior direito do monitor ativo com clamping multi-monitor, CSS compacto sem desmontar `ytmusic-player-page`/`<video>` injetado com segurança em `#kmusic-mini-player` via `textContent`), comandos `kmusic_toggle_mini_player` e `kmusic_get_mini_player_css` restritos à origem `music.youtube.com`, atalho `Ctrl+Shift+M` em `bridge.js` e checkbox **Mini-Player (Always-on-Top)** no tray; adicionada também a skill `.agents/skills/kmusic-continue/SKILL.md` para retomada rápida entre chats.
  - *Status:* implementado na Fase 3.4 (`6fb2fd2`) e validado 100% verde em `Checks` (run `47673432572`: `Format check`, `Unit tests` e `Clippy`).
- [x] **Iniciar com o Windows (opt-in):** integração segura via `tauri-plugin-autostart`.
  - Implementado em `src-tauri/src/autostart.rs` via `tauri-plugin-autostart` v2 com flag fixa `--autostart`, inicialização oculta na bandeja quando iniciado via `--autostart` com `minimize_to_tray` ativo (`should_start_hidden`), `autostart_enabled: false` por padrão em `config.json`, toggle **Start with Windows** no tray (`src-tauri/src/tray.rs`) com sincronização atômica e zero permissions/capabilities expostas para WebViews.
  - *Status:* implementado na Fase 3.5 (`523cd18`) e validado 100% verde em `Checks` (run `47674394359`: `Format check`, `Unit tests` e `Clippy`) e `Security audit` (run `47674394280`); **Fase 3 concluída**.

---

## Fase 4 — Segurança, Privacidade e Higiene Contínua (Concluída)

- [x] **Limpar dados de sessão / Logout completo:** comando no tray para limpar cache/dados da WebView2 quando desejado.
  - Implementado em `src-tauri/src/session.rs` com ação exclusiva do tray (**Clear Session Data / Sign Out...**, zero comandos IPC/capabilities expostos às WebViews), diálogo nativo de confirmação `MessageBoxW` com foco padrão em **No** e guarda contra reentrância (`AtomicBool` + RAII), limpeza completa via `WebviewWindow::clear_all_browsing_data()`, limpeza de estado em memória (Discord RPC em `discord.rs`, cache/CSS adaptativo em `adaptive.rs` e estado de reprodução na barra de tarefas) e recarregamento em `https://music.youtube.com/`.
  - *Status:* implementado na Fase 4.1 (`201ff89`) e validado 100% verde em `Checks` (run `47680318699`: `Format check`, `Unit tests` e `Clippy`); próximo passo: **Validação mais estrita de CSS** (Fase 4.2).
- [x] **Validação mais estrita de CSS:** sanitização/alerta caso algum tema tente usar `@import url("http://...")` externo não-HTTPS ou fontes remotas indesejadas.
  - Implementado em `src-tauri/src/css_sanitize.rs` (scanner/sanitizador lexical CSS O(n) sem novas dependências, resistente a escapes CSS Syntax Level 3 e quebras de linha WHATWG), bloqueando `@import` (HTTP/HTTPS/esquemas inseguros), URLs remotas em `@font-face` (`url()`/`src()`), URLs `http://` ou protocol-relative `//`, esquemas perigosos (`javascript:`, `file:`, `tauri:`, `data:image/svg+xml`, `data:text/html`), strings diretas em `image-set()` e construções legadas (`expression()`, `behavior`, `-moz-binding`), além de emitir alertas (`Warning`) para URLs HTTPS externas fora de `music.youtube.com`.
  - Integrado em `src-tauri/src/themes.rs` (sanitização na montagem de `build_css_bundle_with_quick_css` e relatórios em `ThemeEntry` / `QuickCssState`), `src-tauri/src/lib.rs` (`kmusic_quick_css_preview` com retorno do relatório e `kmusic_quick_css_validate` restritos à janela `"themes"`), `src-tauri/src/tray.rs` (indicador `[!]` no menu quando há bloqueios) e `frontend/themes.*` (badges, lista segura via `textContent` nos cartões de tema e banner em tempo real no editor de QuickCSS).
  - *Status:* implementado na Fase 4.2 (`e366457`) e validado 100% verde em `Checks` (run `47682916083`: `Format check`, `Unit tests` e `Clippy`); próximo passo: **Monitoramento contínuo** (Fase 4.3).
- [x] **Monitoramento contínuo:** manter `security-audit.yml` verde e atualizar `tauri` / dependências regularmente.
  - Implementado com política `cargo-deny` (`deny.toml` v2: bloqueio de `yanked`, crates proibidos como `tauri-plugin-updater`/`libmpv`, allowlist estrita de licenças OSI e fontes `crates.io`), automação semanal via `.github/dependabot.yml` (`cargo` agrupado em `tauri*` + `rust-minor-patch`, e `github-actions`), verificador estático `scripts/check-security-invariants.py` (capabilities, guardas IPC por origem, CSP/XSS no frontend, defaults opt-in e SHA pinning completo nas workflows) e atualização dos hashes SHA das Actions em `.github/workflows/checks.yml`, `security-audit.yml` (com `cargo audit`, `cargo deny`, job `security-invariants` e artefato `kmusic-dependency-inventory`) e `windows-build.yml`.
  - *Status:* implementado na Fase 4.3 (`8307d32`) e validado 100% verde em `Checks` (run `47684009565`: `JS syntax and security invariants`, `Format check`, `Unit tests` e `Clippy`) e `Security audit` (run `47684009278`: `security-invariants` e `rust-audit`); **Fase 4 concluída — próximo passo: Fase 5.1 (Scrobbling opt-in)**.

---

## Fase 5 — Sugestões e Polimento Extra

- [x] **Scrobbling opt-in:** Last.fm e ListenBrainz com credenciais locais criptografadas via Windows DPAPI.
  - Implementado em `src-tauri/src/dpapi.rs` (`CryptProtectData` / `CryptUnprotectData` via `windows = "0.61"`, entropia dedicada, `scrobble-secrets.dpapi.json` com gravação atômica, `Drop` com zeroização de buffers e `Debug` redigido) e `src-tauri/src/scrobbler.rs` (cliente HTTPS `reqwest` sem cookies/redirects, MD5 RFC 1321 + assinatura `api_sig` Last.fm v2, payloads `playing_now` / `single` ListenBrainz v1 e `PlaybackTracker` com regra de 50% / 4 min e mínimo de 30s).
  - Toggles estritamente opt-in (`lastfm_scrobbling_enabled: false`, `listenbrainz_scrobbling_enabled: false` em `config.rs` + verificação em `scripts/check-security-invariants.py`), aba dedicada **Scrobbling** (`Ctrl+Shift+S`) em `frontend/themes.*` com credenciais write-only, comandos `kmusic_scrobbler_*` restritos à janela `"themes"` em `lib.rs`, atalhos no tray (`tray.rs`) e limpeza em `session.rs`.
  - *Status:* implementado na Fase 5.1 (`94fd97d`) e validado 100% verde em `Checks` (run `47686610749`: `JS syntax and security invariants`, `Format check`, `Unit tests` e `Clippy`) e `Security audit` (run `47685910533`); próximo passo: **Modo Teatro / Letras em destaque** (Fase 5.2).
- [x] **Modo Teatro / Letras em destaque:** CSS focado para tela cheia / segunda tela.
  - Implementado em `src-tauri/src/theater.rs` (`THEATER_CSS` somente em CSS validado pelo sanitizador estrito, layout responsivo em duas colunas para tela cheia/widescreen e `@media (max-width: 900px)` para segunda tela estreita, preservando `ytmusic-player-page` montado), com foco automático na aba de Letras em `src-tauri/assets/bridge.js`, alternância de tela cheia (`F11`) e atalho `Ctrl+Shift+L`, exclusão mútua com `mini_player.rs`, comandos IPC `kmusic_get_theater_css` / `kmusic_toggle_theater` / `kmusic_toggle_fullscreen` restritos à origem `music.youtube.com` em `lib.rs`, checkboxes no tray (`tray.rs`) e limpeza em `session.rs`.
  - *Status:* implementado na Fase 5.2 (`e2d0189`) e validado 100% verde em `Checks` (run `47688121918`: `JS syntax and security invariants`, `Format check`, `Unit tests` e `Clippy`) e `Security audit` (run `47688121896`); próximo passo: **Fase 5.3 — Perfis de tema por horário ou tema do Windows**.
- [x] **Perfis de tema por horário ou tema do Windows:** alternar automaticamente entre tema claro/escuro/AMOLED conforme preferência do sistema.
  - Implementado em `src-tauri/src/theme_profiles.rs` (perfis `Light` / `Dark` estritamente opt-in com `theme_profiles_enabled: false` por padrão em `config.rs` e validado por `scripts/check-security-invariants.py`, fonte `system` via `main_window.theme()` / `WindowEvent::ThemeChanged` ou fonte `schedule` com `GetLocalTime` e thread de verificação a cada 30s, preservando `enabled_themes` manual via `effective_config`), novo tema claro padrão `src-tauri/themes/kmusic-daylight.css` (**KMusic Daylight**, sanitizado com zero bloqueios/alertas) semeado por `themes.rs`, comandos IPC `kmusic_profiles_*` restritos à janela `"themes"` em `lib.rs`, toggle **Auto Theme Profiles** no tray (`tray.rs`) e painel de configuração e seleção por perfil em `frontend/themes.*`.
  - *Status:* implementado na Fase 5.3 (`2418206` e `e298581`) e validado 100% verde em `Checks` (run `47690495937`: `JS syntax and security invariants`, `Format check`, `Unit tests` e `Clippy`) e `Security audit` (run `47690039662`); **Fase 5 concluída** (instalador NSIS validado em `Windows build` run `47698041811`) — próximo passo: **Fase 6.1 (Tema base `kmusic-limusic.css`)**.

---

## Fase 6 — Redesign Visual Estilo Limusic (Em andamento — Pendência na Fase 6.7)

> **Decisão arquitetural:** manter integralmente todas as invariantes de segurança do KMusic (apenas `https://music.youtube.com/` na WebView2 oficial, zero InnerTube, zero extração de cookies, temas somente em CSS, comandos IPC protegidos por origem e zero `innerHTML`), atingindo máxima fidelidade visual ao layout do Limusic sobre o cliente web oficial.
> **Referência visual:** fundo azul-marinho profundo (`#0b111a` / `#101826`), sidebar escura (`#080d14`) com borda sutil (`1px solid rgba(255,255,255,0.07)`), acento lavanda (`#9890ff` / `#b4adff`), barra superior integrada (*frameless*), cabeçalho de playlist limpo com botão `Play` em pílula lavanda, linhas de faixa compactas com destaque na música ativa e player inferior em 3 colunas.

- [x] **Fase 6.1 — Tema base `kmusic-limusic.css` (Paleta, Sidebar, Header de Playlist e Lista de Faixas):**
  - Criar `src-tauri/themes/kmusic-limusic.css` (CSS puro, sem `url()`, `@import` ou `@font-face`, validado com `0` bloqueios e `0` alertas em `css_sanitize::sanitize_css`) e semeá-lo em `src-tauri/src/themes.rs` (atualizando contagem/ordenação dos testes unitários).
  - Implementar paleta azul-marinho + lavanda compatível com `--kmusic-accent` e `--kmusic-bg-tint` (quando **Adaptive Colors** estiver ativo), sidebar fixa e limpa (`ytmusic-guide-renderer` sem logo vermelho do YTM, navegação compacta, `+ Nova playlist` estilizado e lista de playlists do usuário com miniaturas arredondadas), cabeçalho de playlist/álbum com botão `Play` em pílula lavanda e linhas de música (`ytmusic-responsive-list-item-renderer`) com estado hover/ativo em tom azul-lavanda translúcido e scrollbars finas.
  - Disponibilizar `kmusic-limusic.css` no Painel de Temas, tray e perfis (`Light`/`Dark`), mantendo `kmusic-clean.css`, `midnight-amoled.css` e `kmusic-daylight.css` preservados (e definindo `kmusic-limusic.css` como tema escuro/padrão conforme alinhamento de compatibilidade com `config.rs` e testes existentes).
  - *Status:* implementado na Fase 6.1 (`e31740b`) e validado 100% verde em `Checks` (run `47701088357`: `JS syntax and security invariants`, `Format check`, `Unit tests` e `Clippy`); próximo passo: **Fase 6.2 — Player Inferior em 3 Colunas Estilo Limusic (`ytmusic-player-bar`)**.
- [x] **Fase 6.2 — Player Inferior em 3 Colunas Estilo Limusic (`ytmusic-player-bar`):**
  - Reorganizar `ytmusic-player-bar` em `src-tauri/themes/kmusic-limusic.css` via CSS Grid/Flex em 3 colunas: **esquerda** (capa + título + artista + curtir/menu), **centro** (controles de reprodução com botão Play/Pause circular lavanda + barra de progresso centralizada logo abaixo) e **direita** (slider de volume + fila, letras e tela cheia/teatro).
  - Garantir responsividade em janelas estreitas (`@media (max-width: 900px)`) e convivência limpa com `#kmusic-theater` (Modo Teatro) e `#kmusic-mini-player` (Modo Mini-Player), preservando a ordem da cascata em `bridge.js` (`#kmusic-themes` → `#kmusic-adaptive` → `#kmusic-theater` → `#kmusic-mini-player`).
  - Cobrir com testes unitários de sanitização CSS e marcadores de layout.
  - *Status:* implementado na Fase 6.2 (`048afcd`) e validado 100% verde em `Checks` (run `47702134934`: `JS syntax and security invariants`, `Format check`, `Unit tests` e `Clippy`); próximo passo: **Fase 6.3 — Janela *Frameless* + Barra Superior Integrada Estilo Limusic**.
- [x] **Fase 6.3 — Janela *Frameless* + Barra Superior Integrada Estilo Limusic:**
  - Criar módulo `src-tauri/src/chrome.rs` com opção persistida `custom_titlebar_enabled` em `config.rs` (toggle no tray e no Painel de Temas) para alternar entre barra integrada estilo Limusic (`decorations: false`) e moldura nativa do Windows.
  - Renderizar barra superior fina (`36px`) exclusivamente em `https://music.youtube.com/` via `src-tauri/assets/bridge.js` usando somente APIs DOM seguras (`createElement` / `createElementNS` / `textContent`, zero `innerHTML`): esquerda com navegação `←` / `→`; centro com `KMusic` (área de arraste + duplo clique para maximizar); direita com atalhos rápidos (Temas, Modo Teatro, Mini-Player, Scrobbling) e controles Minimizar / Maximizar / Fechar.
  - Expor comandos IPC em `src-tauri/src/lib.rs` estritamente protegidos por `is_ytm_origin(&webview)` (`kmusic_window_minimize`, `kmusic_window_toggle_maximize`, `kmusic_window_close`, `kmusic_window_start_dragging`, `kmusic_get_chrome_state`, `kmusic_open_scrobbling_panel`) e toggle de configuração protegido por `is_themes_window(&webview)`.
  - **Segurança e UX em fluxos especiais:** reativar automaticamente `set_decorations(true)` ao navegar fora de `music.youtube.com` (ex.: `accounts.google.com` no login Google) e ocultar a barra customizada em tela cheia (`F11`) ou Mini-Player; aplicar offset vertical de `36px` no layout do YTM quando a barra integrada estiver visível.
  - *Status:* implementado na Fase 6.3 (`d34f9ab`, `58ca671`) e validado 100% verde em `Checks` (run `47704095161`: `JS syntax and security invariants`, `Format check`, `Unit tests` e `Clippy`) e `Security audit` (run `47703543994`); próximo passo: **Fase 6.4 — Polimento Final, Documentação e Novo Instalador Windows**.
- [x] **Fase 6.4 — Polimento Final, Documentação e Novo Instalador Windows:**
  - Ajustes finos de integração entre **KMusic Limusic**, **Adaptive Colors** (`:root, html[dark]` + `--kmusic-accent-hover`), **Modo Teatro** (tipografia/bordas via variáveis de tema para compatibilidade com **KMusic Daylight**), **Titlebar Frameless** (`--kmusic-accent-rgb` + hover neutro), **KMusic Daylight** (`--kmusic-sidebar`, `--kmusic-border`, `--kmusic-accent-rgb`), dropdown de sugestões de busca estilizado e filtro visual local no DOM das faixas já carregadas em `/playlist` (`#kmusic-playlist-filter` + `Ctrl+Shift+F` em `src-tauri/assets/bridge.js`, zero InnerTube/rede).
  - Atualizado `README.md` com o catálogo completo de recursos, atalhos de teclado e instruções de build/verificação.
  - *Status:* implementado na Fase 6.4 (`ac794a3`) e validado 100% verde em `Checks` (run `47705237630`: `JS syntax and security invariants`, `Format check`, `Unit tests` e `Clippy`) e `Security audit` (run `47705237641`); instalador NSIS (`KMusic_0.1.0_x64-setup.exe`) gerado em `Windows build` (run `47705550373`), baixado em `target/release-installer/` e verificado com `SHA256SUMS.txt` (`e3844b97b6981830faf573bf754b4b1874785d6494c0966ed61c78061da01b96`).
- [x] **Fase 6.5 — Correção de ACL IPC Remoto (Controles de Janela/Arraste) e Polimento de Layout/Tema Limusic:**
  - Corrigido o bloqueio de ACL do Tauri v2 para comandos customizados chamados a partir da origem remota `https://music.youtube.com/`: declarado o catálogo completo dos 41 comandos em `src-tauri/build.rs` via `tauri_build::AppManifest::new().commands(&[...])`, concedidas explicitamente apenas as 16 permissões da janela principal em `src-tauri/capabilities/default.json` e apenas as 25 permissões da janela `"themes"` em `src-tauri/capabilities/themes.json`, adicionado `.resizable(true)` na janela principal (`src-tauri/src/lib.rs`), tratamento seguro de rejeições IPC em `src-tauri/assets/bridge.js` e verificação estática de alinhamento `AppManifest` ↔ `capabilities` em `scripts/check-security-invariants.py`.
  - Corrigidos os defeitos visuais e de layout da janela *frameless* e do tema **KMusic Limusic**: offset vertical de `#mini-guide` e `#nav-bar-divider` em `src-tauri/src/chrome.rs` (desbloqueando o botão **Início** da barra lateral recolhida e melhorando a ergonomia da barra superior), remoção das emendas escuras no fundo da Home (`.background-gradient.ytmusic-browse-response` + camada radial única), scrollbars escuras/finas no Chromium (`color-scheme: dark`, `scrollbar-width: thin`/`none` nos carrosséis e chips de humor), tipografia em `px` explícitos sob `html { font-size: 10px }` do YTM (`kmusic-limusic.css` e `src-tauri/src/theater.rs`), alinhamento do logo `KMusic` na navbar, estilização de botões (`sign-in-link`, outline e setas de carrossel) e espaçamento de itens no `#mini-guide`, além de suporte `color-scheme`/`scrollbar-width` em `kmusic-clean.css` e `kmusic-daylight.css` e atualização automática segura de temas embutidos `@author KMusic` por `@version` (`1.0.0` → `1.1.0`) em `src-tauri/src/themes.rs` sem sobrescrever edições manuais ou temas de usuários.
  - *Status:* implementado na Fase 6.5 (`42a2086` e `05e37c3`) e validado 100% verde em `Checks` (run `47709165019`: `JS syntax and security invariants`, `Format check`, `Unit tests` e `Clippy`) e `Security audit` (run `47708966870`); novo instalador NSIS (`KMusic_0.1.0_x64-setup.exe`) gerado em `Windows build` (run `47709492829`), baixado em `target/release-installer/` e verificado com `SHA256SUMS.txt` (`4c5a3e19d3546a0302fdb57209aea966f572b9c4547e72501246231164bfccd1`).
- [x] **Fase 6.6 — Correção do Deadlock da Janela de Configurações/QuickCSS no Windows e Polimento dos Demais Temas Embutidos:**
  - Corrigido o congelamento/tela branca ao abrir as abas auxiliares (`themes.html`: **Themes**, **Bloat Presets**, **QuickCSS** e **Scrobbling**) no Windows: em `src-tauri/src/lib.rs`, `open_themes_panel_tab` deixou de chamar `WebviewWindowBuilder::build()` de forma síncrona na UI thread (que causava deadlock COM do WebView2 quando disparado por comandos síncronos ou pelo menu do tray) e passou a criar a janela em uma thread dedicada (`kmusic-open-themes`) com guarda RAII antirreentrância (`ThemesWindowOpeningGuard`) e `.background_color(Color(11, 17, 26, 255))` tanto em `"themes"` quanto em `"main"`, eliminando também o flash branco inicial; harmonizada a paleta azul-marinho/lavanda, `color-scheme: dark` e scrollbars finas em `frontend/themes.css`.
  - Polidos e padronizados os demais 3 temas embutidos em CSS puro (zero `url()`, `@import` ou `@font-face`), com remoção de emendas escuras no fundo (`.background-gradient.ytmusic-browse-response`), `color-scheme`, scrollbars finas com ocultação nos chips/carrosséis, espaçamento do `#mini-guide`, tipografia explícita em `px` e variáveis completas para titlebar/Modo Teatro/Adaptive Colors: **KMusic Clean** (`kmusic-clean.css` `1.2.0`), **KMusic Daylight** (`kmusic-daylight.css` `1.2.0`, tema claro completo) e **Midnight AMOLED** (`midnight-amoled.css` `1.1.0`), com atualização automática segura de todos os 4 temas embutidos em `src-tauri/src/themes.rs` (`seed_or_upgrade_builtin`).
  - *Status:* implementado na Fase 6.6 (`f24cc7e`) e validado 100% verde em `Checks` (run `47711336682`: `JS syntax and security invariants`, `Format check`, `Unit tests` e `Clippy`) e `Security audit` (run `47711336812`); novo instalador NSIS (`KMusic_0.1.0_x64-setup.exe`) gerado em `Windows build` (run `47711673859`), baixado em `target/release-installer/` e verificado com `SHA256SUMS.txt` (`91ab1f602b6315d5eee60567b563e32bd84d36d3f22f55bb658af1d0cd01f009`).
- [ ] **Fase 6.7 — Correção do Layout da Página do Player (`ytmusic-player-page`) e Barra do Player (`ytmusic-player-bar`) durante Reprodução:**
  - **Capa/vídeo ausente e barra de controles duplicada/flutuante no topo do player:** ao reproduzir uma faixa (`ytmusic-player-page` aberto), a área central da capa/vídeo (`#main-panel` / `ytmusic-player#player`) fica vazia enquanto uma barra de controles deformada aparece no topo com o slider de volume sobrepondo o tempo (`0:14 / 3:52`). Investigar conflitos entre `src-tauri/themes/kmusic-limusic.css` (grid de `ytmusic-player-bar`), `src-tauri/src/chrome.rs` (offsets de `ytmusic-player-page`) e a estrutura interna do player do YouTube Music.
  - **Ícones desalinhados e sobrepostos em `ytmusic-player-bar`:** centralizar o ícone de Play/Pause dentro do botão circular lavanda (`#play-pause-button`, que atualmente fica deslocado para baixo/direita dentro do círculo) e corrigir a sobreposição entre o botão de aleatório (Shuffle) e o ícone de expandir/recolher (`toggle-player-page-button`) na coluna direita, além de equilibrar a largura das 3 colunas para evitar truncamento precoce do artista.
  - **Painel lateral direito (`#side-panel` — A SEGUIR / LETRA / COMENTÁRIOS) cortado à direita:** corrigir o cálculo de largura/offset horizontal de `ytmusic-player-page` quando a sidebar (`#guide-wrapper`) está aberta para que abas, títulos de faixas e chips de fila não ultrapassem a borda direita da janela.
  - **Validação futura:** testar reprodução com `ytmusic-player-page` aberto e fechado, sidebar expandida e recolhida, Modo Teatro, Mini-Player e todos os 4 temas embutidos (`kmusic-limusic.css`, `kmusic-clean.css`, `kmusic-daylight.css`, `midnight-amoled.css`).
