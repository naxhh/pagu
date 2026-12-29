// 16-bit sprites on a 48x44 grid, shown at 5x and animated at 8 frames per second.
// The crab uses 40x34 of it. The rest is room above and in front of it for what it does when idle.
{
  const COLORS = {
    o: "#2a1a2e", // outline
    r: "#e2583e", h: "#ff8f66", d: "#a8323a", // crab: base, light, dark
    s: "#4c5b7a", S: "#7388a8", D: "#1d2238", // shell: base, light, dark
    w: "#ffffff", p: "#f3dfb8", P: "#c79f6a", // eyes, paper
    g: "#6dea7a", y: "#ffd24a", R: "#ff3b3b", k: "#3a4460", // lights
    b: "#7fd6ff", c: "#c4202f", x: "#0b0812", // sweat, hat, doorway
  };
  const BODY = [
    "....ooooooo....",
    "..oohhhhhhhoo..",
    ".ohhhrrrrrrrro.",
    "ohhrrrrrrrrrrro",
    "orrrrrrrrrrrrdo",
    "orrrrrrrrrrrddo",
    ".odrrrrrrrrddo.",
    "..ooddddddddo..",
    "....oooooooo...",
  ];
  const CLAW = [
    ".oo...oo.",
    "ohro.orro",
    "ohrooorro",
    "ohrrorrdo",
    "ohrrrrrdo",
    ".orrrrdo.",
    "..ooddo..",
    "....oo...",
  ];
  const SHUT_CLAW = [
    "..oo.oo..",
    ".ohrorro.",
    ".ohrorro.",
    "ohrrorrdo",
    "ohrrrrrdo",
    ".orrrrdo.",
    "..ooddo..",
    "....oo...",
  ];
  const LETTER = [
    "ooooooooo",
    "oPpppppPo",
    "opPpppPpo",
    "oppPpPppo",
    "opppPpppo",
    "ooooooooo",
  ];
  const EYE = [".oooo.", "owwwwo", "owwwwo", "owwwwo", "owwwwo", ".oooo."];

  const BINOCULARS = [
    ".......oooooo..",
    ".ooooooSSSSSbo.",
    "okkkkkkkkkkkbo.",
    ".ooooooSSSSSSbo",
    "oSSSSSSkkkkkkbo",
    "okkkkkkkkkkkkbo",
    ".oooooooooooooo",
    ".......ooooooo.",
  ];
  const HAT = [
    "....oooooo......",
    "...oRcccccooo...",
    "..oRcccccccowwo.",
    ".oRcccccoccowwo.",
    ".owwwwwwwwo.oo..",
    "owwwwwwwwwwo....",
    ".oooooooooo.....",
  ];

  const COOKIE = [".ooo.", "oPPPo", "oPoPo", "oPPPo", ".ooo."];
  const BITTEN_COOKIE = [".oo..", "oPo..", "oPPo.", "oPPPo", ".ooo."];
  const MUG = ["oooooo..", "owwwwooo", "obbbbo.o", "owwwwooo", "owwwwo..", ".oooo..."];
  const NOTE = ["..oooo", "..owwo", "..owoo", ".oowo.", "owwwo.", "owwwo.", ".ooo.."];
  const BIG_Z = ["ooooooo", "owwwwwo", "oooowoo", "..owoo.", "oowoooo", "owwwwwo", "ooooooo"];
  const SMALL_Z = ["oooooo", "owwwwo", "ooowoo", "oowooo", "owwwwo", "oooooo"];
  const BUBBLE = [".bbb.", "bww.b", "bw..b", "b...b", ".bbb."];
  const SMALL_BUBBLE = [".bb.", "bw.b", "b..b", ".bb."];
  const POP = ["b..b..b", ".......", ".......", "b.....b", ".......", ".......", "b..b..b"];
  const FLAKE = ["...b...", ".b.b.b.", "..bwb..", "bbwwwbb", "..bwb..", ".b.b.b.", "...b..."];
  const SPARKLE = ["..y..", "..y..", "yywyy", "..y..", "..y.."];
  const CLICK = ["y..y..y", ".y.y.y."];

  // The value of the last frame that has started. Each frame is [start, value], from 0 to 1.
  const at = (progress, frames) => frames.findLast(([start]) => start <= progress)[1];
  // The same, but moving from one number to the next.
  const glide = (progress, frames) => {
    const next = frames.findIndex(([start]) => start > progress);
    if (next < 0) return frames.at(-1)[1];
    const [[from, a], [to, b]] = [frames[next - 1], frames[next]];
    return a + ((b - a) * (progress - from)) / (to - from);
  };
  const both = (x, y) => [[x, y], [x, y]];
  const AT_MOUTH = [-8, 8];

  // What each act changes in the crab at a moment, and the props it adds.
  // claw: [x, y, shut] from where it rests. pupils, lids and eyes: one for each eye.
  // lids: 1 is closed. lift: how high it stands. hide: how far it is inside the shell.
  const ACT_FRAMES = {
    look: (p) => ({
      pupils: at(p, [[0, both(0, 0)], [0.08, both(-1, 0)], [0.34, both(1, -1)], [0.6, [[-1, 0], [1, 0]]], [0.88, both(0, 0)]]),
    }),
    snap: (p) => ({
      claw: at(p, [[0, [0, 0]], [0.15, [0, -4]], [0.28, [0, -4, true]], [0.42, [0, -4]], [0.54, [0, -4, true]], [0.68, [0, -4]], [0.88, [0, 0]]]),
      pupils: both(p < 0.88 ? 1 : 0, 0),
      props: (draw, claw) => at(p, [[0, 0], [0.28, 1], [0.42, 0], [0.54, 1], [0.68, 0]]) && draw(CLICK, claw.x + 1, claw.y - 3),
    }),
    tap: (p) => ({
      tapping: at(p, [[0, 0], [0.06, 1], [0.14, 0], [0.22, 1], [0.3, 0], [0.38, 1], [0.46, 0], [0.66, 1], [0.74, 0], [0.82, 1], [0.9, 0]]),
      pupils: at(p, [[0, both(0, -1)], [0.5, both(-1, 0)], [0.92, both(0, 0)]]),
    }),
    wipe: (p) => ({
      eyes: [0, at(p, [[0, 0], [0.1, 2], [0.16, 3], [0.74, 0]])],
      lids: [0, p > 0.12 && p < 0.76 ? 1 : 0],
      claw: at(p, [[0, [0, 0]], [0.14, [-3, -3]], [0.22, [-6, -3]], [0.32, [-6, -5]], [0.42, [-6, -3]], [0.52, [-6, -5]], [0.62, [-6, -3]], [0.72, [-3, -3]], [0.8, [0, 0]]]),
      pupils: both(p < 0.76 ? 1 : 0, p < 0.76 ? 1 : 0),
      props: (draw) => p > 0.82 && p < 0.96 && draw(SPARKLE, 32, 8),
    }),
    stretch: (p) => ({
      lift: at(p, [[0, 0], [0.12, 1], [0.2, 2], [0.62, 0], [0.68, -2], [0.8, 0]]),
      eyes: Array(2).fill(at(p, [[0, 0], [0.2, -2], [0.62, 0], [0.68, 2], [0.8, 0]])),
      lids: Array(2).fill(at(p, [[0, 0], [0.1, 0.5], [0.18, 1], [0.68, 0.5], [0.84, 0]])),
      claw: at(p, [[0, [0, 0]], [0.12, [0, -4]], [0.2, [0, -8]], [0.62, [0, 0]], [0.68, [0, 3]], [0.8, [0, 0]]]),
      mouth: at(p, [[0, "smile"], [0.14, "o"], [0.24, "yawn"], [0.6, "o"], [0.68, "smile"]]),
    }),
    shuffle: (p) => ({
      rack: at(p, [[0, [0, 0]], [0.1, [-1, -1]], [0.2, [1, -1]], [0.3, [-1, -1]], [0.4, [1, -1]], [0.5, [-1, -1]], [0.6, [0, -1]], [0.68, [0, -2]], [0.8, [0, 0]]]),
      lift: at(p, [[0, 0], [0.8, -1], [0.88, 0]]),
      pupils: both(p < 0.88 ? -1 : 0, 0),
    }),
    repair: (p) => {
      const claw = at(p, [[0, [0, 0]], [0.34, [1, -2]], [0.4, [4, 0]], [0.44, [1, -2]], [0.48, [4, 0]], [0.52, [1, -2]], [0.56, [4, 0]], [0.6, [-1, 3]], [0.8, [0, 0]]]);
      const turned = p > 0.28 && p < 0.8;
      return {
        loose: at(p, [[0, false], [0.06, true], [0.09, false], [0.12, true], [0.62, false], [0.65, true], [0.68, false]]),
        turned,
        claw,
        rack: [turned && claw[0] === 4 ? -1 : 0, 0],
        pupils: turned ? both(1, 0) : both(p > 0.14 && p < 0.28 ? -1 : 0, 0),
        props: (draw) => turned && claw[0] === 4 && draw(CLICK, 5, 13),
      };
    },
    bubbles: (p) => ({
      mouth: at(p, [[0, "o"], [0.1, "smile"], [0.16, "o"], [0.25, "smile"], [0.31, "o"], [0.42, "smile"]]),
      claw: at(p, [[0, [0, 0]], [0.12, [0, 4]], [0.68, [0, 0]], [0.74, [0, -5]], [0.78, [0, -9, true]], [0.86, [0, 0]]]),
      pupils: at(p, [[0, both(0, 1)], [0.15, both(1, 0)], [0.3, both(1, -1)], [0.88, both(0, 0)]]),
      props: (draw) => {
        if (p > 0.04 && p < 0.62) draw(SMALL_BUBBLE, glide(p, [[0, 28], [0.25, 32], [0.45, 29], [1, 34]]), glide(p, [[0, 25], [0.62, 1]]));
        if (p > 0.19 && p < 0.82) draw(BUBBLE, glide(p, [[0, 28], [0.19, 28], [0.45, 36], [0.82, 33]]), glide(p, [[0, 24], [0.19, 24], [0.82, -4]]));
        if (p > 0.34 && p < 0.78) draw(BUBBLE, glide(p, [[0, 28], [0.34, 28], [0.6, 37], [0.78, 34]]), glide(p, [[0, 24], [0.34, 24], [0.78, 3]]));
        if (p > 0.78 && p < 0.86) draw(POP, 33, 1);
      },
    }),
    snack: (p) => {
      const eating = (p > 0.4 && p < 0.54) || (p > 0.62 && p < 0.72);
      return {
        claw: at(p, [[0, [0, 0]], [0.08, [2, 5]], [0.14, [3, 9]], [0.22, [2, 3]], [0.28, [0, -3]], [0.36, [-4, 3]], [0.4, AT_MOUTH], [0.54, [0, -3]], [0.62, AT_MOUTH], [0.72, [0, 0]]]),
        mouth: p < 0.38 || p > 0.92 ? "smile" : eating || Math.floor(p * 24) % 2 ? "o" : "flat",
        pupils: at(p, [[0, both(1, 1)], [0.36, both(0, 1)], [0.54, both(1, 0)], [0.62, both(0, 1)], [0.74, both(0, 0)]]),
        props: (draw, claw, dot) => {
          if (p < 0.16) draw(COOKIE, 39, 28);
          else if (p < 0.46) draw(COOKIE, claw.x + 2, claw.y - 4);
          else if (p < 0.68) draw(BITTEN_COOKIE, claw.x + 2, claw.y - 4);
          for (const bite of [0.46, 0.68]) {
            const fall = Math.round((p - bite) * 60);
            if (fall >= 0 && fall < 8) for (const x of [23, 26, 30]) dot(x, 26 + fall - (x % 2), "P");
          }
        },
      };
    },
    // The whole crab is moved by acts.js.
    stroll: (p) => ({
      walking: p < 0.35 || p > 0.58,
      pupils: at(p, [[0, both(0, 0)], [0.38, both(1, -1)], [0.48, both(-1, 0)], [0.58, both(0, 0)]]),
    }),
    dance: (p, seconds) => {
      const beat = Math.floor(seconds * 4) % 4;
      const rise = (delay) => ((seconds + delay) / 2) % 1;
      return {
        sway: [-1, 0, 1, 0][beat],
        lift: beat % 2,
        walking: true,
        claw: [0, beat % 2 ? -8 : -5, beat % 2 === 1],
        props: (draw, claw, dot, write) => {
          write(NOTE, 28 + (beat % 2), 6 - rise(0) * 14);
          write(NOTE, 36 - (beat % 2), 7 - rise(1) * 14);
        },
      };
    },
    nap: (p, seconds) => ({
      lift: seconds > 2 ? -1 : 0,
      slow: true,
      eyes: Array(2).fill(at(seconds, [[0, 0], [1, 1], [1.5, 0], [2, 2], [2.5, 3]])),
      lids: Array(2).fill(at(seconds, [[0, 0], [0.8, 0.5], [1.5, 0], [1.9, 0.5], [2.4, 1]])),
      claw: [0, at(seconds, [[0, 0], [1.6, 2], [2.4, 4]])],
      props: (draw, claw, dot, write) => {
        for (const delay of [3, 4.5, 6]) {
          if (seconds < delay) continue;
          const rise = ((seconds - delay) / 4.5) % 1;
          write(rise < 0.4 ? SMALL_Z : BIG_Z, 30 + rise * 10, 12 - rise * 24);
        }
      },
    }),
    wake: (p) => ({
      lift: at(p, [[0, -1], [0.12, 2], [0.25, 3], [0.45, 1], [0.6, 0]]),
      wide: p < 0.8,
      claw: [0, at(p, [[0, 2], [0.12, -8], [0.6, -4], [0.8, 0]])],
    }),
    startle: (p) => ({
      hide: at(p, [[0, 0], [0.06, 0.4], [0.12, 0.9], [0.4, 0.6], [0.46, 0.35], [0.8, 0.2], [0.88, 0]]),
      wide: p < 0.85,
      rack: [p > 0.12 && p < 0.26 ? (Math.floor(p * 40) % 2) * 2 - 1 : 0, 0],
      pupils: at(p, [[0, both(0, 0)], [0.52, both(1, -1)], [0.64, both(1, 1)], [0.76, both(0, 0)]]),
    }),
    dizzy: (p, seconds) => ({
      swirl: Math.floor(seconds * 8),
      sway: Math.round(Math.sin(seconds * 8) * 1.4 * (1 - p)),
      eyes: [Math.round(Math.sin(seconds * 8)), Math.round(Math.cos(seconds * 8))],
      mouth: "wave",
    }),
    coffee: (p, seconds) => {
      const sips = (p > 0.3 && p < 0.46) || (p > 0.7 && p < 0.88);
      return {
        claw: p < 0.08 || p > 0.96 ? [0, 0] : sips ? AT_MOUTH : [0, -2],
        lids: Array(2).fill(p < 0.06 || p > 0.9 ? 0 : sips ? 1 : 0.5),
        props: (draw, claw, dot) => {
          if (p < 0.08 || p > 0.96) return;
          draw(MUG, claw.x + 1, claw.y - 5);
          const wave = Math.floor(seconds * 4) % 2;
          if (!sips) for (const x of [2, 5]) for (let y = 0; y < 4; y++) dot(claw.x + x + ((y + wave) % 2), claw.y - 7 - y, "S");
        },
      };
    },
    snowflake: (p) => ({
      claw: [0, at(p, [[0, 0], [0.34, -3], [0.44, -6], [0.52, -5], [0.88, 0]])],
      pupils: at(p, [[0, both(0, -1)], [0.36, both(1, -1)], [0.84, both(1, 1)], [0.94, both(0, 0)]]),
      props: (draw, claw, dot) => {
        const x = glide(p, [[0, 26], [0.14, 32], [0.28, 27], [0.42, 36], [0.52, 32]]);
        if (p < 0.76) draw(FLAKE, x, glide(p, [[0, -14], [0.52, 6]]));
        else if (p < 0.8) draw(SMALL_BUBBLE, 34, 9);
        else if (p < 0.95) for (const y of [0, 1]) dot(35, glide(p, [[0, 13], [0.82, 13], [0.95, 32]]) + y, "b");
      },
    }),
  };

  function animate(figure) {
    const context = figure.querySelector("canvas").getContext("2d");
    const rect = (x, y, w, h, color) => {
      context.fillStyle = COLORS[color];
      context.fillRect(Math.round(x), Math.round(y), w, h);
    };
    const dot = (x, y, color) => rect(x, y, 1, 1, color);
    const sprite = (rows, x, y) =>
      rows.forEach((row, j) => [...row].forEach((c, i) => c !== "." && dot(Math.round(x) + i, Math.round(y) + j, c)));

    // From the body to the floor.
    function leg(x, y, dx, lifted) {
      const length = 32 - y - (lifted ? 1 : 0);
      rect(x - 1, y, 4, length, "o");
      rect(x + dx - 1, y + length - 1, 4, 2, "o");
      rect(x, y, 2, length, "d");
      rect(x + dx, y + length - 1, 2, 1, "r");
    }

    function shell(x, y, tick, pose, loose, lights) {
      rect(x + 2, y, 20, 23, "o");
      rect(x + 1, y + 1, 22, 21, "o");
      rect(x + 2, y + 1, 20, 21, "s");
      rect(x + 2, y + 1, 20, 2, "S");
      rect(x + 2, y + 1, 1, 20, "S");
      for (let i = 0; i < 3; i++) {
        const top = y + 4 + i * 6;
        rect(x + 4, top, 13, 5, "D");
        const dead = pose.mood === "hiding" || (loose && i === 1);
        const off = dead || (tick + i * 5) % 11 < 2;
        const color = (light) => (pose.mood === "worried" ? "R" : light < pose.lights ? "y" : "g");
        // Yellow ones don't blink, so they can be counted at a glance.
        const shows = (light, blink) => (dead || (blink && light >= pose.lights) ? "k" : color(light));
        rect(x + 5, top + 2, 2, 1, shows(i * 2, off));
        rect(x + 8, top + 2, 2, 1, shows(i * 2 + 1, (tick + i * 3) % 7 < 2 || off));
        // The canvas is drawn 10px down.
        lights.push([x + 6, top + 12.5], [x + 9, top + 12.5]);
        rect(x + 11, top + 1, 5, 1, "k");
        rect(x + 11, top + 3, 5, 1, "k");
      }
      rect(x + 18, y + 4, 5, 17, "x");
    }

    function eye(x, y, i, tick, pose, act) {
      rect(x, y + 5, 3, 7, "o");
      rect(x + 1, y + 5, 1, 7, "r");
      sprite(EYE, x - 1, y);
      const lid = act.lids?.[i] ?? (tick % 34 === 0 ? 1 : 0);
      const [lookX, lookY] = act.pupils?.[i] ?? [0, 0];
      if (pose.mood === "worried") rect(x + 1, y + 2, 1, 2, "o");
      else if (act.swirl !== undefined) {
        const ring = [[0, 0], [1, 0], [2, 0], [3, 0], [3, 1], [3, 2], [3, 3], [2, 3], [1, 3], [0, 3], [0, 2], [0, 1]];
        for (let step = 0; step < 7; step++) {
          const [ringX, ringY] = ring[(act.swirl * 2 + step) % ring.length];
          dot(x + ringX, y + 1 + ringY, "o");
        }
        dot(x + 1, y + 2, "o");
      } else if (act.wide) dot(x + 1 + lookX, y + 2 + lookY, "o");
      else rect(x + 1 + lookX, y + 2 + lookY, 2, 2, "o");
      if (lid) rect(x, y + 1, 4, lid * 4, "r");
      if (act.lids && lid === 1) rect(x, y + 4, 4, 1, "d");
    }

    function mouth(x, y, shape) {
      const dots = {
        smile: [[6, 4], [7, 5], [8, 5], [9, 4]],
        worried: [[6, 5], [7, 4], [8, 4], [9, 5]],
        wave: [[5, 5], [6, 4], [7, 5], [8, 4], [9, 5], [10, 4]],
        flat: [[6, 5], [7, 5], [8, 5], [9, 5]],
        o: [[7, 4], [8, 4], [7, 5], [8, 5]],
      }[shape];
      if (dots) for (const [dx, dy] of dots) dot(x + dx, y + dy, "o");
      else rect(x + 6, y + 3, 4, 4, "o"); // a yawn
    }

    return (time, pose) => {
      const tick = Math.floor(time * 8);
      const idleLook = pose.mood === "idle" ? pose.look.map((far) => Math.round(far / 4)) : [0, 0];
      const act = ACT_FRAMES[pose.act]?.((pose.actSeconds * 1000) / ACTS[pose.act], pose.actSeconds) ?? { pupils: [idleLook, idleLook] };
      const lift = act.lift ?? 0;
      const [rackX, rackY] = act.rack ?? [0, 0];
      const walking = act.walking ?? pose.walking;
      const step = walking && tick % 2;
      const shake = pose.mood === "worried" ? tick % 2 : (act.sway ?? 0);
      const drop = Math.round(pose.hide * 4);
      const breath = !walking && (act.slow ? tick % 36 > 18 : tick % 14 > 7) ? 1 : 0;
      const hide = act.hide ?? pose.hide;
      context.setTransform(1, 0, 0, 1, 0, 10);
      context.clearRect(0, -10, 48, 44);

      if (drop < 3) {
        const top = 28 - lift;
        leg(6, top, -1, step);
        leg(12, top, -1, !step && walking);
        if (!act.hide) {
          leg(24, top, 1, step);
          leg(29, top, act.tapping ? 4 : 1, act.tapping || (!step && walking));
        }
      }
      const shellY = 6 + drop - (step ? 1 : 0) - lift;
      context.save();
      context.translate(shake, 0);
      const lights = [];
      shell(rackX, shellY + rackY, tick, pose, act.loose, lights);
      context.canvas.lights = lights.map(([x, y]) => [x + shake, y]);
      if (pose.hat) sprite(HAT, 4 + rackX, shellY + rackY - 5);

      if (pose.hide > 0.9) {
        const blink = tick % 30 < 2;
        if (!blink) {
          rect(19, shellY + 13, 1, 2, "w");
          rect(21, shellY + 13, 1, 2, "w");
        }
      }

      const x = 18 - Math.round(hide * 23);
      const y = 20 + breath - (step ? 1 : 0) - lift;
      context.save();
      if (act.turned) {
        context.transform(-1, 0, 0, 1, 51, 0);
      } else {
        // The body slides behind the doorway at x = 18.
        context.beginPath();
        context.rect(18, -10, 30, 44);
        context.clip();
      }
      [x + 3, x + 9].forEach((eyeX, i) => eye(eyeX, y - 8 + (act.eyes?.[i] ?? 0), i, tick, pose, act));
      sprite(BODY, x, y);
      mouth(x, y, pose.mood === "worried" ? "worried" : (act.mouth ?? "smile"));
      const holds = pose.mood === "news";
      const watches = pose.mood === "bird";
      if (watches) sprite(BINOCULARS, x + 2, y - 9 - (tick % 32 < 16 ? 1 : 0));
      const [clawDX, clawDY, shut] = act.claw ?? [0, 0];
      const claw = {
        x: x + 13 + clawDX,
        y: watches ? y - 4 : holds ? y - 9 - (tick % 8 > 5 ? 1 : 0) : y - 3 + clawDY,
      };
      if (claw.y < y - 4) {
        rect(x + 14, claw.y + 6, 3, y - 1 - claw.y, "o");
        rect(x + 15, claw.y + 6, 1, y - 2 - claw.y, "r");
      }
      if (holds) sprite(LETTER, x + 13, claw.y - 5);
      sprite(shut ? SHUT_CLAW : CLAW, claw.x, claw.y);
      context.restore();
      // Letters and notes stay readable when the crab faces left.
      const write = (rows, x, y) => sprite(pose.facesLeft ? rows.map((row) => [...row].reverse().join("")) : rows, x, y);
      act.props?.(sprite, claw, dot, write);
      context.restore();

      if (pose.mood === "worried") {
        if (tick % 6 < 4) {
          rect(34, 4, 4, 7, "o");
          rect(34, 11, 4, 4, "o");
          rect(35, 5, 2, 5, "R");
          rect(35, 12, 2, 2, "R");
        }
        rect(19, 11 + (tick % 5), 1, 2, "b");
      }
    };
  }

  styles.push({
    id: "pixel",
    name: "Pixel art",
    html: `<canvas width="48" height="44" style="position: relative; top: -50px; width: 240px; height: 220px; image-rendering: pixelated"></canvas>`,
    animate,
  });
}
