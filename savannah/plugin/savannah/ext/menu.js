// On Linux and Windows the page's right-click menu is Chromium's own, which shows none of Ardia's plugins: this
// puts Reload Every in it. The choices are those of src/reloads.ts.
const hostFeatures = savannahModel.normalize().features;
if (hostFeatures.onLinux || hostFeatures.onWindows) {
  const reload = "reload";
  const choices = { off: "Off", 1: "Every Minute", 5: "Every 5 Minutes", 15: "Every 15 Minutes", 30: "Every 30 Minutes", 60: "Every Hour" };
  chrome.contextMenus.removeAll(() => {
    const where = { contexts: ["page"], documentUrlPatterns: ["http://*/*", "https://*/*"] };
    chrome.contextMenus.create({ id: reload, title: "Reload Every", ...where });
    for (const id of ["1", "5", "15", "30", "60", "off"])
      chrome.contextMenus.create({ id, parentId: reload, title: choices[id], ...where });
  });
  chrome.contextMenus.onClicked.addListener(({ menuItemId }) => ardiaPluginBridge.send("reload-every", menuItemId));
}
