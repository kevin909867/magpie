// Magpie progressive enhancement.
//
// The server renders every page. This script upgrades two things:
//   1. same-origin navigation swaps the page in place, with history support,
//      so the stylesheet never reloads and the app feels continuous;
//   2. a running search poll a small status endpoint and swaps in the finished
//      results, instead of reloading the whole page on a timer.
//
// Everything still works with JavaScript disabled.

(function () {
  "use strict";

  var pollTimer = null;

  function sameOrigin(url) {
    try {
      var parsed = new URL(url, window.location.href);
      return parsed.origin === window.location.origin;
    } catch (error) {
      return false;
    }
  }

  function shouldHandle(link) {
    if (!link || link.target || link.hasAttribute("download")) return false;
    if (link.hasAttribute("data-no-nav")) return false;
    var href = link.getAttribute("href");
    if (!href || href.charAt(0) === "#") return false;
    if (/^(mailto:|tel:|javascript:)/i.test(href)) return false;
    var url = new URL(href, window.location.href);
    if (url.pathname.indexOf("/static/") === 0) return false;
    if (url.pathname === window.location.pathname && url.search === window.location.search) {
      return false;
    }
    return sameOrigin(url.href);
  }

  async function fetchDocument(url) {
    var response = await fetch(url, {
      credentials: "same-origin",
      headers: { "X-Magpie-Navigation": "1" },
      cache: "no-store"
    });
    if (!response.ok) throw new Error("HTTP " + response.status);
    var type = response.headers.get("content-type") || "";
    if (type.indexOf("text/html") === -1) throw new Error("not a page");
    var html = await response.text();
    return new DOMParser().parseFromString(html, "text/html");
  }

  function swap(doc, url, push) {
    var nextMain = doc.querySelector("#main");
    var main = document.querySelector("#main");
    if (!nextMain || !main) throw new Error("page shape changed");

    main.replaceWith(nextMain);
    var nextSidebar = doc.querySelector(".sidebar");
    var sidebar = document.querySelector(".sidebar");
    if (nextSidebar && sidebar) sidebar.replaceWith(nextSidebar);

    document.title = doc.title;
    if (push) history.pushState({ magpie: true }, "", url);
    window.scrollTo(0, 0);
    enhance();
  }

  async function navigate(url, push) {
    try {
      var doc = await fetchDocument(url);
      swap(doc, url, push);
    } catch (error) {
      window.location.href = url;
    }
  }

  async function refreshCurrent() {
    try {
      var doc = await fetchDocument(window.location.href);
      swap(doc, window.location.href, false);
    } catch (error) {
      window.location.reload();
    }
  }

  // Navigation ------------------------------------------------------------

  document.addEventListener("click", function (event) {
    if (event.defaultPrevented || event.button !== 0) return;
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    var link = event.target.closest("a[href]");
    if (!link || !shouldHandle(link)) return;
    event.preventDefault();
    navigate(link.href, true);
  });

  window.addEventListener("popstate", function () {
    navigate(window.location.href, false);
  });

  // Select filters submit their GET form as soon as the choice changes. CSP
  // blocks inline handlers, so the listener lives here.
  document.addEventListener("change", function (event) {
    var select = event.target;
    if (!(select instanceof HTMLSelectElement)) return;
    if (!select.hasAttribute("data-auto-submit")) return;
    if (select.form) select.form.requestSubmit();
  });

  // GET forms (filters) can be swapped too. POST forms stay native because
  // they carry uploads and server redirects.
  document.addEventListener("submit", function (event) {
    var form = event.target;
    if (!(form instanceof HTMLFormElement)) return;
    if ((form.method || "get").toLowerCase() !== "get") return;
    if (form.hasAttribute("data-native")) return;
    event.preventDefault();
    var url = new URL(form.action || window.location.href, window.location.href);
    url.search = new URLSearchParams(new FormData(form)).toString();
    navigate(url.href, true);
  });

  // Searchable association list ------------------------------------------

  function enhanceFilters() {
    var inputs = document.querySelectorAll("[data-filter-select]");
    inputs.forEach(function (input) {
      if (input.dataset.ready === "1") return;
      input.dataset.ready = "1";
      var select = document.getElementById(input.getAttribute("data-filter-select"));
      if (!(select instanceof HTMLSelectElement)) return;
      if (!select.dataset.full || select.dataset.full === "") {
        select.dataset.full = JSON.stringify(
          Array.prototype.map.call(select.options, function (option) {
            return { value: option.value, text: option.text };
          })
        );
      }
      var template = JSON.parse(select.dataset.full);
      input.addEventListener("input", function () {
        var needle = input.value.trim().toLowerCase();
        var current = select.value;
        select.innerHTML = "";
        template.forEach(function (item) {
          if (needle && item.text.toLowerCase().indexOf(needle) === -1) return;
          var option = document.createElement("option");
          option.value = item.value;
          option.text = item.text;
          if (item.value === current) option.selected = true;
          select.appendChild(option);
        });
        if (!select.options.length) {
          var empty = document.createElement("option");
          empty.value = "new";
          empty.text = "New identity";
          select.appendChild(empty);
        }
      });
    });
  }

  // Live search -----------------------------------------------------------

  function stopPolling() {
    if (pollTimer) {
      clearTimeout(pollTimer);
      pollTimer = null;
    }
  }

  function enhanceLive() {
    stopPolling();
    var live = document.querySelector("[data-live-search]");
    if (!live) return;
    var id = live.getAttribute("data-live-search");
    if (!id) return;
    var started = Date.now();
    var note = live.querySelector("[data-live-note]");

    async function tick() {
      if (!document.body.contains(live)) return;
      if (Date.now() - started > 10 * 60 * 1000) {
        if (note) note.textContent = "Still running. Reload the page to see the latest results.";
        return;
      }
      try {
        var response = await fetch(
          "/api/searches/" + encodeURIComponent(id) + "/status",
          { credentials: "same-origin", cache: "no-store" }
        );
        if (!response.ok) throw new Error("HTTP " + response.status);
        var data = await response.json();
        if (data.running) {
          if (note) {
            note.textContent =
              "Running across every field. " + (data.result_count || 0) + " results so far.";
          }
          pollTimer = setTimeout(tick, 1600);
          return;
        }
        await refreshCurrent();
      } catch (error) {
        pollTimer = setTimeout(tick, 2600);
      }
    }

    pollTimer = setTimeout(tick, 600);
  }

  function enhance() {
    enhanceFilters();
    enhanceLive();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", enhance);
  } else {
    enhance();
  }
})();
