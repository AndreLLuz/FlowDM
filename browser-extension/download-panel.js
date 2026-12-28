"use strict";
(() => {
  let settings = null;
  const encrypted = new WeakSet(), dismissed = new WeakSet(), panels = new Map();
  const sourceStore = FlowPanel.createSourceStore();
  let scanningJavaScript = false, lastJavaScriptScan = -Infinity;
  document.addEventListener("flowdm:player-sources", event => {
    if (!scanningJavaScript || typeof event.detail !== "string" || event.detail.length > 400000) return;
    try { sourceStore.rememberJavaScript(event.target,JSON.parse(event.detail)); } catch (_) { /* Page data is untrusted. */ }
  }, true);
  function scanJavaScriptSources() {
    if (performance.now() - lastJavaScriptScan < 500) return;
    lastJavaScriptScan = performance.now();
    sourceStore.beginJavaScriptScan();
    scanningJavaScript = true;
    try { document.dispatchEvent(new Event("flowdm:query-player-sources")); }
    finally { scanningJavaScript = false; }
  }
  const sourceObserver = new MutationObserver(records => sourceStore.observe(records));
  // Observe the document itself at document_start, before any player script runs.
  sourceObserver.observe(document, {childList:true, subtree:true, attributes:true, attributeFilter:["src","label","data-quality","res"]});
  for (const player of document.querySelectorAll("video,audio")) sourceStore.snapshot(player);
  let selectionPanel = null, selectionKey = "", selectionDismissed = "";
  const sizes = new Map();
  function mediaSizeAllows(item, minimumKb) {
    if (!minimumKb) return true;
    // Only probe known direct files on the current origin. No cookies or redirects.
    if (new URL(item.url).origin !== location.origin) return false;
    if (!sizes.has(item.url) && sizes.size < 64) {
      sizes.set(item.url, null);
      fetch(item.url,{method:"HEAD",credentials:"omit",redirect:"error"}).then(response=>{
        const length=response.headers.get("content-length");
        if(response.ok && length!==null && /^\d+$/.test(length)) sizes.set(item.url,Number(length));
      }).catch(()=>{});
    }
    return FlowPanel.sizeAllows(sizes.get(item.url),minimumKb);
  }
  function message(payload) {
    return new Promise(resolve => {
      try { chrome.runtime.sendMessage(payload, result => {
        const error = chrome.runtime.lastError;
        resolve(error ? null : result);
      }); } catch (_) { resolve(null); }
    });
  }
  function makePanel(items, compact, title, kind, close) {
    const host = document.createElement("div");
    host.style.cssText = "position:fixed;z-index:2147483646;max-width:calc(100vw - 16px);";
    const root = host.attachShadow({mode:"closed"});
    const style = document.createElement("style");
    style.textContent = `:host{all:initial} section{font:13px system-ui;color:#fff;background:#243343;border:1px solid #536e84;border-radius:7px;box-shadow:0 3px 12px #0006;padding:4px;max-width:340px} button{font:inherit;color:white;background:#38566c;border:0;padding:7px 10px;border-radius:4px;cursor:pointer} button:hover,button:focus-visible{background:#087db2} .choices{display:grid;gap:4px;padding-top:4px} [hidden]{display:none!important} .status{max-width:300px;overflow-wrap:anywhere}`;
    const section = document.createElement("section"), toggle = document.createElement("button"), dismiss = document.createElement("button"), choices = document.createElement("div"), status = document.createElement("div");
    // Clicking the selected-links panel must not collapse the selection before click.
    section.addEventListener("mousedown", event => event.preventDefault());
    toggle.textContent = compact ? "↓" : title;
    toggle.setAttribute("aria-label", title);
    dismiss.textContent = "×"; dismiss.setAttribute("aria-label", "Fechar painel");
    choices.className = "choices"; choices.hidden = true; status.className = "status";
    toggle.addEventListener("click", event => { if (event.isTrusted) choices.hidden = !choices.hidden; });
    dismiss.addEventListener("click", event => { if (event.isTrusted) close(); });
    items.forEach((candidate, index) => {
      const button = document.createElement("button"); button.textContent = `${index + 1}. ${candidate.label}`;
      button.addEventListener("click", async event => {
        if (!event.isTrusted || button.disabled) return;
        button.disabled = true;
        const response = await message({type:"panelDownload",kind,url:candidate.url});
        status.textContent = response?.ok ? "Enviado ao FlowDM" : "Não foi possível enviar ao FlowDM";
        button.disabled = false;
      });
      choices.append(button);
    });
    section.append(toggle,dismiss,choices,status); root.append(style,section);
    document.documentElement.append(host);
    return host;
  }
  function place(host, rect) {
    host.style.left = `${Math.max(4,Math.min(rect.right-host.offsetWidth,innerWidth-host.offsetWidth-4))}px`;
    host.style.top = `${Math.max(4,Math.min(rect.top+4,innerHeight-host.offsetHeight-4))}px`;
  }
  function render() {
    const prefs = settings?.prefs, rules = settings?.rules;
    const players = document.querySelectorAll("video,audio");
    for (const [player, panel] of panels) {
      if (!player.isConnected || !prefs) { panel.host.remove(); panels.delete(player); }
    }
    if (!prefs || !rules) { selectionPanel?.remove(); selectionPanel=null; selectionKey=""; return; }
    if (prefs.media_enabled) scanJavaScriptSources();
    const filter = items => items.filter(item => !FluxCapture.excludedByRules(item.url,rules));
    for (const player of players) {
      const rect = player.getBoundingClientRect();
      const items = !dismissed.has(player) && rect.width>0 && rect.height>0 && rect.bottom>0 && rect.top<innerHeight ? filter(FlowPanel.mediaCandidates(player,prefs,location.href,encrypted.has(player),sourceStore)).filter(item=>mediaSizeAllows(item,prefs.minimum_kb)) : [];
      const key = JSON.stringify([prefs.media_compact,items]);
      let panel=panels.get(player);
      if (panel && (!items.length || panel.key!==key)) { panel.host.remove(); panels.delete(player); panel=null; }
      if (!items.length) continue;
      if (!panel) {
        const host=makePanel(items,prefs.media_compact,player.tagName==="AUDIO"?"Baixar este áudio":"Baixar este vídeo","media",()=>{dismissed.add(player);render();});
        panel={host,key}; panels.set(player,panel);
      }
      place(panel.host,rect);
    }
    const selection=window.getSelection();
    const items=filter(FlowPanel.linkCandidates(document.querySelectorAll("a[href]"),selection,prefs,location.href));
    const key=JSON.stringify([prefs.links_compact,items]);
    if (!items.length || key!==selectionKey) { selectionPanel?.remove(); selectionPanel=null; selectionKey=key; }
    if (!items.length) { selectionDismissed=""; return; }
    if (key===selectionDismissed) return;
    if (!selectionPanel) selectionPanel=makePanel(items,prefs.links_compact,"Baixar links selecionados","links",()=>{selectionDismissed=key;selectionPanel?.remove();selectionPanel=null;});
    if (selection.rangeCount) place(selectionPanel,selection.getRangeAt(0).getBoundingClientRect());
  }
  document.addEventListener("encrypted",event=>{encrypted.add(event.target);render();},true);
  document.addEventListener("loadedmetadata",render,true);
  document.addEventListener("selectionchange",render);
  window.addEventListener("scroll",render,true);
  window.addEventListener("resize",render);
  async function refresh() { const result=await message({type:"panelSettings"}); settings=result?.ok?result:null; render(); }
  if (document.readyState==="loading") document.addEventListener("DOMContentLoaded",refresh,{once:true}); else refresh();
  setInterval(render,1000);
  setInterval(refresh,30000);
})();
