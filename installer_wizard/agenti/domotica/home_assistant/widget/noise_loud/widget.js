(() => {
  const f = NuxivaFamily.list({ icon: "wave" });
  NuxivaDesk.register("noise_loud", { headline: f.headline, render: f.render });
})();
