(() => {
  const f = NuxivaFamily.list({ icon: "bolt" });
  NuxivaDesk.register("current_high", { headline: f.headline, render: f.render });
})();
