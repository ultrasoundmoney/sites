// Decorative only. Keep the static SVG until the first canvas frame is ready.
(() => {
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d");
  if (!ctx || !window.Path2D) return;

  const duration = 18000;
  const key = "ultra-sound-wave";
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");

  // A fragment bridges the index and docs origins without sharing cookies.
  // Leave ordinary heading anchors and all other links alone.
  function visit() {
    const incoming = location.hash.match(/^#wave=(strands|weave)-(\d{13})$/);
    let value;
    if (incoming) {
      value = incoming[0].slice(6);
      history.replaceState(history.state, "", location.pathname + location.search);
    }
    try {
      value ??= sessionStorage.getItem(key);
    } catch { /* Storage may be disabled. */ }
    if (!/^(strands|weave)-\d{13}$/.test(value) || Number(value.split("-")[1]) > Date.now()) {
      value = (Math.random() < 0.5 ? "strands-" : "weave-") + Date.now();
    }
    try {
      sessionStorage.setItem(key, value);
    } catch { /* Still render this page. */ }
    return value;
  }

  const identity = visit();
  const woven = identity.startsWith("weave-");
  const start = Number(identity.split("-")[1]);
  // Keep the canonical links clean for copying and opening in another tab.
  document.querySelector(".hm")?.addEventListener("click", event => {
    const link = event.target.closest("a");
    if (!link || event.defaultPrevented || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    if (link.origin === location.origin || !/^https:\/\/(relay|builder|ofa)-docs\.ultrasound\.money\/$/.test(link.href)) return;
    event.preventDefault();
    location.assign(link.href + "#wave=" + identity);
  });

  canvas.className = "wave";
  canvas.setAttribute("aria-hidden", "true");
  document.body.prepend(canvas);
  const mouse = { x: 0, y: 0, active: false };
  let w, h, count, samples, offsets, velocities;
  let moving = false, frame = 0, last = 0;

  // Smooth, repeatable noise keeps the swells in phase across document loads.
  function sample(i) {
    let x = Math.imul(i ^ 0x2a03bc, 0x45d9f3b);
    x = Math.imul(x ^ (x >>> 16), 0x45d9f3b);
    return (x ^ (x >>> 16)) / 2147483648;
  }

  function noise(x) {
    const k = Math.floor(x), f = x - k;
    return sample(k) + (sample(k + 1) - sample(k)) * f * f * (3 - 2 * f);
  }

  // Closed-form damped spring. Each strand parts around the pointer and
  // relaxes back to its undisturbed position when the pointer leaves.
  function bend(k, x, y, r, dt) {
    const dy = y - mouse.y, dx = x - mouse.x;
    const influence = mouse.active ? Math.exp(-0.5 * ((dx / 72) ** 2 + (dy / 42) ** 2)) : 0;
    const target = influence * (29 * Math.tanh(dy / 23) + 6 * r);
    const error = offsets[k] - target;
    const rate = (mouse.active ? 17 : 8) * (1 + 0.09 * r);
    const decay = Math.exp(-rate * dt);
    const slope = velocities[k] + rate * error;
    let shift = target + (error + slope * dt) * decay;
    let speed = (velocities[k] - rate * slope * dt) * decay;
    if (Math.abs(shift - target) < 0.018 && Math.abs(speed) < 0.2) {
      shift = target;
      speed = 0;
    } else {
      moving = true;
    }
    offsets[k] = shift;
    velocities[k] = speed;
    return y + shift;
  }

  function draw(dt) {
    const elapsed = Math.max(0, Date.now() - start);
    const progress = reduced.matches ? 1 : 1 - Math.max(0, 1 - elapsed / duration) ** 2.4;
    const phase = 0.9 * progress, age = 10 * progress;
    const cycles = (w < 760 ? 2.45 : 3.25) * 0.76;
    const scale = h * (w < 760 ? 0.65 : 1);
    const displace = moving || mouse.active;
    moving = false;
    ctx.clearRect(0, 0, w, h);
    const lines = Array.from({ length: count }, () => new Path2D());
    for (let j = 0; j <= samples; j++) {
      const u = j / samples, x = w * (0.28 + 0.72 * u);
      const a = 2 * Math.PI * (u * cycles - phase);
      const level = scale * (0.065 + 0.235 * u);
      const mid = h * (0.55 - 0.17 * u);
      const wave = noise(age * 0.29 - 3.85 * u + 17);
      const detail = noise(age * 0.64 - 6.1 * u + 51);
      const energy = 1 + 0.35 * (0.41 * wave + 0.15 * detail + 0.12 * noise(age * 0.14 - 1.6 * u));
      const breadth = 1 + 0.35 * (0.22 * wave + 0.22 * noise(age * 0.33 - 3.1 * u + 8));
      const amp = level * (0.75 + 0.17 * Math.sin(a * 0.5 - 0.8)) * energy;
      const width = level * (0.34 + 0.09 * Math.sin(a * 0.5)) * 1.69 * breadth;
      for (let i = 0; i < count; i++) {
        const r = 2 * i / (count - 1) - 1;
        const y = woven
          ? mid + 0.88 * amp * Math.sin(a + 0.83 * r)
            + level * breadth * (0.31 * r * Math.sin(0.5 * a + 0.6) + 0.14 * Math.sin(1.5 * a - 2.7 * r))
          : mid + amp * Math.sin(a)
            + width * (r * Math.cos(a + 0.46) + 0.22 * (1 - r * r) * Math.sin(2 * a + 0.5));
        lines[i].lineTo(x, displace ? bend(j * count + i, x, y, r, dt) : y);
      }
    }
    for (const line of lines) ctx.stroke(line);
    if (!reduced.matches && (moving || elapsed < duration)) wake();
  }

  function wake() {
    if (frame || document.hidden) return;
    frame = requestAnimationFrame(now => {
      frame = 0;
      draw(Math.min(0.1, Math.max(0, (now - last) / 1000)));
      last = now;
    });
  }

  function resize() {
    cancelAnimationFrame(frame);
    frame = 0;
    mouse.active = moving = false;
    w = canvas.clientWidth;
    h = canvas.clientHeight;
    if (!w || !h) return;
    count = w < 760 ? 10 : woven ? 23 : 17;
    samples = Math.ceil(w * 0.36);
    offsets = new Float32Array((samples + 1) * count);
    velocities = new Float32Array(offsets.length);
    const d = Math.min(devicePixelRatio, 2);
    canvas.width = Math.round(w * d);
    canvas.height = Math.round(h * d);
    ctx.scale(d, d);
    const ink = ctx.createLinearGradient(0, 0, w, 0);
    ink.addColorStop(0.28, "#ff708800");
    ink.addColorStop(0.47, "#ff7088");
    ink.addColorStop(0.68, "#ffac81");
    ink.addColorStop(0.91, "#9ee9aa");
    ink.addColorStop(1, "#83ebcb");
    ctx.strokeStyle = ink;
    ctx.lineWidth = 0.84;
    ctx.globalAlpha = woven ? 0.63 : 0.73;
    draw(0);
    document.body.classList.add("has-wave");
  }

  function leave() {
    if (!mouse.active) return;
    mouse.active = false;
    moving = true;
    wake();
  }

  window.addEventListener("pointermove", e => {
    if (reduced.matches || e.pointerType === "touch") return leave();
    const x = e.pageX, y = e.pageY;
    if (x < w * 0.26 || x > w || y < 0 || y > h) return leave();
    mouse.x = x;
    mouse.y = y;
    mouse.active = true;
    wake();
  }, { passive: true });
  document.documentElement.addEventListener("pointerleave", leave);
  window.addEventListener("blur", leave);
  window.addEventListener("scroll", leave, { passive: true });
  window.addEventListener("resize", resize);
  window.addEventListener("pageshow", e => { if (e.persisted) resize(); });
  document.addEventListener("visibilitychange", () => { if (!document.hidden) resize(); });
  reduced.addEventListener("change", resize);
  resize();
})();
