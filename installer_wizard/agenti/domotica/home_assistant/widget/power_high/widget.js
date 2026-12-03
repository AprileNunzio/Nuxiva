(() => {
  const f = NuxivaFamily.list({ icon: "bolt" });
  NuxivaDesk.register("power_high", { headline: f.headline, render: f.render });
})();
