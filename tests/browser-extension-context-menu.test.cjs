const test = require("node:test");
const assert = require("node:assert/strict");
const {
  FLOWDM_LINK_MENU_ID,
  registerExtensionEvent,
  syncFlowDMContextMenu,
} = require("../browser-extension/context-menu.js");

function mockChrome(initial = []) {
  const menus = new Map(initial.map((id) => [id, true]));
  const chromeApi = {
    runtime: { lastError: null },
    contextMenus: {
      remove(id, callback) {
        menus.delete(id);
        queueMicrotask(callback);
      },
      create(item, callback) {
        menus.set(item.id, item);
        queueMicrotask(callback);
      },
    },
  };
  return { chromeApi, menus };
}

test("context menu can be disabled and re-enabled after extension reload", async () => {
  const { chromeApi, menus } = mockChrome([FLOWDM_LINK_MENU_ID]);

  assert.equal(await syncFlowDMContextMenu(chromeApi, false), true);
  assert.equal(menus.has(FLOWDM_LINK_MENU_ID), false);

  assert.equal(await syncFlowDMContextMenu(chromeApi, true), true);
  assert.deepEqual(menus.get(FLOWDM_LINK_MENU_ID), {
    id: FLOWDM_LINK_MENU_ID,
    title: "Baixar com FlowDM",
    contexts: ["link"],
  });
});

test("context menu remains absent when the saved preference is disabled", async () => {
  const { chromeApi, menus } = mockChrome();
  assert.equal(await syncFlowDMContextMenu(chromeApi, false), true);
  assert.equal(menus.has(FLOWDM_LINK_MENU_ID), false);
});

test("worker event registration safely skips an API event that is absent", () => {
  assert.equal(registerExtensionEvent(undefined, () => assert.fail("listener must not run")), false);
  assert.equal(registerExtensionEvent({}, () => assert.fail("listener must not run")), false);
});
