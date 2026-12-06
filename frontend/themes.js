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
  const btnReloadEl = document.getElementById("btn-reload");
  const btnOpenFolderEl = document.getElementById("btn-open-folder");
  const btnEditQuickCssEl = document.getElementById("btn-edit-quick-css");

  let panelState = {
    themes: [],
    quick_css_enabled: true,
    max_css_bytes: 512 * 1024,
  };
  let busy = false;
  let dragSourceFilename = null;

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

  function updateSummary() {
    const active = panelState.themes.filter((t) => t.enabled).length;
    const total = panelState.themes.length;
    activeCountEl.textContent = `${active} / ${total} active`;
    quickCssToggleEl.setAttribute("aria-checked", String(Boolean(panelState.quick_css_enabled)));
  }

  async function runAction(cmd, args, successMessage) {
    if (busy) {
      return;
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
    } catch (err) {
      setStatus(`Error: ${err && err.message ? err.message : String(err)}`);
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

  function render() {
    updateSummary();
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

  async function refreshState() {
    try {
      const next = await invoke("kmusic_themes_get_state");
      if (next && Array.isArray(next.themes)) {
        panelState = next;
        render();
        setStatus("Ready — changes apply live to YouTube Music.");
      }
    } catch (err) {
      setStatus(`Failed to load themes: ${err && err.message ? err.message : String(err)}`);
    }
  }

  window.__KMUSIC_REFRESH_THEMES__ = refreshState;

  searchInputEl.addEventListener("input", render);
  searchInputEl.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && searchInputEl.value) {
      searchInputEl.value = "";
      render();
    }
  });

  quickCssToggleEl.addEventListener("click", () => {
    const nextState = panelState.quick_css_enabled ? "Disabled" : "Enabled";
    runAction("kmusic_themes_toggle_quick_css", {}, `${nextState} QuickCSS.`);
  });

  btnReloadEl.addEventListener("click", () => {
    runAction("kmusic_themes_reload", {}, "Reloaded themes from disk.");
  });

  btnOpenFolderEl.addEventListener("click", () => {
    invoke("kmusic_themes_open_folder").catch((err) => {
      setStatus(`Could not open folder: ${err && err.message ? err.message : String(err)}`);
    });
  });

  btnEditQuickCssEl.addEventListener("click", () => {
    invoke("kmusic_themes_open_quick_css").catch((err) => {
      setStatus(`Could not open quick.css: ${err && err.message ? err.message : String(err)}`);
    });
  });

  refreshState();
})();
