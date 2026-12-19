(() => {
  const themes = __THEMES__;
  const dark = window.matchMedia("(prefers-color-scheme: dark)");
  const apply = () => {
    const root = document.documentElement;
    if (root === null) return false;
    if (themes.scale === 1) root.style.removeProperty("--text-scale");
    else root.style.setProperty("--text-scale", String(themes.scale));
    if (themes.motion === "reduzido") root.dataset.motion = "reduzido";
    else delete root.dataset.motion;
    const now = dark.matches ? themes.dark : themes.light;
    for (const name of Array.from(root.style)) {
      if (name.startsWith("--theme-")) root.style.removeProperty(name);
    }
    if (now === null) {
      delete root.dataset.theme;
      return true;
    }
    for (const [name, value] of Object.entries(now.colors)) root.style.setProperty(name, value);
    root.dataset.theme = now.id;
    return true;
  };
  if (!apply()) document.addEventListener("readystatechange", apply, { once: true });
  dark.addEventListener("change", apply);
})();
