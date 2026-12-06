# KMusic

Cliente desktop leve para Windows em **Rust + Tauri 2** sobre o **YouTube Music oficial** (`https://music.youtube.com`), com visual moderno estilo **Limusic**, motor de temas CSS estilo **Vencord** (*hot-reload*), controles nativos do Windows e foco estrito em segurança e privacidade.

---

## Princípios de Arquitetura e Segurança

- **100% Cliente Web Oficial (`music.youtube.com`):** toda reprodução e autenticação acontecem diretamente na página oficial dentro da **WebView2** (Windows), sem usar a API privada InnerTube e sem `libmpv` nativo.
- **Ad-free legítimo:** sem anúncios utilizando sua conta **YouTube Premium** (nenhum bloqueio artificial de player/anúncios no cliente).
- **Zero extração de credenciais:** o backend Rust nunca lê, copia, exporta ou armazena cookies do Google; a sessão fica isolada no perfil WebView2 do aplicativo, com opção de limpeza completa (**Clear Session Data / Sign Out...**) no tray.
- **Guardas estritos de IPC por origem:** todos os comandos `#[tauri::command]` validam explicitamente `webview.label()` e `webview.url()` (`https://music.youtube.com/` para `"main"`, `tauri://localhost` ou `http(s)://tauri.localhost` para `"themes"`), com capabilities isoladas (`default.json` e `themes.json`).
- **Temas somente em CSS + Sanitizador estrito:** arquivos `.css` locais (máximo `512 KiB`, prevenção contra path traversal) passam pelo sanitizador lexical `css_sanitize` antes da injeção via `textContent` — bloqueando `@import`, fontes remotas em `@font-face`, URLs `http://` ou `//`, `javascript:`, `expression()` e derivados.
- **Integrações 100% opt-in e sem auto-updater:** todas as integrações externas vêm desligadas por padrão em `config.json`. Builds e instaladores são gerados sob demanda via **GitHub Actions** com `cargo audit`, `cargo deny` e `SHA256SUMS.txt`.

---

## Catálogo de Recursos

### 1. Visual Limusic sobre WebView2 Oficial
- **Tema padrão `kmusic-limusic.css`:** paleta azul-marinho profundo (`#0b111a` / `#101826`) e lavanda (`#9890ff` / `#b4adff`), sidebar limpa sem logo vermelho do YouTube Music, cabeçalho de playlist com botão `Play` em pílula lavanda, linhas compactas com destaque na faixa ativa, dropdown de busca estilizado e scrollbars finas.
- **Player inferior em 3 colunas:** esquerda (capa, título, artista e ações), centro (controles de reprodução com botão Play/Pause circular lavanda + barra de progresso centralizada) e direita (volume, fila, letras e tela cheia).
- **Janela *Frameless* + Barra Superior Integrada (`36px`):** navegação `←` / `→`, área de arraste com duplo clique para maximizar, atalhos rápidos (Temas, Modo Teatro, Mini-Player, Scrobbling) e controles nativos Minimizar / Maximizar / Fechar (com opção de alternar para moldura nativa do Windows via tray ou Painel de Temas; moldura nativa reativada automaticamente fora de `music.youtube.com`, como durante o login Google).
- **Filtro local de faixas em playlists:** barra `#kmusic-playlist-filter` (`Ctrl+Shift+F`) nas páginas `/playlist` que filtra instantaneamente no DOM as faixas já carregadas na página (zero chamadas de rede/InnerTube).

### 2. Sistema de Temas estilo Vencord & Personalização
- **Pasta de temas + *hot-reload*:** `%APPDATA%\com.kmusic.desktop\themes\*.css` e `%APPDATA%\com.kmusic.desktop\quick.css`, aplicados ao vivo ao salvar.
- **Temas incluídos:**
  - `kmusic-limusic.css` (**KMusic Limusic** — ativo por padrão)
  - `kmusic-clean.css` (**KMusic Clean**)
  - `midnight-amoled.css` (**Midnight AMOLED**)
  - `kmusic-daylight.css` (**KMusic Daylight** — tema claro padrão para perfis automáticos)
- **Painel de Temas (`Ctrl+Shift+T`):** busca, ativação/desativação, reordenação da cascata CSS (`↑`/`↓` e drag-and-drop), leitura de metadados (`@name`, `@author`, `@description`, `@version`) e badges de validação do sanitizador CSS.
- **Editor de QuickCSS (`Ctrl+Shift+Q`):** realce de sintaxe, numeração de linhas, `Tab`/`Shift+Tab`, preview ao vivo, salvamento atômico e banner de validação em tempo real.
- **Bloat Presets (`Ctrl+Shift+B` no Painel de Temas):** 8 toggles modulares em CSS puro (prompts Premium, Shorts/Samples, sidebar compacta, busca compacta, Podcasts, chips de humor, botão Cast e alternador Música/Vídeo).
- **Perfis Automáticos de Tema (opt-in):** alterna automaticamente entre perfis **Light** e **Dark** seguindo o tema do Windows ou agendamento por horário local.

### 3. Integração Nativa com o Windows
- **Controles na Barra de Tarefas (Thumbnail Toolbar):** botões Anterior / Play-Pause / Próxima direto na pré-visualização da janela no Windows (`ITaskbarList3`).
- **Atalhos Globais de Mídia (opt-in):** teclas multimídia do teclado (`MediaTrackPrevious`, `MediaPlayPause`, `MediaTrackNext`).
- **Cores Adaptativas pela Capa (opt-in):** extração local em Rust da paleta da capa atual (`--kmusic-accent`, `--kmusic-accent-hover`, `--kmusic-bg-tint`), com validação estrita contra allowlist de CDNs oficiais do YouTube/Google e bloqueio de IPs privados/reservados.
- **Modo Teatro / Letras (`Ctrl+Shift+L` / `F11`):** layout focado em duas colunas (arte/vídeo + letras com tipografia ampliada) adaptado também para telas estreitas.
- **Modo Mini-Player (*Always-on-Top*, `Ctrl+Shift+M`):** janela compacta flutuante com restauração automática de geometria.
- **Bandeja do Sistema (Tray) & Autostart (opt-in):** **Close to Tray**, **Start with Windows** (`--autostart`) e **Clear Session Data / Sign Out...**.

### 4. Integrações Sociais & Scrobbling (opt-in)
- **Discord Rich Presence:** desligado por padrão; usa `navigator.mediaSession` + `<video>` apenas em `music.youtube.com` com o Application ID configurado pelo usuário.
- **Scrobbling Last.fm & ListenBrainz:** desligado por padrão; credenciais locais protegidas via **Windows DPAPI** (`CryptProtectData` / `CryptUnprotectData`) em `scrobble-secrets.dpapi.json`.

---

## Atalhos de Teclado

### Janela Principal (`music.youtube.com`)
| Atalho | Ação |
| --- | --- |
| `Ctrl+Shift+T` | Abrir Painel de Temas |
| `Ctrl+Shift+Q` | Abrir Editor de QuickCSS |
| `Ctrl+Shift+M` | Alternar Modo Mini-Player (*Always-on-Top*) |
| `Ctrl+Shift+L` | Alternar Modo Teatro / Letras |
| `Ctrl+Shift+F` | Focar filtro local de faixas (em páginas `/playlist`) |
| `F11` | Alternar tela cheia |

### Painel de Temas (`themes`)
| Atalho | Ação |
| --- | --- |
| `Ctrl+Shift+T` | Aba **Themes** |
| `Ctrl+Shift+B` | Aba **Bloat Presets** |
| `Ctrl+Shift+Q` | Aba **QuickCSS** |
| `Ctrl+Shift+S` | Aba **Scrobbling** |
| `Ctrl+S` | Salvar `quick.css` (na aba QuickCSS) |

---

## Como gerar e verificar o instalador `.exe` (GitHub Actions)

Não é necessário instalar Rust ou MSVC Build Tools localmente:

1. No GitHub, abra a aba **Actions** (ou use `gh workflow run windows-build.yml -f ref=master`).
2. Selecione **Windows build** → **Run workflow**.
3. Baixe o artefato `kmusic-windows-x64`, que contém o instalador NSIS (`*-setup.exe`) e `SHA256SUMS.txt`.
4. Confira a integridade antes de executar:
   ```powershell
   Get-FileHash .\KMusic_*_x64-setup.exe -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```

---

## Licença

[GPL-3.0-or-later](https://www.gnu.org/licenses/gpl-3.0.html)
