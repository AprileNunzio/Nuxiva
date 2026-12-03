(() => {
  const f = NuxivaFamily.list({ icon: "cloud" });
  NuxivaDesk.register("ozone_high", { headline: f.headline, render: f.render });
})();
