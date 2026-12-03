(() => {
  const f = NuxivaFamily.list({ icon: "cloud" });
  NuxivaDesk.register("no2_high", { headline: f.headline, render: f.render });
})();
