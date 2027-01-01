// Makes the widgets on the page work, like the ones in Yoru do.
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];

// the counter, as in the example
let clicks = 0;
$("#counter").addEventListener("click", () => {
  clicks++;
  $("#counter-text").textContent = `clicked ${clicks} times`;
});

// slider drives the progress bar and its own fill
const slider = $("#slider"), fill = $("#fill"), percent = $("#percent");
const move = () => {
  slider.style.setProperty("--v", slider.value + "%");
  fill.style.width = slider.value + "%";
  percent.textContent = slider.value + "%";
};
slider.addEventListener("input", move);
move();

// text input
const name = $("#name"), hello = $("#hello");
name.addEventListener("input", () => { hello.textContent = name.value ? `hello, ${name.value}` : "type something"; });

// toggle
const toggle = $("#toggle"), toggleText = $("#toggle-text");
toggle.addEventListener("click", () => {
  const on = toggle.getAttribute("aria-checked") !== "true";
  toggle.setAttribute("aria-checked", on);
  toggleText.textContent = on ? "on" : "off";
});

// checkbox
const check = $("#check"), checkText = $("#check-text");
check.addEventListener("change", () => { checkText.textContent = check.checked ? "checked" : "unchecked"; });

// dropdown
const dropdown = $(".dropdown"), picked = $("#picked");
$("button", dropdown).addEventListener("click", (e) => { e.stopPropagation(); dropdown.classList.toggle("open"); });
$$("li", dropdown).forEach((li) => li.addEventListener("click", () => {
  $$("li", dropdown).forEach((o) => o.classList.remove("selected"));
  li.classList.add("selected");
  picked.textContent = li.textContent;
  dropdown.classList.remove("open");
}));
document.addEventListener("click", () => dropdown.classList.remove("open"));
document.addEventListener("keydown", (e) => { if (e.key === "Escape") dropdown.classList.remove("open"); });

// tabs
const tabs = $$("#tabs .tab"), pages = $$("[data-page]");
tabs.forEach((tab, i) => tab.addEventListener("click", () => {
  tabs.forEach((t) => t.classList.toggle("active", t === tab));
  pages.forEach((p) => (p.hidden = Number(p.dataset.page) !== i));
}));

// light or dark, remembered by look.js
const themeButtons = $$("[data-theme-choice]");
const theme = (choice) => {
  document.documentElement.dataset.theme = choice;
  themeButtons.forEach((b) => b.setAttribute("aria-pressed", b.dataset.themeChoice === choice));
};
themeButtons.forEach((b) => b.addEventListener("click", () => {
  look.set("theme", b.dataset.themeChoice);
  theme(b.dataset.themeChoice);
}));
theme(document.documentElement.dataset.theme);

// the demo next to the example: plays by itself until the visitor takes over
const demo = $(".stage"), button = $("#demo-button"), status = $("#demo-status");
const pointer = $("#pointer"), caption = $("#caption");
let count = 0, timer, lit;
// lights the lines of the example that are running: setup, click or run
const light = (part, ms) => {
  clearTimeout(lit);
  $$(".ran").forEach((line) => line.classList.toggle("lit", line.dataset.fires === part));
  if (ms) lit = setTimeout(() => light("run"), ms);
};
const write = () => { status.textContent = count ? `clicked ${count} times` : "idle"; };
const click = () => {
  count++;
  write();
  light("click", 900);
  caption.textContent = "on_click runs: it counts, then changes the text by its id. setup does not run again.";
};
// [what happens, how long it stays]
const press = () => button.classList.add("pressed");
const release = () => { button.classList.remove("pressed"); click(); };
const steps = [
  [() => { count = 0; write(); button.classList.remove("over"); pointer.classList.remove("over"); light("setup", 1400);
    caption.textContent = "setup runs once and builds the text and the button. Try it."; }, 1600],
  [() => { button.classList.add("over"); pointer.classList.add("over"); light("run");
    caption.textContent = "app.run waits for input. Hovering runs none of your code."; }, 1400],
  [press, 250], [release, 1600], [press, 250], [release, 2200],
];
let step = 0;
const play = () => {
  const [act, wait] = steps[step];
  act();
  step = (step + 1) % steps.length;
  timer = setTimeout(play, wait);
};
let mine = false;
const takeOver = () => {
  if (mine) return;
  mine = true;
  clearTimeout(timer);
  steps[0][0]();
  button.classList.remove("pressed");
  demo.classList.add("mine");
};
demo.addEventListener("pointerenter", takeOver);
button.addEventListener("focus", takeOver);
button.addEventListener("click", () => { takeOver(); click(); });
steps[0][0]();
if (!matchMedia("(prefers-reduced-motion: reduce)").matches) play();
