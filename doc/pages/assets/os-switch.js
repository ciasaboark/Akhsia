/* A switch in the header that shows keyboard shortcuts for Windows, macOS or Linux.
 *
 * The first visit starts with the reader's own system, and the choice is remembered in the browser. A page can also be
 * opened with ?os=mac (or win, or linux) to show a particular system. The switch also picks the matching tab in any
 * group of tabs on the page, so that install steps and shortcuts follow the same choice. */
(function () {
  "use strict";

  var STORAGE_KEY = "akhsia-docs-os";
  var SYSTEMS = [
    { id: "win", label: "Windows" },
    { id: "mac", label: "macOS" },
    { id: "linux", label: "Linux" },
  ];

  function isSystem(id) {
    return SYSTEMS.some(function (system) {
      return system.id === id;
    });
  }

  /* The reader's own system, as far as the browser says. */
  function detect() {
    var platform =
      (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || navigator.userAgent || "";
    if (/mac|iphone|ipad/i.test(platform)) return "mac";
    if (/win/i.test(platform)) return "win";
    return "linux";
  }

  function stored() {
    try {
      var id = window.localStorage.getItem(STORAGE_KEY);
      return isSystem(id) ? id : null;
    } catch (error) {
      return null;
    }
  }

  function remember(id) {
    try {
      window.localStorage.setItem(STORAGE_KEY, id);
    } catch (error) {
      /* The browser does not keep it; the choice still holds for this visit. */
    }
  }

  function fromAddress() {
    var id = new URLSearchParams(window.location.search).get("os");
    return isSystem(id) ? id : null;
  }

  var current = fromAddress() || stored() || detect();

  /* Selects the tab of every tab group that is named after the system. */
  function syncTabs(id) {
    var label = SYSTEMS.filter(function (system) {
      return system.id === id;
    })[0].label;
    document.querySelectorAll(".tabbed-labels > label").forEach(function (tab) {
      if (tab.textContent.trim() === label) {
        var input = document.getElementById(tab.getAttribute("for"));
        if (input && !input.checked) tab.click();
      }
    });
  }

  function show(id) {
    current = id;
    document.documentElement.setAttribute("data-os", id);
    document.querySelectorAll(".os-switch button").forEach(function (button) {
      button.setAttribute("aria-checked", String(button.dataset.os === id));
    });
    syncTabs(id);
  }

  function choose(id) {
    remember(id);
    show(id);
  }

  /* Puts the switch in the header, once. */
  function build() {
    var header = document.querySelector(".md-header__inner");
    if (!header || header.querySelector(".os-switch")) return;
    var group = document.createElement("div");
    group.className = "os-switch";
    group.setAttribute("role", "radiogroup");
    group.setAttribute("aria-label", "Show keyboard shortcuts for");
    SYSTEMS.forEach(function (system) {
      var button = document.createElement("button");
      button.type = "button";
      button.setAttribute("role", "radio");
      button.dataset.os = system.id;
      /* The icon says it at a glance; the title is the tooltip, and the label is what a screen reader reads. */
      button.title = system.label;
      button.setAttribute("aria-label", system.label);
      var icon = document.createElement("span");
      icon.className = "os-icon os-icon-" + system.id;
      icon.setAttribute("aria-hidden", "true");
      button.appendChild(icon);
      button.addEventListener("click", function () {
        choose(system.id);
      });
      group.appendChild(button);
    });
    var search = header.querySelector(".md-search");
    header.insertBefore(group, search || null);
    show(current);
  }

  function start() {
    show(current);
    build();
  }

  /* Set at once, so that the first paint already has the right system. */
  document.documentElement.setAttribute("data-os", current);

  if (window.document$ && window.document$.subscribe) {
    /* Material loads pages in place; the header and the new page's tabs need the choice again each time. */
    window.document$.subscribe(start);
  } else if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", start);
  } else {
    start();
  }
})();
