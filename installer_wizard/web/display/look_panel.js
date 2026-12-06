(() => {
  const button = document.getElementById("btn-look");
  const panel = document.getElementById("look-panel");
  if (!button || !panel) return;
  const isOpen = () => panel.classList.contains("show");
  const setOpen = (on) => {
    panel.classList.toggle("show", on);
    button.setAttribute("aria-expanded", String(on));
    if (on && window.NuxivaDisplay && window.NuxivaDisplay.closeAudioPanel) window.NuxivaDisplay.closeAudioPanel();
  };
  button.addEventListener("click", () => setOpen(!isOpen()));
  document.addEventListener("pointerdown", (e) => {
    if (isOpen() && !panel.contains(e.target) && !button.contains(e.target)) setOpen(false);
  }, { capture: true, passive: true });
  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape" || !isOpen()) return;
    setOpen(false);
    button.focus({ preventScroll: true });
  });
  document.getElementById("btn-vol")?.addEventListener("click", () => { if (isOpen()) setOpen(false); });
})();
