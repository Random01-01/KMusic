# KMusic

Cliente desktop leve em **Rust + Tauri 2** para o **YouTube Music oficial** (`https://music.youtube.com`), com suporte a temas CSS estilo Vencord (*hot-reload*), remoção visual de bloat e foco estrito em segurança e privacidade.

## Princípios de Arquitetura e Segurança

- **100% Web oficial (`music.youtube.com`):** toda reprodução e login acontecem diretamente na página oficial dentro da **WebView2** (Windows), sem usar a API privada InnerTube e sem `libmpv` nativo.
- **Ad-free legítimo:** sem anúncios utilizando sua conta **YouTube Premium** (nenhum bloqueio artificial de player/anúncios no cliente).
- **Zero extração de cookies:** o código Rust nunca lê, exporta ou armazena seus cookies do Google em SQLite ou arquivos próprios; a sessão fica isolada no perfil WebView2 do aplicativo.
- **Sem auto-updater:** atualizações e builds são gerados sob demanda no seu próprio repositório via **GitHub Actions**, com `cargo audit` e checksum `SHA256SUMS.txt`.
- **Temas apenas em CSS:** arquivos `.css` locais (sem execução arbitrária de scripts externos de terceiros).

---

## Recursos do MVP

1. **Sistema de Temas estilo Vencord (com *hot-reload*):**
   - Pasta de temas em `%APPDATA%\com.kmusic.desktop\themes\` + arquivo `quick.css` em `%APPDATA%\com.kmusic.desktop\quick.css`.
   - Já vem com dois temas prontos:
     - `kmusic-clean.css` (ativo por padrão — oculta banners promocionais/upgrade e deixa a interface mais limpa e moderna).
     - `midnight-amoled.css` (tema preto `#000000` para telas OLED, desativado por padrão).
   - Editar ou adicionar um `.css` na pasta aplica as mudanças **ao vivo** no YouTube Music sem reiniciar o app.
2. **Ícone na Bandeja (System Tray):**
   - Minimizar/fechar para a bandeja (`Close to Tray`).
   - Submenu **Themes** para ligar/desligar temas individuais, alternar `QuickCSS`, abrir a pasta de temas ou editar `quick.css`.
3. **Discord Rich Presence (opt-in):**
   - **Desligado por padrão.**
   - Lê os metadados via `navigator.mediaSession` + player `<video>` apenas quando a origem é `https://music.youtube.com`.
   - Para usar: crie um aplicativo no [Discord Developer Portal](https://discord.com/developers/applications) (ex.: nome `KMusic`), copie o **Application ID**, coloque em `"discord_app_id"` no arquivo `%APPDATA%\com.kmusic.desktop\config.json` e ative **Discord Rich Presence** no menu da bandeja.

---

## Como gerar o instalador `.exe` (GitHub Actions)

Como não é necessário instalar Rust localmente, você pode compilar direto no GitHub:

1. No GitHub, abra a aba **Actions**.
2. Selecione **Windows build** → **Run workflow**.
3. Baixe o artefato `kmusic-windows-x64` (contém o instalador `*-setup.exe` e o `SHA256SUMS.txt`).

---

## Licença

[GPL-3.0-or-later](https://www.gnu.org/licenses/gpl-3.0.html)
