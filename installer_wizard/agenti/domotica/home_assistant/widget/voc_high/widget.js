(() => {
  const f = NuxivaFamily.list({ icon: "drop" });
  NuxivaDesk.register("voc_high", { headline: f.headline, render: f.render });
})();
