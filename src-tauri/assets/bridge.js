(() => {
  "use strict";

  if (window.location.hostname !== "music.youtube.com") {
    return;
  }

  const STYLE_ID = "kmusic-themes";
  const FILTER_STYLE_ID = "kmusic-filter-style";
  const ADAPTIVE_STYLE_ID = "kmusic-adaptive";
  const CHROME_STYLE_ID = "kmusic-chrome";
  const THEATER_STYLE_ID = "kmusic-theater";
  const MINI_PLAYER_STYLE_ID = "kmusic-mini-player";
  const TITLEBAR_ID = "kmusic-titlebar";
  const FILTER_BAR_ID = "kmusic-playlist-filter";
  const SVG_NS = "http://www.w3.org/2000/svg";

  function applyCss(css) {
    try {
      const text = typeof css === "string" ? css : "";
      let el = document.getElementById(STYLE_ID);
      if (!el) {
        el = document.createElement("style");
        el.id = STYLE_ID;
        const container = document.head || document.documentElement;
        const nextEl =
          document.getElementById(STYLE_ID) ||
          document.getElementById(ADAPTIVE_STYLE_ID) ||
          document.getElementById(CHROME_STYLE_ID) ||
          document.getElementById(THEATER_STYLE_ID) ||
          document.getElementById(MINI_PLAYER_STYLE_ID);
        if (nextEl && nextEl.parentNode === container) {
          container.insertBefore(el, nextEl);
        } else {
          container.appendChild(el);
        }
      }
      if (el.textContent !== text) {
        el.textContent = text;
      }
    } catch (_) {
      // Never break YouTube Music UI
    }
  }

  window.__KMUSIC_APPLY_CSS__ = applyCss;

  function applyAdaptiveCss(css) {
    try {
      const text = typeof css === "string" ? css : "";
      const existing = document.getElementById(ADAPTIVE_STYLE_ID);
      if (!text) {
        if (existing) {
          existing.remove();
        }
        return;
      }
      let el = existing;
      if (!el) {
        el = document.createElement("style");
        el.id = ADAPTIVE_STYLE_ID;
        const container = document.head || document.documentElement;
        const nextEl =
          document.getElementById(CHROME_STYLE_ID) ||
          document.getElementById(THEATER_STYLE_ID) ||
          document.getElementById(MINI_PLAYER_STYLE_ID);
        if (nextEl && nextEl.parentNode === container) {
          container.insertBefore(el, nextEl);
        } else {
          container.appendChild(el);
        }
      }
      if (el.textContent !== text) {
        el.textContent = text;
      }
    } catch (_) {
      // Never break YouTube Music UI
    }
  }

  window.__KMUSIC_APPLY_ADAPTIVE__ = applyAdaptiveCss;

  function applyChromeCss(css) {
    try {
      const text = typeof css === "string" ? css : "";
      const existing = document.getElementById(CHROME_STYLE_ID);
      if (!text) {
        if (existing) {
          existing.remove();
        }
        return;
      }
      let el = existing;
      if (!el) {
        el = document.createElement("style");
        el.id = CHROME_STYLE_ID;
        const container = document.head || document.documentElement;
        const nextEl =
          document.getElementById(THEATER_STYLE_ID) ||
          document.getElementById(MINI_PLAYER_STYLE_ID);
        if (nextEl && nextEl.parentNode === container) {
          container.insertBefore(el, nextEl);
        } else {
          container.appendChild(el);
        }
      }
      if (el.textContent !== text) {
        el.textContent = text;
      }
    } catch (_) {
      // Never break YouTube Music UI
    }
  }

  let latestChromePayload = null;
  let titlebarRefs = null;

  function createSvgNode(tag, attrs) {
    const node = document.createElementNS(SVG_NS, tag);
    for (const [key, value] of Object.entries(attrs)) {
      node.setAttribute(key, String(value));
    }
    return node;
  }

  function createIconSvg(shapes, strokeWidth) {
    const svg = createSvgNode("svg", {
      viewBox: "0 0 16 16",
      fill: "none",
      stroke: "currentColor",
      "stroke-width": strokeWidth || "1.5",
      "stroke-linecap": "round",
      "stroke-linejoin": "round",
      "aria-hidden": "true",
    });
    for (const shape of shapes) {
      svg.appendChild(createSvgNode(shape.tag, shape.attrs));
    }
    return svg;
  }

  const ICON_SHAPES = {
    back: [{ tag: "polyline", attrs: { points: "10 3.5 5.5 8 10 12.5" } }],
    forward: [{ tag: "polyline", attrs: { points: "6 3.5 10.5 8 6 12.5" } }],
    themes: [
      { tag: "line", attrs: { x1: 2.5, y1: 4.5, x2: 13.5, y2: 4.5 } },
      { tag: "line", attrs: { x1: 2.5, y1: 8, x2: 13.5, y2: 8 } },
      { tag: "line", attrs: { x1: 2.5, y1: 11.5, x2: 13.5, y2: 11.5 } },
      { tag: "circle", attrs: { cx: 6, cy: 4.5, r: 1.4, fill: "currentColor", stroke: "none" } },
      { tag: "circle", attrs: { cx: 10.5, cy: 8, r: 1.4, fill: "currentColor", stroke: "none" } },
      { tag: "circle", attrs: { cx: 5.5, cy: 11.5, r: 1.4, fill: "currentColor", stroke: "none" } },
    ],
    theater: [
      { tag: "rect", attrs: { x: 2, y: 3, width: 12, height: 10, rx: 2 } },
      { tag: "line", attrs: { x1: 8, y1: 3.5, x2: 8, y2: 12.5 } },
    ],
    miniPlayer: [
      { tag: "rect", attrs: { x: 2, y: 3, width: 12, height: 10, rx: 1.8 } },
      { tag: "rect", attrs: { x: 8, y: 7.8, width: 4.4, height: 3.4, rx: 0.7 } },
    ],
    scrobbling: [{ tag: "polyline", attrs: { points: "1.8 8 4 8 5.8 4 8.2 12 10.2 6.5 11.8 8 14.2 8" } }],
    search: [
      { tag: "circle", attrs: { cx: 6.8, cy: 6.8, r: 4.3 } },
      { tag: "line", attrs: { x1: 10.1, y1: 10.1, x2: 14, y2: 14 } },
    ],
    minimize: [{ tag: "line", attrs: { x1: 3.5, y1: 8, x2: 12.5, y2: 8 } }],
    maximize: [{ tag: "rect", attrs: { x: 3.5, y: 3.5, width: 9, height: 9, rx: 0.8 } }],
    restore: [
      { tag: "rect", attrs: { x: 3, y: 5.2, width: 7.8, height: 7.8, rx: 0.6 } },
      { tag: "path", attrs: { d: "M5.2 5.2V3.2h7.8v7.8h-2" } },
    ],
    close: [
      { tag: "line", attrs: { x1: 3.8, y1: 3.8, x2: 12.2, y2: 12.2 } },
      { tag: "line", attrs: { x1: 12.2, y1: 3.8, x2: 3.8, y2: 12.2 } },
    ],
  };

  function createTitlebarButton(className, label, iconKey, strokeWidth, onClick) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = className;
    btn.title = label;
    btn.setAttribute("aria-label", label);
    btn.appendChild(createIconSvg(ICON_SHAPES[iconKey], strokeWidth));
    btn.addEventListener("click", (event) => {
      event.stopPropagation();
      onClick();
    });
    return btn;
  }

  function ensureTitlebar() {
    if (!document.body) {
      return null;
    }
    const existing = document.getElementById(TITLEBAR_ID);
    if (existing && titlebarRefs && titlebarRefs.bar === existing) {
      return titlebarRefs;
    }
    if (existing) {
      existing.remove();
    }

    const bar = document.createElement("div");
    bar.id = TITLEBAR_ID;
    bar.setAttribute("role", "banner");
    bar.addEventListener("mousedown", (event) => {
      if (event.button !== 0 || (event.target && event.target.closest("button"))) {
        return;
      }
      event.preventDefault();
      if (event.detail === 2) {
        invokeTauri("kmusic_window_toggle_maximize");
      } else {
        invokeTauri("kmusic_window_start_dragging");
      }
    });

    const left = document.createElement("div");
    left.className = "kmusic-tb-left";
    const backBtn = createTitlebarButton("kmusic-tb-btn", "Back", "back", "1.6", () => {
      window.history.back();
    });
    const forwardBtn = createTitlebarButton("kmusic-tb-btn", "Forward", "forward", "1.6", () => {
      window.history.forward();
    });
    const leftDrag = document.createElement("div");
    leftDrag.className = "kmusic-tb-drag";
    left.append(backBtn, forwardBtn, leftDrag);

    const center = document.createElement("div");
    center.className = "kmusic-tb-center";
    center.textContent = "KMusic";

    const right = document.createElement("div");
    right.className = "kmusic-tb-right";
    const rightDrag = document.createElement("div");
    rightDrag.className = "kmusic-tb-drag";

    const shortcutsGroup = document.createElement("div");
    shortcutsGroup.className = "kmusic-tb-group";

    const themesBtn = createTitlebarButton(
      "kmusic-tb-btn",
      "Themes & QuickCSS (Ctrl+Shift+T)",
      "themes",
      "1.5",
      () => invokeTauri("kmusic_open_themes_panel"),
    );
    const theaterBtn = createTitlebarButton(
      "kmusic-tb-btn",
      "Theater / Lyrics Mode (Ctrl+Shift+L)",
      "theater",
      "1.5",
      () => invokeTauri("kmusic_toggle_theater"),
    );
    theaterBtn.setAttribute("aria-pressed", "false");
    const miniBtn = createTitlebarButton(
      "kmusic-tb-btn",
      "Mini-Player Always-on-Top (Ctrl+Shift+M)",
      "miniPlayer",
      "1.5",
      () => invokeTauri("kmusic_toggle_mini_player"),
    );
    miniBtn.setAttribute("aria-pressed", "false");
    const scrobbleBtn = createTitlebarButton(
      "kmusic-tb-btn",
      "Scrobbling Settings",
      "scrobbling",
      "1.5",
      () => invokeTauri("kmusic_open_scrobbling_panel"),
    );
    shortcutsGroup.append(themesBtn, theaterBtn, miniBtn, scrobbleBtn);

    const sep = document.createElement("span");
    sep.className = "kmusic-tb-sep";
    sep.setAttribute("aria-hidden", "true");

    const minBtn = createTitlebarButton(
      "kmusic-tb-btn kmusic-tb-win-btn",
      "Minimize",
      "minimize",
      "1.3",
      () => invokeTauri("kmusic_window_minimize"),
    );
    const maxBtn = createTitlebarButton(
      "kmusic-tb-btn kmusic-tb-win-btn",
      "Maximize",
      "maximize",
      "1.3",
      () => invokeTauri("kmusic_window_toggle_maximize"),
    );
    const closeBtn = createTitlebarButton(
      "kmusic-tb-btn kmusic-tb-win-btn kmusic-tb-close",
      "Close",
      "close",
      "1.35",
      () => invokeTauri("kmusic_window_close"),
    );

    right.append(rightDrag, shortcutsGroup, sep, minBtn, maxBtn, closeBtn);
    bar.append(left, center, right);
    document.body.appendChild(bar);

    titlebarRefs = {
      bar,
      theaterBtn,
      miniBtn,
      maxBtn,
      maximizedState: null,
    };
    return titlebarRefs;
  }

  function applyChromeState(payload) {
    try {
      latestChromePayload = payload || null;
      if (!payload || !payload.visible) {
        applyChromeCss("");
        const existing = document.getElementById(TITLEBAR_ID);
        if (existing) {
          existing.remove();
        }
        titlebarRefs = null;
        return;
      }

      applyChromeCss(payload.css || "");
      const refs = ensureTitlebar();
      if (!refs) {
        return;
      }

      const theaterActive = Boolean(payload.theater_active);
      refs.theaterBtn.setAttribute("data-active", theaterActive ? "true" : "false");
      refs.theaterBtn.setAttribute("aria-pressed", String(theaterActive));

      const miniActive = Boolean(payload.mini_player_active);
      refs.miniBtn.setAttribute("data-active", miniActive ? "true" : "false");
      refs.miniBtn.setAttribute("aria-pressed", String(miniActive));

      const maximized = Boolean(payload.maximized);
      if (refs.maximizedState !== maximized) {
        refs.maximizedState = maximized;
        const maxLabel = maximized ? "Restore" : "Maximize";
        refs.maxBtn.title = maxLabel;
        refs.maxBtn.setAttribute("aria-label", maxLabel);
        refs.maxBtn.replaceChildren(
          createIconSvg(ICON_SHAPES[maximized ? "restore" : "maximize"], "1.3"),
        );
      }
    } catch (_) {
      // Never break YouTube Music UI
    }
  }

  window.__KMUSIC_APPLY_CHROME__ = applyChromeState;

  let lyricsTabTimer = null;

  function focusLyricsTab() {
    try {
      const layout = document.querySelector("ytmusic-app-layout");
      if (layout && !layout.hasAttribute("player-page-open")) {
        const msTitle = navigator.mediaSession?.metadata?.title;
        const barTitle = document.querySelector("ytmusic-player-bar .title")?.textContent?.trim();
        if (msTitle || barTitle) {
          const toggleBtn = document.querySelector(
            "ytmusic-player-bar .toggle-player-page-button, ytmusic-player-bar tp-yt-paper-icon-button.toggle-player-page-button",
          );
          if (toggleBtn) {
            toggleBtn.click();
          }
        }
      }

      if (lyricsTabTimer !== null) {
        window.clearTimeout(lyricsTabTimer);
      }
      lyricsTabTimer = window.setTimeout(() => {
        lyricsTabTimer = null;
        try {
          const tabs = document.querySelectorAll(
            "ytmusic-player-page tp-yt-paper-tabs tp-yt-paper-tab",
          );
          if (tabs.length >= 2) {
            const tab = tabs[1];
            if (!tab.hasAttribute("disabled") && tab.getAttribute("aria-selected") !== "true") {
              tab.click();
            }
          }
        } catch (_) {
          // Fail-soft if player tabs are unavailable
        }
      }, 350);
    } catch (_) {
      // Never break YouTube Music UI
    }
  }

  function applyTheaterCss(css, focusLyrics) {
    try {
      const text = typeof css === "string" ? css : "";
      const existing = document.getElementById(THEATER_STYLE_ID);
      if (!text) {
        if (existing) {
          existing.remove();
        }
        return;
      }
      let el = existing;
      if (!el) {
        el = document.createElement("style");
        el.id = THEATER_STYLE_ID;
        const container = document.head || document.documentElement;
        const miniEl = document.getElementById(MINI_PLAYER_STYLE_ID);
        if (miniEl && miniEl.parentNode === container) {
          container.insertBefore(el, miniEl);
        } else {
          container.appendChild(el);
        }
      }
      if (el.textContent !== text) {
        el.textContent = text;
      }
      if (focusLyrics === true) {
        focusLyricsTab();
      }
    } catch (_) {
      // Never break YouTube Music UI
    }
  }

  window.__KMUSIC_APPLY_THEATER__ = applyTheaterCss;

  function applyMiniPlayerCss(css) {
    try {
      const text = typeof css === "string" ? css : "";
      const existing = document.getElementById(MINI_PLAYER_STYLE_ID);
      if (!text) {
        if (existing) {
          existing.remove();
        }
        return;
      }
      let el = existing;
      if (!el) {
        el = document.createElement("style");
        el.id = MINI_PLAYER_STYLE_ID;
        (document.head || document.documentElement).appendChild(el);
      }
      if (el.textContent !== text) {
        el.textContent = text;
      }
    } catch (_) {
      // Never break YouTube Music UI
    }
  }

  window.__KMUSIC_APPLY_MINI_PLAYER__ = applyMiniPlayerCss;

  function triggerMediaAction(action) {
    try {
      if (action === "prev") {
        const btn = document.querySelector(
          "ytmusic-player-bar .previous-button, tp-yt-paper-icon-button.previous-button",
        );
        if (btn) {
          btn.click();
        }
      } else if (action === "next") {
        const btn = document.querySelector(
          "ytmusic-player-bar .next-button, tp-yt-paper-icon-button.next-button",
        );
        if (btn) {
          btn.click();
        }
      } else if (action === "play_pause") {
        const btn = document.querySelector(
          "ytmusic-player-bar #play-pause-button, #play-pause-button",
        );
        if (btn) {
          btn.click();
        } else {
          const video = document.querySelector("video");
          if (video) {
            if (video.paused || video.ended) {
              video.play().catch(() => {});
            } else {
              video.pause();
            }
          }
        }
      } else {
        return;
      }
      window.setTimeout(pollMedia, 180);
    } catch (_) {
      // Never break YouTube Music UI
    }
  }

  window.__KMUSIC_MEDIA_ACTION__ = triggerMediaAction;

  // Local DOM-only playlist track filter (zero network/InnerTube calls)
  const FILTER_BASE_CSS =
    "#kmusic-playlist-filter{display:flex;align-items:center;gap:8px;margin:12px 0 10px;padding:6px 12px;max-width:420px;border-radius:999px;background:var(--kmusic-surface,rgba(255,255,255,0.06));border:1px solid var(--kmusic-border,rgba(255,255,255,0.12));color:var(--kmusic-text-muted,#aaa);box-sizing:border-box}" +
    ".kmusic-pf-icon{display:inline-flex;align-items:center;justify-content:center;flex-shrink:0}" +
    ".kmusic-pf-icon svg{width:15px;height:15px;display:block}" +
    ".kmusic-pf-input{flex:1 1 auto;min-width:0;background:transparent;border:none;outline:none;color:var(--kmusic-text,#fff);font-size:13px;font-family:inherit}" +
    ".kmusic-pf-input::-webkit-search-cancel-button{-webkit-appearance:none;appearance:none}" +
    ".kmusic-pf-count{font-size:12px;font-variant-numeric:tabular-nums;white-space:nowrap}" +
    ".kmusic-pf-clear{display:inline-flex;align-items:center;justify-content:center;width:20px;height:20px;padding:0;border-radius:999px;background:rgba(128,138,160,0.16);border:none;color:inherit;cursor:pointer;flex-shrink:0}" +
    ".kmusic-pf-clear[hidden]{display:none !important}" +
    ".kmusic-pf-clear svg{width:12px;height:12px;display:block}" +
    'ytmusic-responsive-list-item-renderer[data-kmusic-filtered="hidden"]{display:none !important}';

  let activeFilterShelf = null;
  let filterRefs = null;
  let filterObserver = null;
  let filterRafId = null;
  let lastFilterPath = "";

  function ensureFilterBaseCss() {
    if (document.getElementById(FILTER_STYLE_ID)) {
      return;
    }
    const container = document.head || document.documentElement;
    if (!container) {
      return;
    }
    const el = document.createElement("style");
    el.id = FILTER_STYLE_ID;
    el.textContent = FILTER_BASE_CSS;
    const themesEl =
      document.getElementById(STYLE_ID) ||
      document.getElementById(ADAPTIVE_STYLE_ID) ||
      document.getElementById(CHROME_STYLE_ID);
    if (themesEl && themesEl.parentNode === container) {
      container.insertBefore(el, themesEl);
    } else {
      container.appendChild(el);
    }
  }

  function normalizeFilterText(value) {
    return String(value || "")
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLowerCase()
      .trim();
  }

  function disconnectFilterObserver() {
    if (filterObserver) {
      filterObserver.disconnect();
      filterObserver = null;
    }
    if (filterRafId !== null) {
      window.cancelAnimationFrame(filterRafId);
      filterRafId = null;
    }
  }

  function schedulePlaylistFilter() {
    if (filterRafId !== null) {
      return;
    }
    filterRafId = window.requestAnimationFrame(() => {
      filterRafId = null;
      applyPlaylistFilter();
    });
  }

  function syncFilterObserver(hasQuery) {
    if (!hasQuery || !activeFilterShelf) {
      disconnectFilterObserver();
      return;
    }
    if (filterObserver) {
      return;
    }
    filterObserver = new MutationObserver(() => {
      schedulePlaylistFilter();
    });
    filterObserver.observe(activeFilterShelf, { childList: true, subtree: true });
  }

  function applyPlaylistFilter() {
    if (!activeFilterShelf || !filterRefs) {
      return;
    }
    const query = normalizeFilterText(filterRefs.input.value);
    const hasQuery = query.length > 0;
    const rows = activeFilterShelf.querySelectorAll("ytmusic-responsive-list-item-renderer");
    let matched = 0;

    for (const row of rows) {
      if (!hasQuery) {
        row.removeAttribute("data-kmusic-filtered");
        matched += 1;
        continue;
      }
      const haystack = normalizeFilterText(row.textContent);
      if (haystack.includes(query)) {
        row.removeAttribute("data-kmusic-filtered");
        matched += 1;
      } else {
        row.setAttribute("data-kmusic-filtered", "hidden");
      }
    }

    filterRefs.count.textContent = hasQuery ? `${matched} / ${rows.length}` : "";
    filterRefs.clearBtn.hidden = !hasQuery;
    syncFilterObserver(hasQuery);
  }

  function resetPlaylistFilter() {
    disconnectFilterObserver();
    if (activeFilterShelf) {
      const hiddenRows = activeFilterShelf.querySelectorAll(
        'ytmusic-responsive-list-item-renderer[data-kmusic-filtered="hidden"]',
      );
      for (const row of hiddenRows) {
        row.removeAttribute("data-kmusic-filtered");
      }
    }
    const existing = document.getElementById(FILTER_BAR_ID);
    if (existing) {
      existing.remove();
    }
    activeFilterShelf = null;
    filterRefs = null;
  }

  function syncPlaylistFilter() {
    try {
      const currentUrl = window.location.pathname + window.location.search;
      if (window.location.pathname !== "/playlist") {
        lastFilterPath = currentUrl;
        resetPlaylistFilter();
        return null;
      }

      const shelf = document.querySelector(
        "ytmusic-browse-response ytmusic-playlist-shelf-renderer",
      );
      if (!shelf || !shelf.parentNode) {
        resetPlaylistFilter();
        return null;
      }

      const existingBar = document.getElementById(FILTER_BAR_ID);
      if (
        shelf === activeFilterShelf &&
        existingBar &&
        filterRefs &&
        filterRefs.bar === existingBar &&
        lastFilterPath === currentUrl
      ) {
        return filterRefs.input;
      }

      lastFilterPath = currentUrl;
      resetPlaylistFilter();
      ensureFilterBaseCss();

      const bar = document.createElement("div");
      bar.id = FILTER_BAR_ID;
      bar.setAttribute("role", "search");

      const iconWrap = document.createElement("span");
      iconWrap.className = "kmusic-pf-icon";
      iconWrap.setAttribute("aria-hidden", "true");
      iconWrap.appendChild(createIconSvg(ICON_SHAPES.search, "1.5"));

      const input = document.createElement("input");
      input.type = "search";
      input.className = "kmusic-pf-input";
      input.placeholder = "Filter loaded tracks... (Ctrl+Shift+F)";
      input.setAttribute("aria-label", "Filter loaded tracks");

      const count = document.createElement("span");
      count.className = "kmusic-pf-count";

      const clearBtn = createTitlebarButton(
        "kmusic-pf-clear",
        "Clear filter (Esc)",
        "close",
        "1.5",
        () => {
          input.value = "";
          applyPlaylistFilter();
          input.focus();
        },
      );
      clearBtn.hidden = true;

      input.addEventListener("input", applyPlaylistFilter);
      input.addEventListener("keydown", (event) => {
        if (event.key === "Escape" && input.value) {
          event.preventDefault();
          event.stopPropagation();
          input.value = "";
          applyPlaylistFilter();
        }
      });

      bar.append(iconWrap, input, count, clearBtn);
      shelf.parentNode.insertBefore(bar, shelf);

      activeFilterShelf = shelf;
      filterRefs = { bar, input, count, clearBtn };
      return input;
    } catch (_) {
      return null;
    }
  }

  window.addEventListener("yt-navigate-finish", syncPlaylistFilter);
  window.addEventListener("popstate", syncPlaylistFilter);

  function invokeTauri(cmd, args) {
    try {
      const internals = window.__TAURI_INTERNALS__;
      if (internals && typeof internals.invoke === "function") {
        return Promise.resolve(internals.invoke(cmd, args || {})).catch(() => null);
      }
    } catch (_) {
      // Ignore if IPC is unavailable
    }
    return Promise.resolve(null);
  }

  function requestInitialCss() {
    invokeTauri("kmusic_get_css").then((css) => {
      if (typeof css === "string") {
        applyCss(css);
      }
    });
    invokeTauri("kmusic_get_adaptive_css").then((css) => {
      if (typeof css === "string") {
        applyAdaptiveCss(css);
      }
    });
    if (latestChromePayload) {
      applyChromeState(latestChromePayload);
    }
    invokeTauri("kmusic_get_chrome_state").then((payload) => {
      if (payload && typeof payload === "object") {
        applyChromeState(payload);
      }
    });
    invokeTauri("kmusic_get_theater_css").then((css) => {
      if (typeof css === "string") {
        applyTheaterCss(css, false);
      }
    });
    invokeTauri("kmusic_get_mini_player_css").then((css) => {
      if (typeof css === "string") {
        applyMiniPlayerCss(css);
      }
    });
    syncPlaylistFilter();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", requestInitialCss, { once: true });
  } else {
    requestInitialCss();
  }

  window.addEventListener(
    "keydown",
    (event) => {
      if (
        !event.ctrlKey &&
        !event.shiftKey &&
        !event.altKey &&
        !event.metaKey &&
        event.key === "F11"
      ) {
        event.preventDefault();
        event.stopPropagation();
        invokeTauri("kmusic_toggle_fullscreen");
        return;
      }
      if (!event.ctrlKey || !event.shiftKey || event.altKey || event.metaKey) {
        return;
      }
      if (typeof event.key !== "string") {
        return;
      }
      const key = event.key.toLowerCase();
      if (key === "t") {
        event.preventDefault();
        event.stopPropagation();
        invokeTauri("kmusic_open_themes_panel");
      } else if (key === "q") {
        event.preventDefault();
        event.stopPropagation();
        invokeTauri("kmusic_open_quick_css_editor");
      } else if (key === "m") {
        event.preventDefault();
        event.stopPropagation();
        invokeTauri("kmusic_toggle_mini_player");
      } else if (key === "l") {
        event.preventDefault();
        event.stopPropagation();
        invokeTauri("kmusic_toggle_theater");
      } else if (key === "f") {
        const input = syncPlaylistFilter();
        if (input) {
          event.preventDefault();
          event.stopPropagation();
          input.focus();
          input.select();
        }
      }
    },
    true,
  );

  // Lightweight observer for opt-in Discord Rich Presence
  let lastKey = "";
  let lastPlaying = null;
  let lastPos = -1;

  function pollMedia() {
    try {
      syncPlaylistFilter();
      const ms = navigator.mediaSession;
      const meta = ms && ms.metadata;
      if (!meta || !meta.title) {
        return;
      }

      const video = document.querySelector("video");
      const playing = video ? !video.paused && !video.ended : ms.playbackState === "playing";
      const positionSecs =
        video && Number.isFinite(video.currentTime) ? video.currentTime : 0;
      const durationSecs =
        video && Number.isFinite(video.duration) ? video.duration : 0;

      const artworks = Array.isArray(meta.artwork) ? meta.artwork : [];
      const bestArt = artworks.length > 0 ? artworks[artworks.length - 1] : null;
      let artworkUrl = bestArt && typeof bestArt.src === "string" ? bestArt.src : null;
      if (!artworkUrl) {
        const barImg = document.querySelector("ytmusic-player-bar img.image");
        if (barImg && typeof barImg.src === "string" && barImg.src.startsWith("https://")) {
          artworkUrl = barImg.src;
        }
      }

      const title = String(meta.title || "").trim();
      const artist = String(meta.artist || "").trim();
      const album = meta.album ? String(meta.album).trim() : null;
      const key = `${title}\u0000${artist}\u0000${album || ""}\u0000${Math.round(durationSecs)}\u0000${artworkUrl || ""}`;

      const seeked = lastPos >= 0 && Math.abs(positionSecs - lastPos) > 2.5;
      if (key !== lastKey || playing !== lastPlaying || seeked) {
        lastKey = key;
        lastPlaying = playing;
        lastPos = positionSecs;

        invokeTauri("kmusic_update_media", {
          snapshot: {
            title,
            artist,
            album,
            artwork_url: artworkUrl,
            playing,
            position_secs: positionSecs,
            duration_secs: durationSecs,
          },
        });
      } else {
        lastPos = positionSecs;
      }
    } catch (_) {
      // Fail-soft
    }
  }

  window.setInterval(pollMedia, 2000);
})();
