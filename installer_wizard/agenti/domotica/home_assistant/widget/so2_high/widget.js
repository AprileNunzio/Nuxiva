(() => {
  const f = NuxivaFamily.list({ icon: "cloud" });
  NuxivaDesk.register("so2_high", { headline: f.headline, render: f.render });
})();
