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
