(() => {
  "use strict";

  if (window.location.hostname !== "music.youtube.com") {
    return;
  }

  const STYLE_ID = "kmusic-themes";
  const ADAPTIVE_STYLE_ID = "kmusic-adaptive";
  const MINI_PLAYER_STYLE_ID = "kmusic-mini-player";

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
    } catch (_) {
      // Never break YouTube Music UI
    }
  }

  window.__KMUSIC_APPLY_ADAPTIVE__ = applyAdaptiveCss;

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
