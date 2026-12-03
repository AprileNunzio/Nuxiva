(() => {
  const f = NuxivaFamily.list({ icon: "wave" });
  NuxivaDesk.register("vibration_detected", { headline: f.headline, render: f.render });
})();
