(() => {
  "use strict";

  const themeListEl = document.getElementById("theme-list");
  const emptyStateEl = document.getElementById("empty-state");
  const emptyTitleEl = document.getElementById("empty-title");
  const emptyDescEl = document.getElementById("empty-desc");
  const activeCountEl = document.getElementById("active-count");
  const statusTextEl = document.getElementById("status-text");
  const orderHintEl = document.getElementById("order-hint");
  const searchInputEl = document.getElementById("search-input");
  const quickCssToggleEl = document.getElementById("quick-css-toggle");
  const adaptiveColorsToggleEl = document.getElementById("adaptive-colors-toggle");
  const customTitlebarToggleEl = document.getElementById("custom-titlebar-toggle");
  const profilesToggleEl = document.getElementById("profiles-toggle");
  const profilesActivePillEl = document.getElementById("profiles-active-pill");
  const profilesSettingsEl = document.getElementById("profiles-settings");
  const profilesSourceEl = document.getElementById("profiles-source");
  const profilesScheduleEl = document.getElementById("profiles-schedule");
  const profilesLightStartEl = document.getElementById("profiles-light-start");
  const profilesDarkStartEl = document.getElementById("profiles-dark-start");
  const profilesLightListEl = document.getElementById("profiles-light-list");
  const profilesDarkListEl = document.getElementById("profiles-dark-list");
  const btnReloadEl = document.getElementById("btn-reload");
  const btnOpenFolderEl = document.getElementById("btn-open-folder");
  const btnEditQuickCssEl = document.getElementById("btn-edit-quick-css");

  const tabThemesEl = document.getElementById("tab-themes");
  const tabPresetsEl = document.getElementById("tab-presets");
  const tabPresetsCountEl = document.getElementById("tab-presets-count");
  const tabQuickCssEl = document.getElementById("tab-quickcss");
  const tabScrobblingEl = document.getElementById("tab-scrobbling");
  const tabDirtyDotEl = document.getElementById("tab-dirty-dot");
  const viewThemesEl = document.getElementById("view-themes");
  const viewPresetsEl = document.getElementById("view-presets");
  const viewQuickCssEl = document.getElementById("view-quickcss");
  const viewScrobblingEl = document.getElementById("view-scrobbling");

  const dpapiSupportPillEl = document.getElementById("dpapi-support-pill");
  const lastfmToggleEl = document.getElementById("lastfm-toggle");
  const lastfmStatusPillEl = document.getElementById("lastfm-status-pill");
  const lastfmApiKeyEl = document.getElementById("lastfm-api-key");
  const lastfmApiSecretEl = document.getElementById("lastfm-api-secret");
  const lastfmSessionKeyEl = document.getElementById("lastfm-session-key");
  const btnLastfmStartAuthEl = document.getElementById("btn-lastfm-start-auth");
  const btnLastfmCompleteAuthEl = document.getElementById("btn-lastfm-complete-auth");
  const btnLastfmSaveEl = document.getElementById("btn-lastfm-save");
  const btnLastfmClearEl = document.getElementById("btn-lastfm-clear");

  const listenbrainzToggleEl = document.getElementById("listenbrainz-toggle");
  const listenbrainzStatusPillEl = document.getElementById("listenbrainz-status-pill");
  const listenbrainzTokenEl = document.getElementById("listenbrainz-token");
  const btnListenbrainzSaveEl = document.getElementById("btn-listenbrainz-save");
  const btnListenbrainzClearEl = document.getElementById("btn-listenbrainz-clear");
  const scrobbleLastTrackEl = document.getElementById("scrobble-last-track");
  const scrobbleLastErrorEl = document.getElementById("scrobble-last-error");
  const presetGroupsEl = document.getElementById("preset-groups");
  const btnPresetsResetEl = document.getElementById("btn-presets-reset");
  const btnPresetsClearEl = document.getElementById("btn-presets-clear");

  const editorQuickCssToggleEl = document.getElementById("editor-quick-css-toggle");
  const chkLivePreviewEl = document.getElementById("chk-live-preview");
  const btnQuickRevertEl = document.getElementById("btn-quick-revert");
  const btnQuickExternalEl = document.getElementById("btn-quick-external");
  const btnQuickSaveEl = document.getElementById("btn-quick-save");
  const editorBannerEl = document.getElementById("editor-banner");
  const editorBannerTextEl = document.getElementById("editor-banner-text");
  const btnQuickReloadDiskEl = document.getElementById("btn-quick-reload-disk");
  const editorSecurityBannerEl = document.getElementById("editor-security-banner");
  const editorGutterEl = document.getElementById("editor-gutter");
  const quickCssHighlightEl = document.getElementById("quick-css-highlight");
  const quickCssCodeEl = document.getElementById("quick-css-code");
  const quickCssInputEl = document.getElementById("quick-css-input");
  const editorCursorEl = document.getElementById("editor-cursor");
  const editorDirtyPillEl = document.getElementById("editor-dirty-pill");
  const editorBytesEl = document.getElementById("editor-bytes");

  const MAX_HIGHLIGHT_CHARS = 120_000;
  const PREVIEW_DEBOUNCE_MS = 180;
  const utf8Encoder = new TextEncoder();
  const PRESET_CATEGORY_ORDER = ["clutter", "navigation", "layout", "player"];
  const PRESET_CATEGORY_LABELS = {
    clutter: "Promos & Clutter",
    navigation: "Navigation & Feeds",
    layout: "Layout & Sidebar",
    player: "Player & Controls",
  };

  let panelState = {
    themes: [],
    presets: [],
    quick_css_enabled: true,
    adaptive_colors_enabled: false,
    custom_titlebar_enabled: true,
    max_css_bytes: 512 * 1024,
    profiles: {
      enabled: false,
      source: "system",
      active_variant: null,
      system_variant: null,
      light_start_minutes: 420,
      dark_start_minutes: 1140,
      light_themes: [],
      dark_themes: [],
    },
  };
  let scrobblerStatus = {
    lastfm_enabled: false,
    lastfm_configured: false,
    lastfm_auth_pending: false,
    listenbrainz_enabled: false,
    listenbrainz_configured: false,
    dpapi_supported: true,
    last_scrobble: null,
    last_error: null,
  };
  let busy = false;
  let dragSourceFilename = null;
  let activeTab = "themes";

  let savedQuickCss = "";
  let savedQuickCssValidation = null;
  let latestDiskQuickCss = "";
  let quickCssValidation = null;
  let quickCssLoaded = false;
  let quickCssOversized = false;
  let externalChangePending = false;
  let previewTimer = null;
  let validateTimer = null;
  let lastLineCount = 0;

  function invoke(cmd, args) {
    const internals = window.__TAURI_INTERNALS__;
    if (!internals || typeof internals.invoke !== "function") {
      return Promise.reject(new Error("Tauri IPC unavailable"));
    }
    return internals.invoke(cmd, args || {});
  }

  function setStatus(message) {
    statusTextEl.textContent = message;
  }

  function formatBytes(bytes) {
    if (!Number.isFinite(bytes) || bytes < 1024) {
      return `${bytes || 0} B`;
    }
    if (bytes < 1024 * 1024) {
      return `${(bytes / 1024).toFixed(1)} KiB`;
    }
    return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`;
  }

  function displayName(entry) {
    if (entry.metadata && entry.metadata.name) {
      return entry.metadata.name;
    }
    return entry.filename.replace(/\.css$/i, "");
  }

  function matchesFilter(entry, query) {
    if (!query) {
      return true;
    }
    const q = query.toLowerCase();
    const meta = entry.metadata || {};
    const fields = [entry.filename, meta.name, meta.author, meta.description];
    return fields.some((value) => typeof value === "string" && value.toLowerCase().includes(q));
  }

  function minutesToHHMM(totalMinutes) {
    const clamped = Math.max(0, Math.min(1439, Number(totalMinutes) || 0));
    const hours = String(Math.floor(clamped / 60)).padStart(2, "0");
    const mins = String(clamped % 60).padStart(2, "0");
    return `${hours}:${mins}`;
  }

  function hhmmToMinutes(value) {
    if (typeof value !== "string") {
      return null;
    }
    const match = /^(\d{2}):(\d{2})$/.exec(value.trim());
    if (!match) {
      return null;
    }
    const hours = Number(match[1]);
    const mins = Number(match[2]);
    if (hours < 0 || hours > 23 || mins < 0 || mins > 59) {
      return null;
    }
    return hours * 60 + mins;
  }

  function buildProfileChecklist(listEl, profileName, selectedList) {
    const selected = new Set(Array.isArray(selectedList) ? selectedList : []);
    const themes = Array.isArray(panelState.themes) ? panelState.themes : [];
    const nodes = themes.map((entry) => {
      const label = document.createElement("label");
      label.className = "profile-check";

      const checkbox = document.createElement("input");
      checkbox.type = "checkbox";
      checkbox.checked = selected.has(entry.filename);
      checkbox.addEventListener("change", () => {
        const actionWord = checkbox.checked ? "Added" : "Removed";
        const profileLabel = profileName === "light" ? "Light" : "Dark";
        runAction(
          "kmusic_profiles_toggle_theme",
          { profile: profileName, filename: entry.filename },
          `${actionWord} ${displayName(entry)} in ${profileLabel} profile.`,
        );
      });

      const nameSpan = document.createElement("span");
      nameSpan.textContent = displayName(entry);

      label.append(checkbox, nameSpan);
      return label;
    });
    listEl.replaceChildren(...nodes);
  }

  function renderProfiles() {
    const profiles = panelState.profiles || {};
    const enabled = Boolean(profiles.enabled);
    const source = profiles.source === "schedule" ? "schedule" : "system";

    profilesToggleEl.setAttribute("aria-checked", String(enabled));
    profilesSettingsEl.hidden = !enabled;
    profilesScheduleEl.hidden = source !== "schedule";

    if (!enabled) {
      profilesActivePillEl.textContent = "Off";
      profilesActivePillEl.className = "pill pill-version";
    } else {
      const variantLabel = profiles.active_variant === "light" ? "Light active" : "Dark active";
      const sourceLabel = source === "schedule" ? "Schedule" : "Windows";
      profilesActivePillEl.textContent = `${variantLabel} · ${sourceLabel}`;
      profilesActivePillEl.className = "pill pill-saved";
    }

    if (document.activeElement !== profilesSourceEl) {
      profilesSourceEl.value = source;
    }
    if (document.activeElement !== profilesLightStartEl) {
      profilesLightStartEl.value = minutesToHHMM(
        profiles.light_start_minutes ?? 420,
      );
    }
    if (document.activeElement !== profilesDarkStartEl) {
      profilesDarkStartEl.value = minutesToHHMM(
        profiles.dark_start_minutes ?? 1140,
      );
    }

    buildProfileChecklist(profilesLightListEl, "light", profiles.light_themes);
    buildProfileChecklist(profilesDarkListEl, "dark", profiles.dark_themes);
  }

  function updateSummary() {
    const active = panelState.themes.filter((t) => t.enabled).length;
    const total = panelState.themes.length;
    activeCountEl.textContent = `${active} / ${total} active`;
    const activePresets = Array.isArray(panelState.presets)
      ? panelState.presets.filter((p) => p.enabled).length
      : 0;
    tabPresetsCountEl.textContent = String(activePresets);
    const checked = String(Boolean(panelState.quick_css_enabled));
    quickCssToggleEl.setAttribute("aria-checked", checked);
    editorQuickCssToggleEl.setAttribute("aria-checked", checked);
    adaptiveColorsToggleEl.setAttribute(
      "aria-checked",
      String(Boolean(panelState.adaptive_colors_enabled)),
    );
    customTitlebarToggleEl.setAttribute(
      "aria-checked",
      String(panelState.custom_titlebar_enabled !== false),
    );
    renderProfiles();
  }

  async function runAction(cmd, args, successMessage) {
    if (busy) {
      return null;
    }
    busy = true;
    try {
      const next = await invoke(cmd, args);
      if (next && Array.isArray(next.themes)) {
        panelState = next;
        render();
      }
      if (successMessage) {
        setStatus(successMessage);
      }
      return next;
    } catch (err) {
      setStatus(`Error: ${err && err.message ? err.message : String(err)}`);
      return null;
    } finally {
      busy = false;
    }
  }

  function moveThemeByDelta(filename, delta) {
    const order = panelState.themes.map((t) => t.filename);
    const idx = order.indexOf(filename);
    const targetIdx = idx + delta;
    if (idx < 0 || targetIdx < 0 || targetIdx >= order.length) {
      return;
    }
    const [moved] = order.splice(idx, 1);
    order.splice(targetIdx, 0, moved);
    runAction("kmusic_themes_reorder", { order }, `Updated cascade order for ${filename}.`);
  }

  function moveThemeBefore(sourceFilename, targetFilename) {
    if (!sourceFilename || !targetFilename || sourceFilename === targetFilename) {
      return;
    }
    const order = panelState.themes.map((t) => t.filename);
    const fromIdx = order.indexOf(sourceFilename);
    const toIdx = order.indexOf(targetFilename);
    if (fromIdx < 0 || toIdx < 0) {
      return;
    }
    const [moved] = order.splice(fromIdx, 1);
    order.splice(toIdx, 0, moved);
    runAction("kmusic_themes_reorder", { order }, `Updated cascade order for ${sourceFilename}.`);
  }

  function createThemeCard(entry, index, total, isFiltering) {
    const li = document.createElement("li");
    li.className = entry.enabled ? "theme-card is-enabled" : "theme-card";
    li.dataset.filename = entry.filename;
    li.draggable = !isFiltering;

    const main = document.createElement("div");
    main.className = "theme-main";

    const rank = document.createElement("span");
    rank.className = "rank-badge";
    rank.textContent = `#${index + 1}`;
    rank.title = isFiltering ? "Clear filter to drag and reorder" : "Drag to reorder cascade priority";
    main.appendChild(rank);

    const body = document.createElement("div");
    body.className = "theme-body";

    const heading = document.createElement("div");
    heading.className = "theme-heading";

    const nameEl = document.createElement("span");
    nameEl.className = "theme-name";
    nameEl.textContent = displayName(entry);
    heading.appendChild(nameEl);

    if (entry.metadata && entry.metadata.version) {
      const ver = document.createElement("span");
      ver.className = "pill pill-version";
      const rawVer = entry.metadata.version;
      ver.textContent = rawVer.startsWith("v") ? rawVer : `v${rawVer}`;
      heading.appendChild(ver);
    }

    if (entry.oversized) {
      const warn = document.createElement("span");
      warn.className = "pill pill-warn";
      warn.textContent = `> ${formatBytes(panelState.max_css_bytes)} skipped`;
      heading.appendChild(warn);
    }

    const validation = entry.validation || null;
    if (validation && validation.blocked_count > 0) {
      const blockedPill = document.createElement("span");
      blockedPill.className = "pill pill-error";
      blockedPill.textContent = `${validation.blocked_count} blocked`;
      heading.appendChild(blockedPill);
    }
    if (validation && validation.warning_count > 0) {
      const warnPill = document.createElement("span");
      warnPill.className = "pill pill-warn";
      const count = validation.warning_count;
      warnPill.textContent = `${count} warning${count === 1 ? "" : "s"}`;
      heading.appendChild(warnPill);
    }

    body.appendChild(heading);

    const metaRow = document.createElement("div");
    metaRow.className = "theme-meta";

    const fileChip = document.createElement("code");
    fileChip.className = "file-chip";
    fileChip.textContent = entry.filename;
    metaRow.appendChild(fileChip);

    if (entry.metadata && entry.metadata.author) {
      const authorEl = document.createElement("span");
      authorEl.textContent = `by ${entry.metadata.author}`;
      metaRow.appendChild(authorEl);
    }

    const sizeEl = document.createElement("span");
    sizeEl.textContent = formatBytes(entry.size_bytes);
    metaRow.appendChild(sizeEl);

    body.appendChild(metaRow);

    if (entry.metadata && entry.metadata.description) {
      const descEl = document.createElement("p");
      descEl.className = "theme-desc";
      descEl.textContent = entry.metadata.description;
      body.appendChild(descEl);
    }

    if (validation && Array.isArray(validation.findings) && validation.findings.length > 0) {
      body.appendChild(buildValidationList(validation, "theme-alerts"));
    }

    main.appendChild(body);
    li.appendChild(main);

    const controls = document.createElement("div");
    controls.className = "theme-controls";

    const orderButtons = document.createElement("div");
    orderButtons.className = "order-buttons";

    const upBtn = document.createElement("button");
    upBtn.type = "button";
    upBtn.className = "icon-btn";
    upBtn.textContent = "↑";
    upBtn.title = "Move higher (applied earlier)";
    upBtn.setAttribute("aria-label", `Move ${displayName(entry)} up`);
    upBtn.disabled = isFiltering || index === 0;
    upBtn.addEventListener("click", () => moveThemeByDelta(entry.filename, -1));

    const downBtn = document.createElement("button");
    downBtn.type = "button";
    downBtn.className = "icon-btn";
    downBtn.textContent = "↓";
    downBtn.title = "Move lower (overrides earlier themes)";
    downBtn.setAttribute("aria-label", `Move ${displayName(entry)} down`);
    downBtn.disabled = isFiltering || index === total - 1;
    downBtn.addEventListener("click", () => moveThemeByDelta(entry.filename, 1));

    orderButtons.appendChild(upBtn);
    orderButtons.appendChild(downBtn);
    controls.appendChild(orderButtons);

    const toggleBtn = document.createElement("button");
    toggleBtn.type = "button";
    toggleBtn.className = "switch";
    toggleBtn.setAttribute("role", "switch");
    toggleBtn.setAttribute("aria-checked", String(Boolean(entry.enabled)));
    toggleBtn.setAttribute("aria-label", `Toggle ${displayName(entry)}`);
    toggleBtn.addEventListener("click", () => {
      const actionLabel = entry.enabled ? "Disabled" : "Enabled";
      runAction(
        "kmusic_themes_toggle",
        { filename: entry.filename },
        `${actionLabel} ${entry.filename}.`,
      );
    });

    const thumb = document.createElement("span");
    thumb.className = "switch-thumb";
    toggleBtn.appendChild(thumb);
    controls.appendChild(toggleBtn);

    li.appendChild(controls);

    if (!isFiltering) {
      li.addEventListener("dragstart", (event) => {
        dragSourceFilename = entry.filename;
        li.classList.add("dragging");
        if (event.dataTransfer) {
          event.dataTransfer.effectAllowed = "move";
          event.dataTransfer.setData("text/plain", entry.filename);
        }
      });

      li.addEventListener("dragover", (event) => {
        if (!dragSourceFilename || dragSourceFilename === entry.filename) {
          return;
        }
        event.preventDefault();
        li.classList.add("drag-over");
      });

      li.addEventListener("dragleave", () => {
        li.classList.remove("drag-over");
      });

      li.addEventListener("drop", (event) => {
        event.preventDefault();
        li.classList.remove("drag-over");
        const source = dragSourceFilename;
        dragSourceFilename = null;
        moveThemeBefore(source, entry.filename);
      });

      li.addEventListener("dragend", () => {
        dragSourceFilename = null;
        li.classList.remove("dragging");
        for (const node of themeListEl.querySelectorAll(".drag-over")) {
          node.classList.remove("drag-over");
        }
      });
    }

    return li;
  }

  async function togglePreset(preset) {
    const actionLabel = preset.enabled ? "Disabled" : "Enabled";
    const next = await runAction(
      "kmusic_presets_toggle",
      { id: preset.id },
      `${actionLabel} preset "${preset.name}".`,
    );
    if (next && chkLivePreviewEl.checked && isDirty() && panelState.quick_css_enabled) {
      sendLivePreviewNow();
    }
  }

  async function resetPresets(disableAll) {
    const msg = disableAll ? "Disabled all bloat presets." : "Restored default bloat presets.";
    const next = await runAction("kmusic_presets_reset", { disableAll }, msg);
    if (next && chkLivePreviewEl.checked && isDirty() && panelState.quick_css_enabled) {
      sendLivePreviewNow();
    }
  }

  function createPresetCard(preset) {
    const li = document.createElement("li");
    li.className = preset.enabled ? "preset-card is-enabled" : "preset-card";

    const body = document.createElement("div");
    body.className = "preset-body";

    const heading = document.createElement("div");
    heading.className = "preset-heading";

    const nameEl = document.createElement("span");
    nameEl.className = "preset-name";
    nameEl.textContent = preset.name;
    heading.appendChild(nameEl);

    if (preset.default_enabled) {
      const defPill = document.createElement("span");
      defPill.className = "pill pill-default";
      defPill.textContent = "Default";
      heading.appendChild(defPill);
    }

    const idChip = document.createElement("code");
    idChip.className = "file-chip";
    idChip.textContent = preset.id;
    heading.appendChild(idChip);

    body.appendChild(heading);

    const descEl = document.createElement("p");
    descEl.className = "preset-desc";
    descEl.textContent = preset.description;
    body.appendChild(descEl);

    li.appendChild(body);

    const toggleBtn = document.createElement("button");
    toggleBtn.type = "button";
    toggleBtn.className = "switch";
    toggleBtn.setAttribute("role", "switch");
    toggleBtn.setAttribute("aria-checked", String(Boolean(preset.enabled)));
    toggleBtn.setAttribute("aria-label", `Toggle ${preset.name}`);
    toggleBtn.addEventListener("click", () => togglePreset(preset));

    const thumb = document.createElement("span");
    thumb.className = "switch-thumb";
    toggleBtn.appendChild(thumb);
    li.appendChild(toggleBtn);

    return li;
  }

  function renderPresets() {
    presetGroupsEl.replaceChildren();
    const presets = Array.isArray(panelState.presets) ? panelState.presets : [];
    if (presets.length === 0) {
      return;
    }

    const grouped = new Map();
    for (const preset of presets) {
      const cat = preset.category || "other";
      if (!grouped.has(cat)) {
        grouped.set(cat, []);
      }
      grouped.get(cat).push(preset);
    }

    const orderedCategories = [];
    for (const cat of PRESET_CATEGORY_ORDER) {
      if (grouped.has(cat)) {
        orderedCategories.push(cat);
      }
    }
    for (const cat of grouped.keys()) {
      if (!orderedCategories.includes(cat)) {
        orderedCategories.push(cat);
      }
    }

    const fragment = document.createDocumentFragment();
    for (const cat of orderedCategories) {
      const groupEl = document.createElement("section");
      groupEl.className = "preset-group";

      const titleEl = document.createElement("h2");
      titleEl.className = "preset-group-title";
      titleEl.textContent = PRESET_CATEGORY_LABELS[cat] || cat;
      groupEl.appendChild(titleEl);

      const ul = document.createElement("ul");
      ul.className = "preset-list";
      for (const preset of grouped.get(cat)) {
        ul.appendChild(createPresetCard(preset));
      }
      groupEl.appendChild(ul);
      fragment.appendChild(groupEl);
    }

    presetGroupsEl.appendChild(fragment);
  }

  function render() {
    updateSummary();
    renderPresets();
    const query = searchInputEl.value.trim();
    const isFiltering = query.length > 0;

    orderHintEl.textContent = isFiltering
      ? "Clear the search filter to reorder CSS cascade priority."
      : "Cascade order: applied top-to-bottom (lower themes override earlier ones).";

    const items = panelState.themes.filter((entry) => matchesFilter(entry, query));
    themeListEl.replaceChildren();

    if (items.length === 0) {
      emptyStateEl.hidden = false;
      if (panelState.themes.length === 0) {
        emptyTitleEl.textContent = "No .css themes found";
        emptyDescEl.textContent = "Drop .css files into the themes folder to see them here.";
      } else {
        emptyTitleEl.textContent = "No matching themes";
        emptyDescEl.textContent = "Try a different search term or clear the filter.";
      }
      return;
    }

    emptyStateEl.hidden = true;
    const fragment = document.createDocumentFragment();
    items.forEach((entry, idx) => {
      fragment.appendChild(createThemeCard(entry, idx, items.length, isFiltering));
    });
    themeListEl.appendChild(fragment);
  }

  function isIdentStart(ch) {
    return (
      (ch >= "a" && ch <= "z") ||
      (ch >= "A" && ch <= "Z") ||
      ch === "_" ||
      ch === "-"
    );
  }

  function isIdentChar(ch) {
    return isIdentStart(ch) || (ch >= "0" && ch <= "9");
  }

  function isHexChar(ch) {
    return (
      (ch >= "0" && ch <= "9") ||
      (ch >= "a" && ch <= "f") ||
      (ch >= "A" && ch <= "F")
    );
  }

  function isDigit(ch) {
    return ch >= "0" && ch <= "9";
  }

  function isWhitespace(ch) {
    return ch === " " || ch === "\t" || ch === "\n" || ch === "\r" || ch === "\f";
  }

  function tokenizeCss(src) {
    const tokens = [];
    const n = src.length;
    let i = 0;
    let braceDepth = 0;
    let inValue = false;

    function push(type, text) {
      if (!text) {
        return;
      }
      const prev = tokens[tokens.length - 1];
      if (prev && prev.type === type && type === "plain") {
        prev.text += text;
      } else {
        tokens.push({ type, text });
      }
    }

    while (i < n) {
      const ch = src[i];

      if (isWhitespace(ch)) {
        let end = i + 1;
        while (end < n && isWhitespace(src[end])) {
          end += 1;
        }
        push("plain", src.slice(i, end));
        i = end;
        continue;
      }

      if (ch === "/" && i + 1 < n && src[i + 1] === "*") {
        const close = src.indexOf("*/", i + 2);
        const end = close === -1 ? n : close + 2;
        push("comment", src.slice(i, end));
        i = end;
        continue;
      }

      if (ch === '"' || ch === "'") {
        const quote = ch;
        let end = i + 1;
        while (end < n) {
          const cur = src[end];
          if (cur === "\\") {
            end = Math.min(n, end + 2);
            continue;
          }
          if (cur === quote) {
            end += 1;
            break;
          }
          if (cur === "\n") {
            break;
          }
          end += 1;
        }
        push("string", src.slice(i, end));
        i = end;
        continue;
      }

      if (ch === "{" || ch === "}" || ch === ":" || ch === ";" || ch === "(" || ch === ")" || ch === ",") {
        if (ch === "{") {
          braceDepth += 1;
          inValue = false;
        } else if (ch === "}") {
          braceDepth = Math.max(0, braceDepth - 1);
          inValue = false;
        } else if (ch === ":" && braceDepth > 0) {
          inValue = true;
        } else if (ch === ";") {
          inValue = false;
        }
        push("punctuation", ch);
        i += 1;
        continue;
      }

      if (ch === "@") {
        let end = i + 1;
        while (end < n && isIdentChar(src[end])) {
          end += 1;
        }
        push(end > i + 1 ? "atrule" : "punctuation", src.slice(i, end));
        i = end;
        continue;
      }

      if (ch === "-" && i + 1 < n && src[i + 1] === "-") {
        let end = i + 2;
        while (end < n && isIdentChar(src[end])) {
          end += 1;
        }
        if (end > i + 2) {
          push("variable", src.slice(i, end));
          i = end;
          continue;
        }
      }

      if (ch === "!") {
        const slice = src.slice(i + 1, i + 10).toLowerCase();
        if (slice === "important" && (i + 10 >= n || !isIdentChar(src[i + 10]))) {
          push("important", src.slice(i, i + 10));
          i += 10;
          continue;
        }
        push("punctuation", ch);
        i += 1;
        continue;
      }

      if (ch === "#") {
        if (inValue || braceDepth === 0) {
          let hexEnd = i + 1;
          while (hexEnd < n && isHexChar(src[hexEnd])) {
            hexEnd += 1;
          }
          const hexLen = hexEnd - (i + 1);
          const isHexColor =
            inValue &&
            (hexLen === 3 || hexLen === 4 || hexLen === 6 || hexLen === 8) &&
            (hexEnd >= n || !isIdentChar(src[hexEnd]));
          if (isHexColor) {
            push("color", src.slice(i, hexEnd));
            i = hexEnd;
            continue;
          }
        }
        let end = i + 1;
        while (end < n && isIdentChar(src[end])) {
          end += 1;
        }
        push(braceDepth === 0 && end > i + 1 ? "selector" : "plain", src.slice(i, end));
        i = end;
        continue;
      }

      if (
        isDigit(ch) ||
        (ch === "." && i + 1 < n && isDigit(src[i + 1]) && inValue) ||
        ((ch === "-" || ch === "+") &&
          inValue &&
          i + 1 < n &&
          (isDigit(src[i + 1]) || (src[i + 1] === "." && i + 2 < n && isDigit(src[i + 2]))))
      ) {
        let end = i + 1;
        while (end < n && isDigit(src[end])) {
          end += 1;
        }
        if (end < n && src[end] === "." && end + 1 < n && isDigit(src[end + 1])) {
          end += 1;
          while (end < n && isDigit(src[end])) {
            end += 1;
          }
        }
        while (
          end < n &&
          ((src[end] >= "a" && src[end] <= "z") ||
            (src[end] >= "A" && src[end] <= "Z") ||
            src[end] === "%")
        ) {
          end += 1;
        }
        push(inValue || braceDepth === 0 ? "number" : "plain", src.slice(i, end));
        i = end;
        continue;
      }

      if (braceDepth === 0) {
        let end = i + 1;
        while (end < n) {
          const cur = src[end];
          if (
            isWhitespace(cur) ||
            cur === "{" ||
            cur === "}" ||
            cur === ";" ||
            cur === "(" ||
            cur === ")" ||
            cur === "," ||
            cur === '"' ||
            cur === "'" ||
            (cur === "/" && end + 1 < n && src[end + 1] === "*")
          ) {
            break;
          }
          end += 1;
        }
        push("selector", src.slice(i, end));
        i = end;
        continue;
      }

      if (isIdentStart(ch)) {
        let end = i + 1;
        while (end < n && isIdentChar(src[end])) {
          end += 1;
        }
        if (!inValue) {
          let look = end;
          while (look < n && (src[look] === " " || src[look] === "\t")) {
            look += 1;
          }
          if (look < n && src[look] === ":") {
            push("property", src.slice(i, end));
            i = end;
            continue;
          }
        } else if (end < n && src[end] === "(") {
          push("function", src.slice(i, end));
          i = end;
          continue;
        }
        push(!inValue ? "selector" : "plain", src.slice(i, end));
        i = end;
        continue;
      }

      push("plain", ch);
      i += 1;
    }

    return tokens;
  }

  function renderHighlight(src) {
    quickCssCodeEl.replaceChildren();
    if (!src) {
      return;
    }
    if (src.length > MAX_HIGHLIGHT_CHARS) {
      quickCssCodeEl.textContent = src.endsWith("\n") ? `${src} ` : src;
      return;
    }
    const tokens = tokenizeCss(src);
    const fragment = document.createDocumentFragment();
    for (const tok of tokens) {
      if (tok.type === "plain") {
        fragment.appendChild(document.createTextNode(tok.text));
      } else {
        const span = document.createElement("span");
        span.className = `tok-${tok.type}`;
        span.textContent = tok.text;
        fragment.appendChild(span);
      }
    }
    if (src.endsWith("\n")) {
      fragment.appendChild(document.createTextNode(" "));
    }
    quickCssCodeEl.appendChild(fragment);
  }

  function updateGutter(src) {
    let lines = 1;
    for (let i = 0; i < src.length; i += 1) {
      if (src.charCodeAt(i) === 10) {
        lines += 1;
      }
    }
    if (lines === lastLineCount) {
      return;
    }
    lastLineCount = lines;
    const parts = new Array(lines);
    for (let idx = 0; idx < lines; idx += 1) {
      parts[idx] = String(idx + 1);
    }
    editorGutterEl.textContent = parts.join("\n");
  }

  function syncEditorScroll() {
    quickCssHighlightEl.scrollTop = quickCssInputEl.scrollTop;
    quickCssHighlightEl.scrollLeft = quickCssInputEl.scrollLeft;
    editorGutterEl.scrollTop = quickCssInputEl.scrollTop;
  }

  function updateCursor() {
    const pos = quickCssInputEl.selectionStart || 0;
    const text = quickCssInputEl.value;
    let line = 1;
    let lastBreak = -1;
    for (let i = 0; i < pos; i += 1) {
      if (text.charCodeAt(i) === 10) {
        line += 1;
        lastBreak = i;
      }
    }
    const col = pos - lastBreak;
    editorCursorEl.textContent = `Ln ${line}, Col ${col}`;
  }

  function isDirty() {
    return quickCssLoaded && !quickCssOversized && quickCssInputEl.value !== savedQuickCss;
  }

  function getEditorValidationError(value) {
    const byteLength = utf8Encoder.encode(value).length;
    if (byteLength > panelState.max_css_bytes) {
      return `Exceeds ${formatBytes(panelState.max_css_bytes)} limit`;
    }
    if (value.includes("\0")) {
      return "Contains invalid NUL character";
    }
    return null;
  }

  function updateEditorUi() {
    const value = quickCssInputEl.value;
    const byteLength = utf8Encoder.encode(value).length;
    const validationError = quickCssOversized ? null : getEditorValidationError(value);
    const dirty = isDirty();

    editorBytesEl.textContent = `${formatBytes(byteLength)} / ${formatBytes(panelState.max_css_bytes)}`;
    tabDirtyDotEl.hidden = !dirty;

    quickCssInputEl.readOnly = quickCssOversized || !quickCssLoaded;
    btnQuickRevertEl.disabled = !dirty;
    btnQuickSaveEl.disabled = !dirty || Boolean(validationError) || quickCssOversized;

    if (quickCssOversized) {
      editorDirtyPillEl.className = "pill pill-error";
      editorDirtyPillEl.textContent = "Oversized";
    } else if (validationError) {
      editorDirtyPillEl.className = "pill pill-error";
      editorDirtyPillEl.textContent = validationError;
    } else if (dirty) {
      editorDirtyPillEl.className = "pill pill-unsaved";
      editorDirtyPillEl.textContent = "Unsaved";
    } else {
      editorDirtyPillEl.className = "pill pill-saved";
      editorDirtyPillEl.textContent = "Saved";
    }

    if (quickCssOversized) {
      editorBannerEl.hidden = false;
      editorBannerEl.className = "editor-banner is-error";
      editorBannerTextEl.textContent = `quick.css on disk exceeds ${formatBytes(panelState.max_css_bytes)}. Trim or edit it externally first.`;
      btnQuickReloadDiskEl.hidden = true;
    } else if (externalChangePending) {
      editorBannerEl.hidden = false;
      editorBannerEl.className = "editor-banner is-warn";
      editorBannerTextEl.textContent = "quick.css changed on disk while you have unsaved edits.";
      btnQuickReloadDiskEl.hidden = false;
    } else {
      editorBannerEl.hidden = true;
      btnQuickReloadDiskEl.hidden = true;
    }
  }

  function buildValidationList(report, className) {
    const ul = document.createElement("ul");
    ul.className = className;
    ul.setAttribute("aria-label", "CSS security alerts");

    const findings = Array.isArray(report.findings) ? report.findings : [];
    const maxShown = 4;
    const shown = findings.slice(0, maxShown);

    for (const finding of shown) {
      const item = document.createElement("li");
      const isBlocked = finding.severity === "blocked";
      item.className = isBlocked ? "theme-alert-item is-blocked" : "theme-alert-item is-warning";

      const badge = document.createElement("span");
      badge.className = "theme-alert-badge";
      badge.textContent = isBlocked ? "Blocked" : "Warning";
      item.appendChild(badge);

      const msg = document.createElement("span");
      msg.className = "theme-alert-msg";
      msg.textContent = `Ln ${finding.line}: ${finding.message}`;
      item.appendChild(msg);

      if (finding.target) {
        const target = document.createElement("code");
        target.className = "file-chip";
        target.textContent = finding.target;
        item.appendChild(target);
      }

      ul.appendChild(item);
    }

    const totalFindings = (report.blocked_count || 0) + (report.warning_count || 0);
    if (totalFindings > shown.length || report.truncated) {
      const extra = Math.max(totalFindings - shown.length, findings.length - shown.length);
      const more = document.createElement("li");
      more.className = "theme-alert-more";
      more.textContent = `+${extra} more CSS security finding${extra === 1 ? "" : "s"}.`;
      ul.appendChild(more);
    }

    return ul;
  }

  function renderQuickCssSecurityBanner() {
    editorSecurityBannerEl.replaceChildren();
    if (
      quickCssOversized ||
      !quickCssValidation ||
      ((quickCssValidation.blocked_count || 0) === 0 &&
        (quickCssValidation.warning_count || 0) === 0)
    ) {
      editorSecurityBannerEl.hidden = true;
      return;
    }

    const blocked = quickCssValidation.blocked_count || 0;
    const warnings = quickCssValidation.warning_count || 0;
    editorSecurityBannerEl.hidden = false;
    editorSecurityBannerEl.className =
      blocked > 0
        ? "editor-banner editor-security-banner is-error"
        : "editor-banner editor-security-banner is-warn";

    const header = document.createElement("div");
    header.className = "security-banner-header";
    const parts = [];
    if (blocked > 0) {
      parts.push(`${blocked} blocked construct${blocked === 1 ? "" : "s"}`);
    }
    if (warnings > 0) {
      parts.push(`${warnings} warning${warnings === 1 ? "" : "s"}`);
    }
    header.textContent =
      blocked > 0
        ? `${parts.join(", ")} in QuickCSS (blocked rules are neutralized before injection):`
        : `${parts.join(", ")} in QuickCSS:`;
    editorSecurityBannerEl.appendChild(header);

    if (Array.isArray(quickCssValidation.findings) && quickCssValidation.findings.length > 0) {
      editorSecurityBannerEl.appendChild(
        buildValidationList(quickCssValidation, "security-banner-list"),
      );
    }
  }

  function sendLivePreviewNow() {
    if (!quickCssLoaded || quickCssOversized || !panelState.quick_css_enabled) {
      return;
    }
    const css = quickCssInputEl.value;
    if (getEditorValidationError(css)) {
      return;
    }
    invoke("kmusic_quick_css_preview", { css })
      .then((report) => {
        if (quickCssInputEl.value === css) {
          quickCssValidation = report || null;
          renderQuickCssSecurityBanner();
        }
      })
      .catch((err) => {
        setStatus(`Preview error: ${err && err.message ? err.message : String(err)}`);
      });
  }

  function scheduleValidationOnly() {
    if (validateTimer !== null) {
      window.clearTimeout(validateTimer);
      validateTimer = null;
    }
    if (!quickCssLoaded || quickCssOversized) {
      return;
    }
    const css = quickCssInputEl.value;
    if (getEditorValidationError(css)) {
      quickCssValidation = null;
      renderQuickCssSecurityBanner();
      return;
    }
    validateTimer = window.setTimeout(() => {
      validateTimer = null;
      invoke("kmusic_quick_css_validate", { css })
        .then((report) => {
          if (quickCssInputEl.value === css) {
            quickCssValidation = report || null;
            renderQuickCssSecurityBanner();
          }
        })
        .catch(() => {});
    }, PREVIEW_DEBOUNCE_MS);
  }

  function scheduleLivePreview() {
    if (previewTimer !== null) {
      window.clearTimeout(previewTimer);
      previewTimer = null;
    }
    if (validateTimer !== null) {
      window.clearTimeout(validateTimer);
      validateTimer = null;
    }
    if (!chkLivePreviewEl.checked || !panelState.quick_css_enabled || quickCssOversized) {
      scheduleValidationOnly();
      return;
    }
    const css = quickCssInputEl.value;
    if (getEditorValidationError(css)) {
      quickCssValidation = null;
      renderQuickCssSecurityBanner();
      return;
    }
    previewTimer = window.setTimeout(() => {
      previewTimer = null;
      sendLivePreviewNow();
    }, PREVIEW_DEBOUNCE_MS);
  }

  function onEditorInput() {
    const val = quickCssInputEl.value;
    renderHighlight(val);
    updateGutter(val);
    updateCursor();
    syncEditorScroll();
    updateEditorUi();
    scheduleLivePreview();
  }

  function loadEditorBuffer(content) {
    quickCssInputEl.value = content;
    renderHighlight(content);
    updateGutter(content);
    updateCursor();
    syncEditorScroll();
    updateEditorUi();
  }

  function applyQuickCssDiskState(disk) {
    if (!disk || typeof disk !== "object") {
      return;
    }
    const incoming = typeof disk.content === "string" ? disk.content : "";
    const diskOversized = Boolean(disk.oversized);
    const wasLoaded = quickCssLoaded;
    const userDirty = isDirty();

    quickCssLoaded = true;
    quickCssOversized = diskOversized;
    latestDiskQuickCss = incoming;

    if (!wasLoaded || diskOversized || !userDirty) {
      savedQuickCss = incoming;
      savedQuickCssValidation = disk.validation || null;
      quickCssValidation = savedQuickCssValidation;
      externalChangePending = false;
      if (quickCssInputEl.value !== incoming || !wasLoaded) {
        loadEditorBuffer(incoming);
      } else {
        updateEditorUi();
      }
      renderQuickCssSecurityBanner();
    } else if (incoming !== savedQuickCss) {
      externalChangePending = true;
      updateEditorUi();
    } else {
      externalChangePending = false;
      updateEditorUi();
    }
  }

  async function saveQuickCss() {
    if (!isDirty() || quickCssOversized || busy) {
      return;
    }
    const css = quickCssInputEl.value;
    const errMsg = getEditorValidationError(css);
    if (errMsg) {
      setStatus(`Cannot save QuickCSS: ${errMsg}.`);
      return;
    }
    if (previewTimer !== null) {
      window.clearTimeout(previewTimer);
      previewTimer = null;
    }
    if (validateTimer !== null) {
      window.clearTimeout(validateTimer);
      validateTimer = null;
    }
    busy = true;
    try {
      const next = await invoke("kmusic_quick_css_save", { css });
      const persisted = next && typeof next.content === "string" ? next.content : css;
      savedQuickCss = persisted;
      savedQuickCssValidation = next && next.validation ? next.validation : null;
      quickCssValidation = savedQuickCssValidation;
      latestDiskQuickCss = persisted;
      externalChangePending = false;
      if (next && typeof next.enabled === "boolean") {
        panelState.quick_css_enabled = next.enabled;
        updateSummary();
      }
      updateEditorUi();
      renderQuickCssSecurityBanner();
      setStatus("Saved quick.css and applied live.");
    } catch (err) {
      setStatus(`Failed to save quick.css: ${err && err.message ? err.message : String(err)}`);
    } finally {
      busy = false;
    }
  }

  async function revertQuickCss() {
    if (!isDirty()) {
      return;
    }
    if (previewTimer !== null) {
      window.clearTimeout(previewTimer);
      previewTimer = null;
    }
    if (validateTimer !== null) {
      window.clearTimeout(validateTimer);
      validateTimer = null;
    }
    externalChangePending = false;
    quickCssValidation = savedQuickCssValidation;
    loadEditorBuffer(savedQuickCss);
    renderQuickCssSecurityBanner();
    await runAction("kmusic_themes_reload", {}, "Reverted unsaved QuickCSS changes.");
  }

  async function toggleQuickCssEnabled() {
    const nextLabel = panelState.quick_css_enabled ? "Disabled" : "Enabled";
    const next = await runAction("kmusic_themes_toggle_quick_css", {}, `${nextLabel} QuickCSS.`);
    if (next && next.quick_css_enabled && chkLivePreviewEl.checked && isDirty()) {
      sendLivePreviewNow();
    }
  }

  function handleEditorKeydown(event) {
    if (event.key !== "Tab" || event.ctrlKey || event.altKey || event.metaKey) {
      return;
    }
    if (quickCssInputEl.readOnly) {
      return;
    }
    event.preventDefault();
    const value = quickCssInputEl.value;
    const start = quickCssInputEl.selectionStart;
    const end = quickCssInputEl.selectionEnd;

    if (!event.shiftKey) {
      quickCssInputEl.setRangeText("  ", start, end, "end");
      onEditorInput();
      return;
    }

    const lineStart = value.lastIndexOf("\n", start - 1) + 1;
    let removeCount = 0;
    if (value.startsWith("  ", lineStart)) {
      removeCount = 2;
    } else if (value[lineStart] === " " || value[lineStart] === "\t") {
      removeCount = 1;
    }
    if (removeCount === 0) {
      return;
    }
    quickCssInputEl.setRangeText("", lineStart, lineStart + removeCount, "preserve");
    const nextStart = Math.max(lineStart, start - removeCount);
    const nextEnd = Math.max(lineStart, end - removeCount);
    quickCssInputEl.setSelectionRange(nextStart, nextEnd);
    onEditorInput();
  }

  function selectTab(tab) {
    let nextTab = "themes";
    if (tab === "presets") {
      nextTab = "presets";
    } else if (tab === "quickcss") {
      nextTab = "quickcss";
    } else if (tab === "scrobbling") {
      nextTab = "scrobbling";
    }
    activeTab = nextTab;

    const isThemes = nextTab === "themes";
    const isPresets = nextTab === "presets";
    const isQuickCss = nextTab === "quickcss";
    const isScrobbling = nextTab === "scrobbling";

    tabThemesEl.setAttribute("aria-selected", String(isThemes));
    tabPresetsEl.setAttribute("aria-selected", String(isPresets));
    tabQuickCssEl.setAttribute("aria-selected", String(isQuickCss));
    tabScrobblingEl.setAttribute("aria-selected", String(isScrobbling));
    viewThemesEl.hidden = !isThemes;
    viewPresetsEl.hidden = !isPresets;
    viewQuickCssEl.hidden = !isQuickCss;
    viewScrobblingEl.hidden = !isScrobbling;

    if (isQuickCss) {
      window.requestAnimationFrame(() => {
        syncEditorScroll();
        quickCssInputEl.focus();
      });
    } else if (isScrobbling) {
      refreshScrobblerStatus();
    }
  }

  window.__KMUSIC_SELECT_TAB__ = selectTab;

  function renderScrobblerStatus() {
    const st = scrobblerStatus || {};
    dpapiSupportPillEl.className = st.dpapi_supported ? "pill pill-default" : "pill pill-warn";
    dpapiSupportPillEl.textContent = st.dpapi_supported ? "Windows DPAPI" : "DPAPI Unavailable";

    lastfmToggleEl.setAttribute("aria-checked", String(Boolean(st.lastfm_enabled)));
    listenbrainzToggleEl.setAttribute("aria-checked", String(Boolean(st.listenbrainz_enabled)));

    if (st.lastfm_auth_pending) {
      lastfmStatusPillEl.className = "pill pill-unsaved";
      lastfmStatusPillEl.textContent = "Awaiting Browser Approval";
    } else if (st.lastfm_configured) {
      lastfmStatusPillEl.className = "pill pill-default";
      lastfmStatusPillEl.textContent = "Configured";
    } else {
      lastfmStatusPillEl.className = "pill pill-version";
      lastfmStatusPillEl.textContent = "Not Configured";
    }
    btnLastfmCompleteAuthEl.disabled = !Boolean(st.lastfm_auth_pending);

    if (st.listenbrainz_configured) {
      listenbrainzStatusPillEl.className = "pill pill-default";
      listenbrainzStatusPillEl.textContent = "Configured";
    } else {
      listenbrainzStatusPillEl.className = "pill pill-version";
      listenbrainzStatusPillEl.textContent = "Not Configured";
    }

    scrobbleLastTrackEl.textContent = st.last_scrobble
      ? `Last scrobbled: ${st.last_scrobble}`
      : "No tracks scrobbled in this session yet.";

    if (st.last_error) {
      scrobbleLastErrorEl.hidden = false;
      scrobbleLastErrorEl.textContent = `Last error: ${st.last_error}`;
    } else {
      scrobbleLastErrorEl.hidden = true;
      scrobbleLastErrorEl.textContent = "";
    }
  }

  async function runScrobblerAction(cmd, args, successMessage, onSuccess) {
    if (busy) {
      return null;
    }
    busy = true;
    try {
      const next = await invoke(cmd, args);
      if (next && typeof next === "object") {
        scrobblerStatus = next;
        renderScrobblerStatus();
      }
      if (typeof onSuccess === "function") {
        onSuccess();
      }
      if (successMessage) {
        setStatus(successMessage);
      }
      return next;
    } catch (err) {
      setStatus(`Error: ${err && err.message ? err.message : String(err)}`);
      refreshScrobblerStatus();
      return null;
    } finally {
      busy = false;
    }
  }

  async function refreshScrobblerStatus() {
    try {
      const next = await invoke("kmusic_scrobbler_get_status");
      if (next && typeof next === "object") {
        scrobblerStatus = next;
        renderScrobblerStatus();
      }
    } catch (_) {
      // Ignore transient status refresh failures
    }
  }

  async function refreshState() {
    try {
      const [themesNext, quickNext, scrobbleNext] = await Promise.all([
        invoke("kmusic_themes_get_state"),
        invoke("kmusic_quick_css_get"),
        invoke("kmusic_scrobbler_get_status"),
      ]);
      if (themesNext && Array.isArray(themesNext.themes)) {
        panelState = themesNext;
        render();
      }
      if (quickNext) {
        applyQuickCssDiskState(quickNext);
      }
      if (scrobbleNext && typeof scrobbleNext === "object") {
        scrobblerStatus = scrobbleNext;
        renderScrobblerStatus();
      }
      setStatus("Ready — changes apply live to YouTube Music.");
    } catch (err) {
      setStatus(`Failed to load themes: ${err && err.message ? err.message : String(err)}`);
    }
  }

  window.__KMUSIC_REFRESH_THEMES__ = refreshState;

  tabThemesEl.addEventListener("click", () => selectTab("themes"));
  tabPresetsEl.addEventListener("click", () => selectTab("presets"));
  tabQuickCssEl.addEventListener("click", () => selectTab("quickcss"));
  tabScrobblingEl.addEventListener("click", () => selectTab("scrobbling"));

  lastfmToggleEl.addEventListener("click", () => {
    const msg = scrobblerStatus.lastfm_enabled
      ? "Disabled Last.fm scrobbling."
      : "Enabled Last.fm scrobbling.";
    runScrobblerAction("kmusic_scrobbler_toggle", { provider: "lastfm" }, msg);
  });

  listenbrainzToggleEl.addEventListener("click", () => {
    const msg = scrobblerStatus.listenbrainz_enabled
      ? "Disabled ListenBrainz scrobbling."
      : "Enabled ListenBrainz scrobbling.";
    runScrobblerAction("kmusic_scrobbler_toggle", { provider: "listenbrainz" }, msg);
  });

  btnLastfmStartAuthEl.addEventListener("click", () => {
    runScrobblerAction(
      "kmusic_scrobbler_lastfm_start_auth",
      {
        apiKey: lastfmApiKeyEl.value,
        apiSecret: lastfmApiSecretEl.value,
      },
      "Opened Last.fm in browser — approve access, then click Complete Authorization.",
    );
  });

  btnLastfmCompleteAuthEl.addEventListener("click", () => {
    runScrobblerAction(
      "kmusic_scrobbler_lastfm_complete_auth",
      {},
      "Encrypted and saved Last.fm session via Windows DPAPI.",
      () => {
        lastfmApiKeyEl.value = "";
        lastfmApiSecretEl.value = "";
        lastfmSessionKeyEl.value = "";
      },
    );
  });

  btnLastfmSaveEl.addEventListener("click", () => {
    runScrobblerAction(
      "kmusic_scrobbler_save_lastfm",
      {
        apiKey: lastfmApiKeyEl.value,
        apiSecret: lastfmApiSecretEl.value,
        sessionKey: lastfmSessionKeyEl.value,
      },
      "Encrypted and saved Last.fm credentials via Windows DPAPI.",
      () => {
        lastfmApiKeyEl.value = "";
        lastfmApiSecretEl.value = "";
        lastfmSessionKeyEl.value = "";
      },
    );
  });

  btnLastfmClearEl.addEventListener("click", () => {
    runScrobblerAction(
      "kmusic_scrobbler_clear_credentials",
      { provider: "lastfm" },
      "Cleared Last.fm credentials and disabled Last.fm scrobbling.",
      () => {
        lastfmApiKeyEl.value = "";
        lastfmApiSecretEl.value = "";
        lastfmSessionKeyEl.value = "";
      },
    );
  });

  btnListenbrainzSaveEl.addEventListener("click", () => {
    runScrobblerAction(
      "kmusic_scrobbler_save_listenbrainz",
      { token: listenbrainzTokenEl.value },
      "Encrypted and saved ListenBrainz token via Windows DPAPI.",
      () => {
        listenbrainzTokenEl.value = "";
      },
    );
  });

  btnListenbrainzClearEl.addEventListener("click", () => {
    runScrobblerAction(
      "kmusic_scrobbler_clear_credentials",
      { provider: "listenbrainz" },
      "Cleared ListenBrainz token and disabled ListenBrainz scrobbling.",
      () => {
        listenbrainzTokenEl.value = "";
      },
    );
  });

  btnPresetsResetEl.addEventListener("click", () => resetPresets(false));
  btnPresetsClearEl.addEventListener("click", () => resetPresets(true));

  searchInputEl.addEventListener("input", render);
  searchInputEl.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && searchInputEl.value) {
      searchInputEl.value = "";
      render();
    }
  });

  quickCssToggleEl.addEventListener("click", toggleQuickCssEnabled);
  editorQuickCssToggleEl.addEventListener("click", toggleQuickCssEnabled);
  adaptiveColorsToggleEl.addEventListener("click", () => {
    const label = panelState.adaptive_colors_enabled
      ? "Disabled adaptive album art colors."
      : "Enabled adaptive album art colors.";
    runAction("kmusic_themes_toggle_adaptive_colors", {}, label);
  });
  customTitlebarToggleEl.addEventListener("click", () => {
    const label =
      panelState.custom_titlebar_enabled !== false
        ? "Switched to native Windows titlebar."
        : "Enabled integrated Limusic titlebar.";
    runAction("kmusic_themes_toggle_custom_titlebar", {}, label);
  });

  function saveProfileConfiguration() {
    const profiles = panelState.profiles || {};
    const source = profilesSourceEl.value === "schedule" ? "schedule" : "system";
    const parsedLight = hhmmToMinutes(profilesLightStartEl.value);
    const parsedDark = hhmmToMinutes(profilesDarkStartEl.value);
    const lightStartMinutes =
      parsedLight === null ? profiles.light_start_minutes ?? 420 : parsedLight;
    const darkStartMinutes =
      parsedDark === null ? profiles.dark_start_minutes ?? 1140 : parsedDark;
    runAction(
      "kmusic_profiles_configure",
      { source, lightStartMinutes, darkStartMinutes },
      "Saved theme profile settings.",
    );
  }

  profilesToggleEl.addEventListener("click", () => {
    const enabled = Boolean(panelState.profiles && panelState.profiles.enabled);
    const label = enabled
      ? "Disabled automatic theme profiles."
      : "Enabled automatic theme profiles.";
    runAction("kmusic_profiles_toggle", {}, label);
  });

  profilesSourceEl.addEventListener("change", saveProfileConfiguration);
  profilesLightStartEl.addEventListener("change", saveProfileConfiguration);
  profilesDarkStartEl.addEventListener("change", saveProfileConfiguration);

  btnReloadEl.addEventListener("click", () => {
    runAction("kmusic_themes_reload", {}, "Reloaded themes from disk.").then(() => refreshState());
  });

  btnOpenFolderEl.addEventListener("click", () => {
    invoke("kmusic_themes_open_folder").catch((err) => {
      setStatus(`Could not open folder: ${err && err.message ? err.message : String(err)}`);
    });
  });

  btnEditQuickCssEl.addEventListener("click", () => selectTab("quickcss"));

  btnQuickExternalEl.addEventListener("click", () => {
    invoke("kmusic_themes_open_quick_css").catch((err) => {
      setStatus(`Could not open quick.css: ${err && err.message ? err.message : String(err)}`);
    });
  });

  btnQuickSaveEl.addEventListener("click", saveQuickCss);
  btnQuickRevertEl.addEventListener("click", revertQuickCss);

  btnQuickReloadDiskEl.addEventListener("click", () => {
    savedQuickCss = latestDiskQuickCss;
    externalChangePending = false;
    loadEditorBuffer(latestDiskQuickCss);
    scheduleValidationOnly();
    runAction("kmusic_themes_reload", {}, "Loaded quick.css from disk.").then(() => refreshState());
  });

  chkLivePreviewEl.addEventListener("change", () => {
    if (chkLivePreviewEl.checked) {
      sendLivePreviewNow();
    } else if (isDirty()) {
      runAction("kmusic_themes_reload", {}, "Live preview paused (reverted to saved quick.css).");
    }
  });

  quickCssInputEl.addEventListener("input", onEditorInput);
  quickCssInputEl.addEventListener("scroll", syncEditorScroll);
  quickCssInputEl.addEventListener("keydown", handleEditorKeydown);
  quickCssInputEl.addEventListener("click", updateCursor);
  quickCssInputEl.addEventListener("keyup", updateCursor);
  quickCssInputEl.addEventListener("select", updateCursor);

  window.addEventListener("keydown", (event) => {
    if (!event.ctrlKey || event.altKey || event.metaKey || typeof event.key !== "string") {
      return;
    }
    const key = event.key.toLowerCase();
    if (!event.shiftKey && key === "s" && activeTab === "quickcss") {
      event.preventDefault();
      saveQuickCss();
    } else if (event.shiftKey && key === "t") {
      event.preventDefault();
      selectTab("themes");
    } else if (event.shiftKey && key === "b") {
      event.preventDefault();
      selectTab("presets");
    } else if (event.shiftKey && key === "q") {
      event.preventDefault();
      selectTab("quickcss");
    } else if (event.shiftKey && key === "s") {
      event.preventDefault();
      selectTab("scrobbling");
    }
  });

  if (
    window.__KMUSIC_INITIAL_TAB__ === "presets" ||
    window.__KMUSIC_INITIAL_TAB__ === "quickcss" ||
    window.__KMUSIC_INITIAL_TAB__ === "scrobbling"
  ) {
    selectTab(window.__KMUSIC_INITIAL_TAB__);
  }

  refreshState();
})();
