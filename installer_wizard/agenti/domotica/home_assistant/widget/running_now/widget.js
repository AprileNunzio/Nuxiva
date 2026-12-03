(() => {
  const f = NuxivaFamily.list({ icon: "cpu" });
  NuxivaDesk.register("running_now", { headline: f.headline, render: f.render });
})();
