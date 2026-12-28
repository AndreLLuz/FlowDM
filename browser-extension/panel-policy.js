"use strict";
const FlowPanel = (() => {
  const formats = new Set("mp4 webm m4v ogv mp3 m4a aac wav ogg flac opus".split(" "));
  const words = value => String(value || "").toLowerCase().split(/\s+/).filter(Boolean);
  const hostMatches = (host, entries) => words(entries).some(entry => host === entry || host.endsWith("." + entry));
  function direct(raw) {
    if (!FluxCapture.safeCandidateUrl(raw)) return null;
    const url = new URL(raw);
    const ext = url.pathname.match(/\.([a-z0-9]+)$/i)?.[1]?.toLowerCase();
    if (!ext || /^(m3u8?|mpd|ism|isml|ts|m4s)$/.test(ext)) return null;
    return { url: url.href, ext };
  }
  function allowedPage(page, prefs, links = false) {
    const host = FluxCapture.hostname(page);
    return !!host && !hostMatches(host, prefs.excluded_sites) &&
      (!links || !words(prefs.link_sites).length || hostMatches(host, prefs.link_sites));
  }
  function declaredSource(source) {
    const candidate = direct(source.src);
    if (!candidate || !formats.has(candidate.ext) || /mpegurl|dash\+xml/i.test(source.type || "")) return null;
    const labels = [source.getAttribute?.("data-quality"), source.label, source.getAttribute?.("label"), source.res, source.getAttribute?.("res")];
    const quality = labels.map(value => String(value || "").match(/^\s*(\d{3,4})p?\s*$/i)?.[1]).find(Boolean) || "";
    return { ...candidate, quality };
  }
  // Players such as Video.js consume their <source> elements during initialization.
  // Keep only declarations belonging to the same player, even when removed before metadata loads.
  function createSourceStore() {
    const groups = new WeakMap();
    let javascriptGroups = new WeakMap();
    const retiredByParent = new WeakMap();
    function remember(player, nodes) {
      if (!/^(VIDEO|AUDIO)$/.test(player?.tagName || "")) return;
      let group = groups.get(player);
      if (!group) { group = new Map(); groups.set(player, group); }
      for (const node of nodes) {
        if (node.tagName !== "SOURCE") continue;
        const source = declaredSource(node);
        if (source && (group.has(source.url) || group.size < 40)) group.set(source.url, source);
      }
    }
    function snapshot(player) { remember(player, player.querySelectorAll("source[src]")); }
    function observe(records) {
      for (const record of records) {
        if (record.type === "attributes") {
          if (record.target.tagName === "SOURCE") remember(record.target.parentElement, [record.target]);
          continue;
        }
        remember(record.target, [...record.addedNodes, ...record.removedNodes]);
        for (const node of record.removedNodes) {
          if (!/^(VIDEO|AUDIO)$/.test(node.tagName || "")) continue;
          snapshot(node);
          const retired = retiredByParent.get(record.target) || [];
          if (!retired.includes(node)) retired.push(node);
          retiredByParent.set(record.target, retired.slice(-8));
        }
        for (const node of record.addedNodes) {
          if (/^(VIDEO|AUDIO)$/.test(node.tagName || "")) snapshot(node);
          for (const player of node.querySelectorAll?.("video,audio") || []) snapshot(player);
        }
      }
    }
    function alternatives(player, current) {
      snapshot(player);
      let group = groups.get(player);
      if (!group?.has(current.url)) {
        // Some players replace the original video element with a technology element.
        // Restore a unique matching declaration set from its immediate container only.
        const parent = player.parentElement;
        const retired = parent && retiredByParent.get(parent);
        const matching = (retired || []).filter(old => old !== player && groups.get(old)?.has(current.url));
        if (matching.length === 1) {
          group = new Map(groups.get(matching[0]));
          groups.set(player,group);
          retiredByParent.set(parent,retired.filter(old=>old!==matching[0]));
        }
      }
      // A reused player with a new, unrelated video must not offer stale sources.
      return group?.has(current.url) ? [...group.values()] : [];
    }
    function beginJavaScriptScan() { javascriptGroups = new WeakMap(); }
    function rememberJavaScript(player, sources) {
      if (!/^(VIDEO|AUDIO)$/.test(player?.tagName || "") || !Array.isArray(sources)) return;
      const group = new Map();
      for (const source of sources.slice(0,40)) {
        if (!source || typeof source.src !== "string" || typeof source.type !== "string") continue;
        const candidate = declaredSource(source);
        if (candidate) group.set(candidate.url,candidate);
      }
      if (group.size) javascriptGroups.set(player,group);
    }
    function javascriptAlternatives(player,current) {
      const group=javascriptGroups.get(player);
      return group?.has(current.url) ? [...group.values()] : null;
    }
    return { observe, snapshot, alternatives, beginJavaScriptScan, rememberJavaScript, javascriptAlternatives };
  }
  function mediaCandidates(player, prefs, page, encrypted = false, store = null) {
    if (!prefs.media_enabled || !allowedPage(page, prefs) || encrypted || player.mediaKeys ||
      player.srcObject || !Number.isFinite(player.duration) || player.duration <= 0) return [];
    const current = direct(player.currentSrc);
    if (!current || !formats.has(current.ext)) return [];
    const found = new Map();
    const alternatives = store?.javascriptAlternatives(player,current) ?? [
      ...(store?.alternatives(player,current) || []),
      ...[...player.querySelectorAll("source[src]")].map(declaredSource).filter(Boolean)];
    const sources = [{...current, quality: ""}, ...alternatives];
    for (const source of sources) {
      if (!words(prefs.formats).includes(source.ext)) continue;
      const quality = source.url === current.url && player.videoHeight > 0 ? String(player.videoHeight) : source.quality;
      if (!found.has(source.url) || quality) found.set(source.url, { url:source.url, ext:source.ext, label: `${quality ? quality + "p · " : "Qualidade não informada · "}${source.ext.toUpperCase()}` });
    }
    return [...found.values()].slice(0, 20);
  }
  function linkCandidates(anchors, selection, prefs, page) {
    if (!prefs.links_enabled || !allowedPage(page, prefs, true) || !selection || selection.isCollapsed) return [];
    const found = new Map();
    for (const anchor of anchors) {
      if (!selection.containsNode(anchor, true)) continue;
      const item = direct(anchor.href);
      if (item) found.set(item.url, {...item, label: (anchor.textContent || item.ext).trim().slice(0, 100) || item.ext});
      if (found.size >= 20) break;
    }
    return [...found.values()];
  }
  function sizeAllows(bytes, minimumKb) {
    return !minimumKb || (Number.isSafeInteger(bytes) && bytes >= minimumKb * 1000);
  }
  return { direct, allowedPage, createSourceStore, mediaCandidates, linkCandidates, sizeAllows, formats };
})();
if (typeof module !== "undefined") module.exports = FlowPanel;
