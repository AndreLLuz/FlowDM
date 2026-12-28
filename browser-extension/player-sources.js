"use strict";
(() => {
  // This script runs in the page world. It reads only Video.js source descriptors;
  // extension permissions, settings and download actions stay in the isolated world.
  const requestEvent = "flowdm:query-player-sources";
  const responseEvent = "flowdm:player-sources";

  function descriptors(values, baseUrl) {
    if (!Array.isArray(values)) return [];
    const result = [];
    for (const entry of values.slice(0, 40)) {
      if (!entry || typeof entry.src !== "string" || entry.src.length > 8192) continue;
      try {
        const url = new URL(entry.src, baseUrl);
        if (!/^https?:$/.test(url.protocol) || url.username || url.password || url.search || url.hash) continue;
        result.push({src:url.href, type:typeof entry.type === "string" ? entry.type.slice(0,100) : "",
          label:typeof entry.label === "string" ? entry.label.slice(0,40) : "",
          res:typeof entry.res === "string" || typeof entry.res === "number" ? String(entry.res).slice(0,40) : ""});
      } catch (_) { /* Ignore malformed source descriptors. */ }
    }
    return result;
  }

  function readPlayers(videojs, baseUrl) {
    if (typeof videojs?.getPlayers !== "function") return [];
    const result = [];
    for (const player of Object.values(videojs.getPlayers() || {}).slice(0, 32)) {
      try {
        const element = player?.el?.();
        const media = /^(VIDEO|AUDIO)$/.test(element?.tagName || "") ? element : element?.querySelector?.("video,audio");
        if (!media || media.mediaKeys || media.srcObject || !media.currentSrc) continue;
        const current = new URL(media.currentSrc, baseUrl).href;
        const configured = descriptors(player.options?.()?.sources, baseUrl);
        const active = descriptors(player.currentSources?.(), baseUrl);
        const matches = list => list.some(source => source.src === current);
        // The active list represents a new playlist item when it has multiple sources.
        // A singleton active list is common after a quality switch; retain the configured
        // alternatives only when they include the source actually playing.
        const selected = active.length > 1 && matches(active) ? active : matches(configured) ? configured : active;
        if (!matches(selected)) continue;
        const sources = selected.map(source => {
          const original = configured.find(item => item.src === source.src);
          return {...source, label:source.label || original?.label || "", res:source.res || original?.res || ""};
        });
        result.push({media, sources});
      } catch (_) { /* A disposed or unsupported player must not stop other players. */ }
    }
    return result;
  }

  if (typeof module !== "undefined" && module.exports) module.exports = {readPlayers};
  if (typeof document !== "undefined") document.addEventListener(requestEvent, () => {
    try {
      for (const {media,sources} of readPlayers(window.videojs, document.baseURI)) {
        media.dispatchEvent(new CustomEvent(responseEvent,{bubbles:true,detail:JSON.stringify(sources)}));
      }
    } catch (_) { /* The page may not expose a compatible Video.js API. */ }
  });
})();
