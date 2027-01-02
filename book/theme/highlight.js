// In place of mdBook's highlight.js, which some packaged builds ship broken. It colors what the
// website colors, keywords, strings and comments, in Rust, TOML and shell blocks.
"use strict";

var hljs = (() => {
  const string = String.raw`"(?:\\.|[^"\\])*"`;
  const rules = (comment, strings, keyword) =>
    new RegExp(`(?<comment>${comment})|(?<string>${strings})|(?<keyword>${keyword})`, "gm");
  const keywords = "as|async|await|break|const|continue|crate|dyn|else|enum|extern|false|fn|for|if|impl|in|let|"
    + "loop|match|mod|move|mut|pub|ref|return|self|Self|static|struct|super|trait|true|type|unsafe|use|where|while";
  const languages = {
    // a char needs its closing quote, which a lifetime does not have
    rust: rules(String.raw`\/\/.*|\/\*[\s\S]*?\*\/`, String.raw`${string}|'(?:\\.|[^'\\\n])'`,
      String.raw`\b(?:${keywords})\b`),
    toml: rules("#.*", `${string}|'[^'\\n]*'`, String.raw`^\[[^\]\n]*\]`),
    sh: rules(String.raw`(?<![^\s])#.*`, `${string}|'[^']*'`, "(?!)"),
  };

  // one text node at a time, so what mdBook wraps the hidden lines in stays
  const color = (node, rule) => {
    const text = node.textContent;
    const out = document.createDocumentFragment();
    let from = 0;
    for (const found of text.matchAll(rule)) {
      const kind = Object.keys(found.groups).find((name) => found.groups[name] !== undefined);
      const span = document.createElement("span");
      span.className = "hljs-" + kind;
      span.textContent = found[0];
      out.append(text.slice(from, found.index), span);
      from = found.index + found[0].length;
    }
    out.append(text.slice(from));
    node.replaceWith(out);
  };

  const highlightBlock = (block) => {
    block.classList.add("hljs");
    const language = /language-(\w+)/.exec(block.className)?.[1];
    const rule = languages[language === "bash" ? "sh" : language];
    // mdBook's own script and `yoru.js` can both ask
    if (!rule || block.dataset.colored) return;
    block.dataset.colored = "yes";
    const walker = document.createTreeWalker(block, NodeFilter.SHOW_TEXT);
    const nodes = [];
    while (walker.nextNode()) nodes.push(walker.currentNode);
    for (const node of nodes) color(node, rule);
  };

  return { configure() {}, highlightBlock, highlightElement: highlightBlock };
})();
