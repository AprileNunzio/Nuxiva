(function () {
  function encode(buffer) {
    let text = "";
    for (const byte of new Uint8Array(buffer)) text += String.fromCharCode(byte);
    return window.btoa(text).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
  }

  function decode(text) {
    const padded = text.replace(/-/g, "+").replace(/_/g, "/").padEnd(Math.ceil(text.length / 4) * 4, "=");
    return Uint8Array.from(window.atob(padded), (c) => c.charCodeAt(0)).buffer;
  }

  async function call(path, headers, body) {
    const response = await fetch("/api/webauthn/" + path, {
      method: "POST",
      headers: Object.assign({ "Content-Type": "application/json" }, headers),
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const payload = await response.json().catch(() => ({}));
    if (!response.ok) {
      const error = new Error(payload.error || "http");
      error.status = response.status;
      throw error;
    }
    return payload;
  }

  function descriptors(list) {
    return (list || []).map((item) => Object.assign({}, item, { id: decode(item.id) }));
  }

  async function status() {
    const response = await fetch("/api/webauthn/status");
    if (!response.ok) throw new Error("http");
    return response.json();
  }

  async function ceremony(beginPath, finishPath, headers, beginBody) {
    const begin = await call(beginPath, headers, beginBody);
    const options = begin.publicKey;
    options.challenge = decode(options.challenge);
    options.user.id = decode(options.user.id);
    options.excludeCredentials = descriptors(options.excludeCredentials);
    const credential = await navigator.credentials.create({ publicKey: options });
    return call(finishPath, headers, {
      id: encode(credential.rawId),
      clientDataJSON: encode(credential.response.clientDataJSON),
      attestationObject: encode(credential.response.attestationObject),
    });
  }

  const register = (headers) => ceremony("register/begin", "register/finish", headers);
  const bootstrap = (name) => ceremony("bootstrap/begin", "bootstrap/finish", {}, { name });
  const inviteCheck = (token) => call("invite/check", { "X-Invite": token });

  async function assertion(beginPath, finishPath, headers) {
    const begin = await call(beginPath, headers);
    const options = begin.publicKey;
    options.challenge = decode(options.challenge);
    options.allowCredentials = descriptors(options.allowCredentials);
    const credential = await navigator.credentials.get({ publicKey: options });
    return call(finishPath, headers, {
      id: encode(credential.rawId),
      clientDataJSON: encode(credential.response.clientDataJSON),
      authenticatorData: encode(credential.response.authenticatorData),
      signature: encode(credential.response.signature),
    });
  }

  const login = () => assertion("login/begin", "login/finish", {});
  const reauth = (session) => assertion("reauth/begin", "reauth/finish", { "X-Session": session });

  window.SolarWebAuthn = {
    supported: Boolean(window.PublicKeyCredential && navigator.credentials),
    status,
    register,
    bootstrap,
    inviteCheck,
    login,
    reauth,
  };
})();
