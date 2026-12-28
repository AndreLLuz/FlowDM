"use strict";

const FLOWDM_LINK_MENU_ID = "fluxodm-send-link";

function registerExtensionEvent(event, listener, ...options) {
  if (!event || typeof event.addListener !== "function") return false;
  try {
    event.addListener(listener, ...options);
    return true;
  } catch (_) {
    return false;
  }
}

function syncFlowDMContextMenu(chromeApi, enabled) {
  return new Promise((resolve) => {
    const afterRemove = () => {
      // A missing item is expected on first install and after disabling it.
      void chromeApi.runtime?.lastError;
      if (!enabled) {
        resolve(true);
        return;
      }
      try {
        chromeApi.contextMenus.create(
          { id: FLOWDM_LINK_MENU_ID, title: "Baixar com FlowDM", contexts: ["link"] },
          () => {
            const error = chromeApi.runtime?.lastError;
            resolve(!error);
          },
        );
      } catch (_) {
        resolve(false);
      }
    };

    try {
      chromeApi.contextMenus.remove(FLOWDM_LINK_MENU_ID, afterRemove);
    } catch (_) {
      afterRemove();
    }
  });
}

if (typeof module !== "undefined") {
  module.exports = { FLOWDM_LINK_MENU_ID, registerExtensionEvent, syncFlowDMContextMenu };
}
