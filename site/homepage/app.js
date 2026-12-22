// 霜月工坊官网交互与动效。使用普通延迟脚本，支持直接打开本地 HTML。
"use strict";
window.__frostReady = true;

const root = document.documentElement;
const motion = root.classList.contains("motion");
const lite = root.classList.contains("lite");
const PAGED = matchMedia("(min-width: 960px) and (min-height: 600px)").matches;
const $ = (s, ctx = document) => ctx.querySelector(s);
const $$ = (s, ctx = document) => Array.from(ctx.querySelectorAll(s));

// 1. 飘落霜晶与星尘（固定种子，位置柔和）
function initFrostSky() {
  const sky = $("#frost-sky");
  if (!sky || !motion || lite) return;
  let seed = 20261215;
  const rand = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
  const frag = document.createDocumentFragment();
  const CRYSTAL = "M0 -9L2.2 -2.2L9 0L2.2 2.2L0 9L-2.2 2.2L-9 0L-2.2 -2.2Z";
  for (let i = 0; i < 16; i++) {
    const depth = rand();
    const el = document.createElement("i");
    el.className = "frost-fall";
    el.style.left = `${Math.round(rand() * 100)}%`;
    el.style.setProperty("--fall", `${Math.round(24 - depth * 10 + rand() * 6)}s`);
    el.style.setProperty("--delay", `${-Math.round(rand() * 200) / 10}s`);
    el.style.setProperty("--drift", `${Math.round(30 + rand() * 90)}px`);
    const size = Math.round(7 + depth * 9);
    const deep = rand() < 0.35 ? " deep" : "";
    const sway = Math.round(30 + rand() * 30) / 10;
    const alpha = Math.round((0.28 + depth * 0.48) * 100) / 100;
    el.innerHTML = `<svg class="frost-crystal${deep}" viewBox="-10 -10 20 20" width="${size}" height="${size}" style="--sway:${sway}s;opacity:${alpha}"><path d="${CRYSTAL}"/></svg>`;
    frag.appendChild(el);
  }
  sky.appendChild(frag);
}

// 2. 首屏星光粒子画布 + 暂停/播放按钮 + 轻量鼠标视差
function initHeroAmbient() {
  const hero = $("#home");
  const canvas = $("#hero-canvas");
  const toggle = $("#hero-motion-toggle");
  if (!hero || !canvas || !motion || lite) {
    if (toggle) toggle.hidden = true;
    return;
  }
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  let paused = false;
  let rafId = 0;
  let w = 0, h = 0;
  const stars = Array.from({ length: 42 }, (_, i) => ({
    x: ((i * 73) % 100) / 100,
    y: ((i * 41) % 85) / 100,
    r: 0.9 + (i % 4) * 0.45,
    phase: i * 0.7,
    speed: 0.008 + (i % 5) * 0.004,
  }));

  function resize() {
    const rect = hero.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    w = rect.width;
    h = rect.height;
    canvas.width = Math.max(1, Math.round(w * dpr));
    canvas.height = Math.max(1, Math.round(h * dpr));
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }
  resize();
  addEventListener("resize", resize);

  let t = 0;
  function frame() {
    if (!paused) {
      t += 1;
      ctx.clearRect(0, 0, w, h);
      for (const s of stars) {
        const a = 0.16 + 0.55 * (0.5 + 0.5 * Math.sin(t * s.speed + s.phase));
        const px = s.x * w;
        const py = s.y * h;
        ctx.fillStyle = `rgba(154, 216, 240, ${a.toFixed(3)})`;
        ctx.beginPath();
        ctx.arc(px, py, s.r, 0, Math.PI * 2);
        ctx.fill();
      }
    }
    rafId = requestAnimationFrame(frame);
  }
  hero.classList.add("art-live");
  rafId = requestAnimationFrame(frame);

  toggle?.addEventListener("click", () => {
    paused = !paused;
    toggle.dataset.action = paused ? "play" : "pause";
    toggle.setAttribute("aria-label", paused ? "继续背景动画" : "暂停背景动画");
    const sky = $("#frost-sky");
    if (sky) sky.style.display = paused ? "none" : "";
  });

  // 桌面轻量视差
  const artMove = $("#hero-art-move");
  if (artMove && matchMedia("(hover: hover) and (min-width: 1100px)").matches) {
    hero.addEventListener("pointermove", (e) => {
      if (paused) return;
      const nx = (e.clientX / innerWidth - 0.5) * -14;
      const ny = (e.clientY / innerHeight - 0.5) * -10;
      artMove.style.transform = `translate3d(${nx.toFixed(1)}px, ${ny.toFixed(1)}px, 0)`;
    });
  }
}

// 3. 五槽位圣遗物寻优星环与伤害乘区循环演示
function initOptimizerShowcase() {
  const nodes = $$("#opt-slots .slot-node");
  const combosEl = $("#opt-combos");
  const gainEl = $("#opt-gain");
  const statusEl = $("#opt-status");
  const bdItems = $$("#opt-bd-list li");
  if (!nodes.length || !combosEl) return;

  const frames = [
    { combos: "2,410", gain: "期望 168,240 · +1.5%", status: "锁定生之花", bars: [72, 64, 74, 58, 55], vals: ["24,820", "×2.310", "×2.512", "×1.540", "×0.548"] },
    { combos: "5,180", gain: "期望 173,910 · +4.9%", status: "锁定死之羽", bars: [75, 65, 79, 59, 55], vals: ["25,460", "×2.340", "×2.648", "×1.560", "×0.548"] },
    { combos: "8,640", gain: "期望 178,450 · +7.7%", status: "锁定充能沙", bars: [76, 66, 82, 60, 55], vals: ["25,890", "×2.398", "×2.730", "×1.585", "×0.548"] },
    { combos: "10,920", gain: "期望 181,880 · +9.8%", status: "锁定生命杯", bars: [77, 68, 84, 61, 55], vals: ["26,210", "×2.442", "×2.785", "×1.605", "×0.548"] },
    { combos: "12,480", gain: "期望 184,620 · +11.4%", status: "五件最优解 ✓", bars: [78, 68, 86, 62, 55], vals: ["26,480", "×2.466", "×2.823", "×1.620", "×0.548"] },
  ];

  function applyFrame(step) {
    const f = frames[step];
    combosEl.textContent = f.combos;
    if (gainEl) gainEl.textContent = f.gain;
    if (statusEl) statusEl.textContent = f.status;
    nodes.forEach((n, i) => n.classList.toggle("is-locked", i <= step));
    bdItems.forEach((li, i) => {
      li.classList.toggle("is-now", i === step);
      const code = li.querySelector("code");
      const bar = li.querySelector(".bd-track i");
      if (code) code.textContent = f.vals[i];
      if (bar) bar.style.width = `${f.bars[i]}%`;
    });
  }

  if (!motion || lite) {
    applyFrame(4);
    return;
  }

  let idx = 0;
  applyFrame(0);
  setInterval(() => {
    idx = (idx + 1) % frames.length;
    applyFrame(idx);
  }, 1500);
}

// 4. 滚动显现（[data-reveal] / [data-stagger]）
function initReveal() {
  const reveals = $$("[data-reveal]");
  const staggers = $$("[data-stagger]");
  if (!motion) return;

  const showEl = (el, delay = 0) => {
    if (el.dataset.shown) return;
    el.dataset.shown = "1";
    el.animate(
      [{ opacity: 0, transform: "translateY(22px)" }, { opacity: 1, transform: "none" }],
      { duration: 640, delay, easing: "cubic-bezier(.22,1,.36,1)", fill: "forwards" }
    );
    el.style.opacity = "1";
  };

  const io = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      if (e.target.hasAttribute("data-stagger")) {
        Array.from(e.target.children).forEach((child, idx) => showEl(child, idx * 80));
      } else {
        showEl(e.target, 0);
      }
      io.unobserve(e.target);
    }
  }, { threshold: 0.14 });

  reveals.forEach((el) => io.observe(el));
  staggers.forEach((el) => io.observe(el));
}

// 5. 核心功能舞台切换（桌面端 3 屏切换右侧窗口）
function initFeatureStage() {
  const captions = $$(".caption[data-step]");
  const scenes = $$("#stage .scene");
  const railIcons = $$("#stage .app-ico");
  const railBar = $("#app-ico-bar");
  const crumb = $("#stage-crumb");
  const titles = ["单人自动配装", "四人联合优化 · 动作轴", "圣遗物仓库与 kuutar_dsl"];
  const railMap = [0, 1, 2];

  function setStep(idx) {
    captions.forEach((c, i) => c.classList.toggle("is-active", i === idx));
    scenes.forEach((s, i) => s.classList.toggle("is-active", i === idx));
    railIcons.forEach((ic, i) => ic.classList.toggle("on", i === railMap[idx]));
    if (railBar) railBar.style.transform = `translateY(${railMap[idx] * 36}px)`;
    if (crumb && titles[idx]) crumb.textContent = titles[idx];
  }

  const io = new IntersectionObserver((entries) => {
    for (const e of entries) {
      if (e.isIntersecting) {
        const idx = Number(e.target.dataset.step || 0);
        setStep(idx);
      }
    }
  }, { rootMargin: "-35% 0px -35% 0px", threshold: 0.01 });

  captions.forEach((c) => io.observe(c));
  return setStep;
}

// 6. 顶栏状态与锚点高亮
function initNav() {
  const nav = $("#site-nav");
  const links = $$(".nav-links a[data-nav]");
  const sections = $$("section[data-section]");

  function update() {
    nav?.classList.toggle("is-scrolled", scrollY > 24);
    const line = scrollY + innerHeight * 0.42;
    let cur = "home";
    for (const sec of sections) {
      const top = sec.getBoundingClientRect().top + scrollY;
      if (top <= line) cur = sec.dataset.section || cur;
    }
    links.forEach((a) => {
      if (a.dataset.nav === cur) a.setAttribute("aria-current", "true");
      else a.removeAttribute("aria-current");
    });
  }
  addEventListener("scroll", update, { passive: true });
  update();
}

// 7. 桌面端整屏滚轮翻页 + 右侧 page-dots（纯柔和月华平滑滚动，无刀光斩击）
function initPaging() {
  const pages = $$("[data-page]");
  const dots = $$("#page-dots button");
  if (!PAGED || pages.length < 2) return;

  let busy = false;
  let lastWheel = 0;
  let waitQuiet = false;
  let acc = 0;

  const maxY = () => document.documentElement.scrollHeight - innerHeight;
  const tops = () => pages.map((p) => Math.min(Math.round(p.getBoundingClientRect().top + scrollY), maxY()));
  const currentIdx = () => {
    const line = scrollY + innerHeight * 0.4;
    let idx = 0;
    tops().forEach((t, i) => { if (t <= line) idx = i; });
    return idx;
  };

  function syncDots() {
    const idx = currentIdx();
    dots.forEach((b, i) => {
      b.classList.toggle("is-active", i === idx);
      if (i === idx) b.setAttribute("aria-current", "true");
      else b.removeAttribute("aria-current");
    });
  }
  addEventListener("scroll", syncDots, { passive: true });

  function goToY(targetY, instant = false) {
    if (!motion || instant || Math.abs(targetY - scrollY) < 2) {
      scrollTo({ top: targetY, behavior: "instant" });
      syncDots();
      return;
    }
    busy = true;
    const finish = () => { busy = false; waitQuiet = true; syncDots(); };
    const startY = scrollY;
    const delta = targetY - startY;
    const dur = 720;
    const t0 = performance.now();
    const ease = (x) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);
    function step(now) {
      const p = Math.min(1, (now - t0) / dur);
      scrollTo({ top: startY + delta * ease(p), behavior: "instant" });
      if (p < 1) requestAnimationFrame(step);
      else finish();
    }
    requestAnimationFrame(step);
  }

  dots.forEach((btn) => {
    btn.addEventListener("click", () => {
      const i = Number(btn.dataset.go || 0);
      const t = tops()[i];
      if (t !== undefined) goToY(t);
    });
  });

  // 顶部导航和页内锚点平滑切屏
  $$('a[href^="#"]').forEach((a) => {
    a.addEventListener("click", (e) => {
      const id = a.getAttribute("href")?.slice(1);
      if (!id) return;
      const el = document.getElementById(id);
      if (!el) return;
      e.preventDefault();
      const idx = pages.indexOf(el);
      const y = idx >= 0 ? tops()[idx] : Math.min(Math.round(el.getBoundingClientRect().top + scrollY), maxY());
      goToY(y);
    });
  });

  addEventListener("wheel", (e) => {
    if (e.ctrlKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
    e.preventDefault();
    const now = performance.now();
    const quiet = now - lastWheel > 220;
    lastWheel = now;
    if (busy || (waitQuiet && !quiet)) return;
    waitQuiet = false;
    acc = quiet ? e.deltaY : acc + e.deltaY;
    if (Math.abs(acc) < 40) return;
    const dir = acc > 0 ? 1 : -1;
    acc = 0;
    const list = [...tops(), maxY()];
    const y = dir > 0
      ? list.find((t) => t > scrollY + 4)
      : [...list].reverse().find((t) => t < scrollY - 4);
    if (y !== undefined) goToY(y);
    else waitQuiet = true;
  }, { passive: false });

  addEventListener("keydown", (e) => {
    if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return;
    const tag = document.activeElement?.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SUMMARY") return;
    const dir = ["PageDown", "ArrowDown"].includes(e.key) ? 1 : ["PageUp", "ArrowUp"].includes(e.key) ? -1 : 0;
    if (!dir) return;
    e.preventDefault();
    if (busy) return;
    const list = [...tops(), maxY()];
    const y = dir > 0
      ? list.find((t) => t > scrollY + 4)
      : [...list].reverse().find((t) => t < scrollY - 4);
    if (y !== undefined) goToY(y);
  });

  syncDots();
}

// 8. QQ 群号一键复制
function initCopyQq() {
  const btn = $("#copy-qq-btn");
  if (!btn) return;
  let timer = 0;
  btn.addEventListener("click", async () => {
    const qq = btn.dataset.qq || "";
    try {
      await navigator.clipboard.writeText(qq);
      btn.textContent = "已复制群号";
    } catch {
      btn.textContent = qq;
    }
    clearTimeout(timer);
    timer = setTimeout(() => { btn.textContent = "复制群号"; }, 1800);
  });
}

initFrostSky();
initHeroAmbient();
initOptimizerShowcase();
initReveal();
initFeatureStage();
initNav();
initPaging();
initCopyQq();
