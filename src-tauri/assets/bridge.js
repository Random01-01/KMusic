(() => {
  "use strict";

  if (window.location.hostname !== "music.youtube.com") {
    return;
  }

  const STYLE_ID = "kmusic-themes";
  const ADAPTIVE_STYLE_ID = "kmusic-adaptive";
  const CHROME_STYLE_ID = "kmusic-chrome";
  const THEATER_STYLE_ID = "kmusic-theater";
  const MINI_PLAYER_STYLE_ID = "kmusic-mini-player";
  const TITLEBAR_ID = "kmusic-titlebar";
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

  function invokeTauri(cmd, args) {
    try {
      const internals = window.__TAURI_INTERNALS__;
      if (internals && typeof internals.invoke === "function") {
        return internals.invoke(cmd, args || {});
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
