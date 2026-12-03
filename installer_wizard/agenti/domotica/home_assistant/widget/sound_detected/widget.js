(() => {
  const f = NuxivaFamily.list({ icon: "mic" });
  NuxivaDesk.register("sound_detected", { headline: f.headline, render: f.render });
})();
