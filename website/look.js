// Runs before the page is drawn: applies the theme the visitor chose, or the system's. It stays in
// this browser.
const look = {
  get(key) {
    try { return localStorage.getItem(key); } catch { return null; }
  },
  set(key, value) {
    try { localStorage.setItem(key, value); } catch { /* blocked, so it lasts until the page closes */ }
  },
};
{
  const root = document.documentElement;
  const theme = look.get("theme") ?? (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark");
  root.dataset.theme = theme;
}
