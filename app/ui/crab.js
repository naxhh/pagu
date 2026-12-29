// Each file in styles/ adds one entry: { id, name, html, animate? }.
// `html` is the drawing (200x170, facing right). CSS reads data-mood, data-walking and data-act.
// `animate(figure)` is for canvas styles: it returns a function called on every frame.
const styles = [];

const WALK_MS = 2400;

// 1 December to 1 January, both included.
function isChristmas(date) {
  return date.getMonth() === 11 || (date.getMonth() === 0 && date.getDate() === 1);
}

function createCrab(host) {
  let frame = null;
  let actStart = 0;
  let actTimer = 0;
  let walkTimer = 0;
  let lastTime = 0;
  // hide goes from 0 (out) to 1 (inside the shell).
  const pose = { mood: "idle", walking: false, hide: 0, hat: false, act: null, actSeconds: 0, look: [0, 0], lights: 0 };

  function tick(ms) {
    const seconds = Math.min((ms - lastTime) / 1000, 0.1);
    lastTime = ms;
    const step = seconds / 0.7;
    pose.hide = Math.min(1, Math.max(0, pose.hide + (pose.mood === "hiding" ? step : -step)));
    pose.hat = isChristmas(new Date());
    host.classList.toggle("christmas", pose.hat);
    pose.act = host.dataset.act;
    pose.facesLeft = host.classList.contains("faces-left");
    pose.actSeconds = Math.max(0, ms - actStart) / 1000;
    frame?.(ms / 1000, pose);
    requestAnimationFrame(tick);
  }
  requestAnimationFrame(tick);

  function stopWalking() {
    clearTimeout(walkTimer);
    pose.walking = false;
    delete host.dataset.walking;
  }

  function startAct(id) {
    clearTimeout(actTimer);
    delete host.dataset.act;
    void host.offsetWidth; // so that the same act starts again from the beginning
    host.dataset.act = id;
    actStart = performance.now();
    actTimer = setTimeout(stopAct, ACTS[id]);
  }

  function stopAct() {
    clearTimeout(actTimer);
    const wasAsleep = host.dataset.act === "nap";
    delete host.dataset.act;
    if (wasAsleep) startAct("wake");
  }

  // With more news than lights, they are all on.
  function showLights() {
    host.querySelectorAll(".led").forEach((led, i) => led.classList.toggle("lit", i < pose.lights));
  }

  // Where each light is on the window. Canvas styles say where they drew theirs.
  function lightSpots() {
    const canvas = host.querySelector("canvas");
    if (!canvas) {
      return [...host.querySelectorAll(".led")].map((led) => {
        const box = led.getBoundingClientRect();
        return [box.x + box.width / 2, box.y + box.height / 2];
      });
    }
    const box = canvas.getBoundingClientRect();
    const scale = box.width / canvas.width;
    const mirrored = new DOMMatrix(getComputedStyle(canvas.parentElement).transform).a < 0;
    return (canvas.lights ?? []).map(([x, y]) => [mirrored ? box.right - x * scale : box.left + x * scale, box.top + y * scale]);
  }

  return {
    stopAct,

    setLights(count) {
      pose.lights = count;
      showLights();
    },

    // The light under a point of the window, or -1. Lights are small, so near counts.
    lightAt(x, y) {
      if (pose.mood === "hiding") return -1;
      const far = lightSpots().map(([lightX, lightY]) => Math.hypot(x - lightX, y - lightY));
      const nearest = Math.min(...far);
      return nearest <= 7 ? far.indexOf(nearest) : -1;
    },

    // Does nothing if the crab is busy.
    play(id) {
      if (pose.mood === "idle" && !pose.walking) startAct(id);
    },

    // The eyes follow a point of the window, or look ahead without one.
    lookAt(x, y) {
      const box = host.getBoundingClientRect();
      const front = host.classList.contains("faces-left") ? -1 : 1;
      const dx = (x - (box.left + box.width / 2 + 39 * front)) * front;
      const dy = y - (box.top + 84);
      const reach = x === undefined ? 0 : Math.min(5, Math.hypot(dx, dy) / 8) / (Math.hypot(dx, dy) || 1);
      pose.look = reach ? [dx * reach, dy * reach] : [0, 0];
      host.style.setProperty("--look-x", `${pose.look[0]}px`);
      host.style.setProperty("--look-y", `${pose.look[1]}px`);
    },

    // For when the whole window moves: the legs go until the next mood.
    walkAway() {
      stopWalking();
      stopAct();
      pose.mood = host.dataset.mood = "idle";
      pose.walking = true;
      host.dataset.walking = "away";
      host.classList.remove("out");
    },

    setStyle(id) {
      const style = styles.find((style) => style.id === id);
      host.innerHTML = `<div class="figure">${style.html}</div>`;
      frame = style.animate?.(host.firstChild) ?? null;
      showLights();
    },

    // Resolves when the crab has arrived, or never if another mood comes first.
    setMood(mood) {
      stopWalking();
      stopAct();
      pose.mood = host.dataset.mood = mood;
      const goesOut = mood === "news";
      const goesHome = mood === "idle";
      const isOut = host.classList.contains("out");
      if (!(goesOut && !isOut) && !(goesHome && isOut)) return Promise.resolve();

      pose.walking = true;
      host.dataset.walking = goesOut ? "out" : "home";
      host.classList.toggle("out", goesOut);
      return new Promise((resolve) => {
        walkTimer = setTimeout(() => {
          stopWalking();
          resolve();
        }, WALK_MS);
      });
    },
  };
}
