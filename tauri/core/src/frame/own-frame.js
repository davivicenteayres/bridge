(() => {
  const mark = () => {
    const root = document.documentElement;
    if (root === null) return false;
    root.dataset.frame = "own";
    return true;
  };
  if (!mark()) document.addEventListener("readystatechange", mark, { once: true });
})();
