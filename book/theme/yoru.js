// A small replacement for mdBook's book.js, which the distro build of mdBook leaves out:
// syntax highlighting and the left and right arrow keys between chapters.
"use strict";

hljs.configure({ tabReplace: "    ", languages: [] });
document.querySelectorAll("pre code").forEach((block) => hljs.highlightBlock(block));

document.addEventListener("keydown", (e) => {
  if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
  const target = e.target;
  if (target && (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName))) return;
  const go = (selector) => {
    const link = document.querySelector(selector);
    if (link) window.location.href = link.href;
  };
  if (e.key === "ArrowRight") go("a.nav-chapters.next");
  else if (e.key === "ArrowLeft") go("a.nav-chapters.previous");
});

// The website's header: its logo, its links and its theme switch. The site is a folder above.
(() => {
  const root = typeof path_to_root === "string" ? path_to_root : "";
  const site = root + "../";
  const title = document.querySelector(".menu-title");
  const right = document.querySelector(".right-buttons");
  if (!title || !right) return;

  const link = (href, text) => {
    const a = document.createElement("a");
    a.href = href;
    a.textContent = text;
    return a;
  };

  const brand = link(site, "");
  brand.className = "brand";
  const logo = document.createElement("img");
  logo.src = root + "favicon.svg";
  logo.alt = "";
  brand.append(logo, "Yoru");
  title.replaceChildren(brand);

  const links = document.createElement("nav");
  links.className = "site-links";
  links.append(
    link(root + "getting-started.html", "Getting started"),
    link(root + "examples.html", "Examples"),
  );

  const themes = document.createElement("div");
  themes.className = "themes";
  themes.setAttribute("role", "group");
  themes.setAttribute("aria-label", "Theme");
  const show = (theme) => {
    document.documentElement.dataset.theme = theme;
    for (const button of themes.children) {
      button.setAttribute("aria-pressed", String(button.dataset.choice === theme));
    }
  };
  for (const [choice, name] of [["light", "Light"], ["dark", "Dark"]]) {
    const button = document.createElement("button");
    button.type = "button";
    button.dataset.choice = choice;
    button.textContent = name;
    button.addEventListener("click", () => {
      // the same key as the website's, so the choice holds on both
      try { localStorage.setItem("theme", choice); } catch { /* blocked */ }
      show(choice);
    });
    themes.append(button);
  }
  right.prepend(links, themes);
  show(document.documentElement.dataset.theme);
})();

// mdBook keeps the sidebar's scroll only for its own links, and centers the open page after any
// other, such as the arrows. Here it stays where it was, and moves only if that page is out of sight.
(() => {
  const box = document.querySelector("mdbook-sidebar-scrollbox");
  if (!box) return;
  const key = "yoru-sidebar-scroll";
  addEventListener("pagehide", () => {
    try { sessionStorage.setItem(key, box.scrollTop); } catch { /* blocked */ }
  });
  let saved = null;
  try { saved = sessionStorage.getItem(key); } catch { /* blocked */ }
  if (saved !== null) box.scrollTop = Number(saved);
  box.querySelector("a.active")?.scrollIntoView({ block: "nearest" });
})();
