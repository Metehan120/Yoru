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
