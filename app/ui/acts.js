// What an idle crab does by itself. This file has how long each act takes and how the parts of the
// SVG styles move, found by class name. Each style draws its own props, such as the mug.
// The pixel art moves by itself, in styles/pixel.js.

// In ms. The nap ends earlier if something wakes the crab.
const ACTS = {
  look: 3600,
  snap: 1500,
  tap: 2200,
  wipe: 3600,
  stretch: 3000,
  shuffle: 1800,
  repair: 5200,
  bubbles: 5600,
  snack: 5000,
  stroll: 6000,
  dance: 4000,
  nap: 5 * 60 * 1000,
  wake: 800,
  startle: 3400,
  dizzy: 2200,
  coffee: 6500,
  snowflake: 5600,
};

{
  // One moving part of an act. Each frame is [percent, ...values], which `css` turns into properties.
  const move = (act, part, css, frames, options = `${ACTS[act]}ms ease-in-out both`) => {
    const name = `act-${act}-${part.replace(/\W+/g, "")}`;
    const steps = frames.map(([percent, ...values]) => `${percent}% { ${css(...values)} }`).join(" ");
    return `[data-act="${act}"] ${part} { animation: ${name} ${options}; } @keyframes ${name} { ${steps} }`;
  };
  const shift = (x, y) => `transform: translate(${x}px, ${y}px);`;
  const turn = (degrees) => `transform: rotate(${degrees}deg);`;
  const grow = (x, y = x) => `transform: scale(${x}, ${y});`;
  const show = (opacity) => `opacity: ${opacity};`;
  const place = (x, y, scale, opacity = 1) =>
    `transform: translate(${x}px, ${y}px) scale(${scale}); opacity: ${opacity};`;
  // A shorter and lower arm brings the claw to the mouth. 38 degrees is the arm at rest.
  const reach = (degrees, length = 1, down = 0) =>
    `transform: translateY(${down}px) rotate(${degrees}deg) scale(${length});`;
  // Keeps what the claw holds upright.
  const hold = (degrees, length = 1, down = 0, tilt = 0) =>
    `transform: scale(${tilt ? 0.8 / length : 1}) rotate(${tilt - degrees}deg);`;

  const SIP = [-60, 0.5, 14];
  const DRINK = [-62, 0.45, 20];
  const COFFEE = [
    [0, 38], [10, 14], [22, 14], [30, ...DRINK], [44, ...DRINK], [52, 14], [64, 14], [72, ...DRINK], [86, ...DRINK], [94, 14], [100, 38],
  ];

  const MOVES = [
    move("look", ".pupil.back", shift, [[0, 0, 0], [8, -6, 0], [30, -6, 0], [38, 1, -5], [56, 1, -5], [64, -6, 1], [84, -6, 1], [92, 0, 0], [100, 0, 0]]),
    move("look", ".pupil.front", shift, [[0, 0, 0], [8, -6, 0], [30, -6, 0], [38, 1, -5], [56, 1, -5], [64, 3, 0], [84, 3, 0], [92, 0, 0], [100, 0, 0]]),
    move("look", ".eye.back", turn, [[0, 0], [8, -9], [30, -9], [38, 0], [56, 0], [64, -12], [84, -12], [94, 0], [100, 0]]),
    move("look", ".eye.front", turn, [[0, 0], [8, -9], [30, -9], [38, 0], [56, 0], [64, 12], [84, 12], [94, 0], [100, 0]]),

    move("snap", ".arm", turn, [[0, 38], [18, 8], [80, 8], [100, 38]]),
    move("snap", ".finger.back", turn, [[0, 0], [22, -14], [30, 12], [42, -14], [52, 12], [66, 0], [100, 0]]),
    move("snap", ".finger.front", turn, [[0, 0], [22, 14], [30, -12], [42, 14], [52, -12], [66, 0], [100, 0]]),
    move("snap", ".click", show, [[0, 0], [28, 0], [30, 1], [38, 0], [50, 0], [52, 1], [62, 0], [100, 0]], `${ACTS.snap}ms step-end both`),
    move("snap", ".pupil", shift, [[0, 0, 0], [18, 3, 1], [75, 3, 1], [100, 0, 0]]),

    move("tap", ".leg:nth-child(4)", turn, [[0, 0], [8, -26], [14, 0], [22, -26], [28, 0], [36, -26], [42, 0], [62, 0], [70, -26], [76, 0], [84, -26], [90, 0], [100, 0]]),
    move("tap", ".pupil", shift, [[0, 0, 0], [10, 1, -4], [44, 1, -4], [54, -6, 0], [90, -6, 0], [100, 0, 0]]),

    move("wipe", ".eye.front", shift, [[0, 0, 0], [16, 4, 12], [70, 4, 12], [80, 0, -3], [86, 0, 0], [100, 0, 0]]),
    move("wipe", ".eyelids.front", grow, [[0, 1, 0], [12, 1, 0], [18, 1, 1], [70, 1, 1], [78, 1, 0], [100, 1, 0]]),
    move("wipe", ".arm", reach, [[0, 38], [20, -18, 0.8, 4], [30, -32, 0.8, 8], [40, -14, 0.8, 4], [50, -32, 0.8, 8], [60, -14, 0.8, 4], [70, -26, 0.8, 4], [86, 38], [100, 38]]),
    move("wipe", ".pupil.back", shift, [[0, 0, 0], [16, 3, 3], [70, 3, 3], [84, 0, 0], [100, 0, 0]]),
    move("wipe", ".sparkle", place, [[0, 168, 66, 0], [80, 168, 66, 0], [87, 168, 66, 1.2], [92, 168, 66, 0.9], [100, 168, 66, 0]]),

    move("stretch", ".home", shift, [[0, 0, 0], [25, 0, -11], [62, 0, -11], [72, 0, 6], [82, 0, -1], [90, 0, 0], [100, 0, 0]]),
    move("stretch", ".legs", grow, [[0, 1, 1], [25, 1, 1.42], [62, 1, 1.42], [72, 1, 0.77], [82, 1, 1.04], [90, 1, 1], [100, 1, 1]]),
    move("stretch", ".eye", shift, [[0, 0, 0], [28, 0, -9], [62, 0, -9], [72, 0, 8], [84, 0, 0], [100, 0, 0]]),
    move("stretch", ".eyelids", grow, [[0, 1, 0], [18, 1, 1], [64, 1, 1], [74, 1, 0.5], [86, 1, 0], [100, 1, 0]]),
    move("stretch", ".arm", turn, [[0, 38], [28, -8], [40, -12], [50, -4], [62, -10], [72, 58], [86, 38], [100, 38]]),
    move("stretch", ".mouth-o", grow, [[0, 0], [14, 0], [28, 1.2], [60, 1.3], [70, 0], [100, 0]]),
    move("stretch", ".smile", show, [[0, 1], [14, 1], [16, 0], [68, 0], [70, 1], [100, 1]]),

    move("shuffle", ".rack", (y, degrees) => `transform: translateY(${y}px) rotate(${degrees}deg);`, [[0, 0, 0], [14, -4, -5], [26, -2, 5], [38, -4, -5], [50, -2, 5], [62, -4, -4], [72, -9, 0], [80, 0, 0], [86, -2, 0], [100, 0, 0]]),
    move("shuffle", ".body", shift, [[0, 0, 0], [14, 3, 0], [26, -2, 0], [38, 3, 0], [50, -2, 0], [62, 3, 0], [72, 0, 0], [80, 0, 4], [90, 0, 0], [100, 0, 0]]),
    move("shuffle", ".pupil", shift, [[0, 0, 0], [12, -7, 0], [78, -7, 0], [90, 0, 0], [100, 0, 0]]),

    move("repair", ".loose .led", (fill) => `fill: var(--${fill});`, [[0, "on"], [7, "off"], [10, "on"], [11, "off"], [63, "on"], [66, "off"], [68, "on"], [100, "on"]], `${ACTS.repair}ms step-end both`),
    move("repair", ".pupil", shift, [[0, 0, 0], [13, 0, 0], [17, -7, 1], [24, -7, 1], [28, 2, 2], [60, 2, 2], [66, 3, 0], [76, 3, 0], [84, 0, 0], [100, 0, 0]]),
    move("repair", ".body", grow, [[0, 1, 1], [25, 1, 1], [30, -1, 1], [78, -1, 1], [83, 1, 1], [100, 1, 1]]),
    move("repair", ".arm", turn, [[0, 38], [32, 38], [37, 14], [41, 44], [45, 14], [49, 44], [53, 14], [57, 44], [63, 66], [80, 66], [90, 38], [100, 38]]),
    move("repair", ".rack", shift, [[0, 0, 0], [40, 0, 0], [41, -2, 0], [43, 0, 0], [48, 0, 0], [49, -2, 0], [51, 0, 0], [56, 0, 0], [57, -3, 0], [59, 0, 0], [100, 0, 0]]),
    move("repair", ".knock", show, [[0, 0], [40, 0], [41, 1], [44, 0], [48, 0], [49, 1], [52, 0], [56, 0], [57, 1], [60, 0], [100, 0]], `${ACTS.repair}ms step-end both`),

    move("bubbles", ".mouth-o", grow, [[0, 0], [5, 1], [12, 0.4], [20, 1], [27, 0.4], [35, 1], [44, 0], [100, 0]]),
    move("bubbles", ".smile", show, [[0, 1], [2, 0], [42, 0], [44, 1], [100, 1]]),
    move("bubbles", ".bubble.a", place, [[0, 147, 128, 0.1], [8, 154, 126, 0.6], [25, 162, 92, 0.7], [45, 152, 52, 0.75], [62, 160, 16, 0.75], [64, 160, 14, 1.1, 0], [100, 160, 14, 1, 0]]),
    move("bubbles", ".bubble.b", place, [[0, 147, 128, 0, 0], [15, 147, 128, 0.1], [23, 156, 126, 0.9], [42, 178, 88, 1], [62, 184, 46, 1], [82, 172, 8, 1], [84, 172, 6, 1.3, 0], [100, 172, 6, 1, 0]]),
    move("bubbles", ".bubble.c", place, [[0, 147, 128, 0, 0], [30, 147, 128, 0.1], [40, 157, 126, 1.2], [60, 188, 92, 1.3], [78, 184, 64, 1.3], [80, 184, 62, 1.7, 0], [100, 184, 62, 1, 0]]),
    move("bubbles", ".pop", show, [[0, 0], [78, 0], [79, 1], [88, 0], [100, 0]], `${ACTS.bubbles}ms step-end both`),
    move("bubbles", ".arm", turn, [[0, 38], [16, 60], [60, 60], [72, 34], [79, 4], [84, 8], [95, 38], [100, 38]]),
    move("bubbles", ".pupil", shift, [[0, 0, 0], [8, 3, 3], [25, 4, 0], [45, 1, -5], [60, 4, -1], [78, 4, -3], [90, 1, 0], [100, 0, 0]]),

    move("snack", ".arm", reach, [[0, 38], [14, 108], [20, 108], [34, 20], [42, ...SIP], [46, -52, 0.5, 14], [50, ...SIP], [60, 20], [66, ...SIP], [70, -52, 0.5, 14], [74, ...SIP], [86, 38], [100, 38]]),
    move("snack", ".cookie", grow, [[0, 0], [17, 0], [17.1, 1], [34, 1], [42, 1.9], [47, 1.9], [48, 1.3], [60, 0.75], [66, 1.3], [71, 1.3], [72, 0], [100, 0]]),
    move("snack", ".found", show, [[0, 1], [17, 1], [17.1, 0], [100, 0]]),
    move("snack", ".crumbs", (y, opacity) => shift(0, y) + show(opacity), [[0, 0, 0], [46, 0, 0], [47, 0, 1], [58, 26, 0], [59, 0, 0], [70, 0, 0], [71, 0, 1], [82, 26, 0], [100, 0, 0]]),
    move("snack", ".mouth-o", grow, [[0, 0], [40, 0], [44, 1], [48, 0.4], [51, 1, 0.4], [54, 0.5], [57, 1, 0.4], [60, 0.5], [66, 1], [72, 0.4], [76, 1, 0.4], [80, 0.5], [84, 1, 0.4], [88, 0.5], [92, 0], [100, 0]]),
    move("snack", ".smile", show, [[0, 1], [40, 1], [42, 0], [90, 0], [92, 1], [100, 1]]),
    move("snack", ".pupil", shift, [[0, 0, 0], [8, 4, 4], [24, 4, 3], [38, 0, 5], [54, 0, 4], [60, 4, 1], [68, 0, 5], [80, 0, 0], [100, 0, 0]]),

    move("stroll", ".figure", (front) => `transform: scaleX(calc(${front} * var(--front)));`, [[0, 1], [58, 1], [58.1, -1], [97, -1], [100, 1]], `${ACTS.stroll}ms linear both`),
    move("stroll", ".pupil", shift, [[0, 0, 0], [36, 0, 0], [40, 3, -3], [46, 3, -3], [50, -6, 0], [57, -6, 0], [62, 0, 0], [100, 0, 0]]),
    `.crab[data-act="stroll"] { animation: act-stroll ${ACTS.stroll}ms linear; }
    @keyframes act-stroll { 35%, 58% { transform: translateX(calc(60px * var(--front))); } }
    [data-act="stroll"] .leg { animation: step 0.35s ease-in-out 6 alternate, step 0.42s ease-in-out 3.5s 6 alternate; }
    [data-act="stroll"] .leg:nth-child(even) { animation-direction: alternate-reverse; }
    [data-act="stroll"] .home { animation: bob 0.35s ease-in-out 6 alternate, bob 0.42s ease-in-out 3.5s 6 alternate; }`,

    move("dance", ".home", (x, degrees) => `transform: translateX(${x}px) rotate(${degrees}deg);`, [[0, 0, 0], [25, -7, -4], [50, 0, 0], [75, 7, 4], [100, 0, 0]], "1s ease-in-out infinite"),
    move("dance", ".leg:nth-child(odd)", turn, [[0, 0], [25, 18], [50, 0], [100, 0]], "1s ease-in-out infinite"),
    move("dance", ".leg:nth-child(even)", turn, [[0, 0], [50, 0], [75, -18], [100, 0]], "1s ease-in-out infinite"),
    move("dance", ".arm", turn, [[0, 26], [50, -4], [100, 26]], "0.5s ease-in-out infinite"),
    move("dance", ".finger.back", turn, [[0, -12], [50, 10], [100, -12]], "0.5s ease-in-out infinite"),
    move("dance", ".finger.front", turn, [[0, 12], [50, -10], [100, 12]], "0.5s ease-in-out infinite"),
    move("dance", ".eye", turn, [[0, 0], [25, 10], [50, 0], [75, -10], [100, 0]], "1s ease-in-out infinite"),
    move("dance", ".note.a", place, [[0, 150, 56, 0.4, 0], [20, 146, 44, 1], [80, 154, 14, 1], [100, 150, 4, 1, 0]], "2s linear infinite both"),
    move("dance", ".note.b", place, [[0, 176, 60, 0.4, 0], [20, 182, 46, 1], [80, 174, 16, 1], [100, 178, 6, 1, 0]], "2s linear 0.8s infinite both"),

    move("nap", ".home", shift, [[0, 0, 0], [100, 0, 6]], "3s ease-in-out both"),
    move("nap", ".legs", grow, [[0, 1, 1], [100, 1, 0.77]], "3s ease-in-out both"),
    move("nap", ".eye", shift, [[0, 0, 0], [40, 0, 4], [55, 0, 1], [100, 0, 12]], "3s ease-in-out both"),
    move("nap", ".eyelids", grow, [[0, 1, 0], [30, 1, 0.65], [45, 1, 0.65], [55, 1, 0.3], [90, 1, 1], [100, 1, 1]], "3s ease-in-out both"),
    move("nap", ".arm", turn, [[0, 38], [100, 72]], "3s ease-in-out both"),
    move("nap", ".breathe", grow, [[0, 1, 1], [50, 1.03, 0.93], [100, 1, 1]], "4.5s ease-in-out infinite"),
    ...["a", "b", "c"].map((z, i) =>
      move("nap", `.zed.${z}`, place, [[0, 160, 62, 0.3, 0], [15, 166, 52, 0.55], [70, 182, 18, 1], [100, 190, 0, 1.15, 0]], `4.5s linear ${3 + i * 1.5}s infinite both`),
    ),

    move("wake", ".home", shift, [[0, 0, 6], [30, 0, -14], [60, 0, 2], [100, 0, 0]]),
    move("wake", ".legs", grow, [[0, 1, 0.77], [30, 1, 1.54], [60, 1, 0.92], [100, 1, 1]]),
    move("wake", ".eyelids", grow, [[0, 1, 1], [12, 1, 0], [100, 1, 0]]),
    move("wake", ".eyeball", grow, [[0, 1], [25, 1.25], [70, 1.25], [100, 1]]),
    move("wake", ".arm", turn, [[0, 72], [30, -6], [65, 10], [100, 38]]),

    move("startle", ".body", shift, [[0, 0, 0], [5, 4, -9], [13, -84, 0], [38, -84, 0], [48, -44, 0], [76, -44, 0], [100, 0, 0]]),
    move("startle", ".leg:nth-child(n + 3)", (y, opacity) => shift(0, y) + show(opacity), [[0, 0, 1], [5, 0, 1], [12, -24, 0], [78, -24, 0], [92, 0, 1], [100, 0, 1]]),
    move("startle", ".eyeball", grow, [[0, 1], [5, 1.3], [76, 1.2], [100, 1]]),
    move("startle", ".pupil", shift, [[0, 0, 0], [46, 0, 0], [52, 3, -4], [60, 3, -4], [65, 3, 3], [74, 3, 3], [84, 0, 0], [100, 0, 0]]),
    move("startle", ".arm", turn, [[0, 38], [5, 0], [13, 66], [80, 66], [100, 38]]),
    move("startle", ".rack", shift, [[0, 0, 0], [13, 0, 0], [16, -4, 0], [19, 2, 0], [22, -2, 0], [25, 0, 0], [100, 0, 0]]),

    move("dizzy", ".swirl", turn, [[0, 0], [100, 360]], "0.6s linear infinite"),
    move("dizzy", ".home", turn, [[0, 0], [15, -5], [35, 5], [55, -4], [75, 3], [90, -1], [100, 0]]),
    move("dizzy", ".eye.back", turn, [[0, 0], [15, 14], [35, -12], [55, 10], [75, -7], [100, 0]]),
    move("dizzy", ".eye.front", turn, [[0, 0], [15, -10], [35, 14], [55, -8], [75, 7], [100, 0]]),

    move("coffee", ".arm", reach, COFFEE),
    move("coffee", ".mug", hold, COFFEE.map(([at, degrees, length, down]) => [at, degrees, length, down, length ? -22 : 0])),
    move("coffee", ".mug-in", show, [[0, 0], [6, 0], [10, 1], [94, 1], [98, 0], [100, 0]]),
    move("coffee", ".steam", (y, opacity) => shift(0, y) + show(opacity), [[0, 3, 0], [40, 0, 1], [100, -7, 0]], "1.6s linear infinite"),
    move("coffee", ".steam-in", show, [[0, 1], [22, 1], [26, 0], [48, 0], [54, 1], [64, 1], [68, 0], [90, 0], [94, 1], [100, 1]]),
    move("coffee", ".eyelids", grow, [[0, 1, 0], [8, 1, 0.55], [28, 1, 0.55], [32, 1, 1], [44, 1, 1], [50, 1, 0.4], [68, 1, 0.5], [74, 1, 1], [86, 1, 1], [92, 1, 0], [100, 1, 0]]),

    move("snowflake", ".flake", (x, y, degrees, scale = 1) => `transform: translate(${x}px, ${y}px) rotate(${degrees}deg) scale(${scale});`, [[0, 150, -40, 0], [14, 168, -12, 50], [28, 152, 16, 100], [42, 188, 44, 160], [52, 179, 68, 200], [76, 179, 68, 200], [86, 179, 74, 200, 0], [100, 179, 74, 200, 0]]),
    move("snowflake", ".drop", (y, opacity) => shift(0, y) + show(opacity), [[0, 0, 0], [80, 0, 0], [84, 0, 1], [96, 60, 1], [97, 60, 0], [100, 60, 0]]),
    move("snowflake", ".arm", turn, [[0, 38], [30, 38], [48, 6], [52, 8], [84, 6], [100, 38]]),
    move("snowflake", ".finger.back", turn, [[0, 0], [40, -8], [84, -8], [100, 0]]),
    move("snowflake", ".finger.front", turn, [[0, 0], [40, 8], [84, 8], [100, 0]]),
    move("snowflake", ".pupil", shift, [[0, 0, -5], [14, 3, -5], [28, 0, -5], [42, 4, -4], [52, 4, -2], [80, 4, -2], [92, 4, 4], [100, 0, 0]]),
  ];

  const style = document.createElement("style");
  style.textContent = `
    .pupil { transition: translate 0.15s; }
    [data-mood="idle"]:not([data-act]) .pupil { translate: var(--look-x, 0) var(--look-y, 0); }
    .eyeball { transform-box: fill-box; transform-origin: 50% 50%; }
    .legs { transform-origin: 0 164px; }
    .rack { transform-origin: 66px 148px; }
    .finger { transform-origin: 174px 110px; }
    .mouth-o { transform-box: fill-box; transform-origin: 50% 50%; }
    .cookie { transform-origin: 174px 80px; }
    .mug { transform-origin: 174px 70px; }
    [data-act="dance"] .home, [data-act="dizzy"] .home { transform-origin: 90px 148px; }
    [data-act="repair"] .body { transform-origin: 132px 0; }
    [data-act="repair"] .doorway { clip-path: none; }

    .unflip { transform: scaleX(var(--front)); }

    .prop { display: none; }
    ${Object.keys(ACTS).map((act) => `[data-act="${act}"] .in-${act}`).join(", ")} { display: inline; }
    [data-act="dizzy"] .pupil, [data-act="dizzy"] .smile { display: none; }
    ${MOVES.join("\n    ")}
  `;
  document.head.append(style);
}
