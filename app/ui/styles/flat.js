// Flat shapes, no outlines: the look of the first sketch.
{
  const INK = "#22282b";

  const eye = (x, side) => `
    <g class="eye ${side}" style="transform-origin: ${x}px 112px">
      <path d="M${x} 124V88" stroke="#e8714f" stroke-width="7" />
      <g class="eyeball">
        <circle cx="${x}" cy="84" r="11" fill="#fff" />
        <g class="not-worried"><g class="pupil ${side}">
          <circle cx="${x + 2}" cy="84" r="6.5" fill="${INK}" />
          <circle cx="${x + 4}" cy="81.5" r="2.2" fill="#fff" />
        </g></g>
        <circle class="when-worried" cx="${x + 1}" cy="85" r="3" fill="${INK}" />
        <g class="prop in-dizzy" transform="translate(${x} 84)">
          <path class="swirl" d="M0 0a2 2 0 0 1 4 0a4 4 0 0 1-8 0a6 6 0 0 1 12 0a8 8 0 0 1-14 5" stroke="${INK}" stroke-width="2" />
        </g>
        <circle class="eyelids ${side}" cx="${x}" cy="84" r="11.5" fill="#d9603f" />
      </g>
    </g>`;
  const slot = (y, extra = "") => `
    <g class="${extra}">
      <rect x="28" y="${y}" width="60" height="20" rx="5" fill="#26303a" />
      <circle class="led" cx="39" cy="${y + 10}" r="3.6" />
      <circle class="led late" cx="50" cy="${y + 10}" r="3.6" />
      <path d="M62 ${y + 10}h18" stroke="#4d5d6a" stroke-width="4" />
    </g>`;
  // White lines that can be read on any wallpaper.
  const lines = (d) => `<path d="${d}" stroke="${INK}" stroke-width="6" /><path d="${d}" stroke="#fff" stroke-width="2.8" />`;
  const bubble = (id) => `
    <g class="prop in-bubbles bubble ${id}">
      <circle r="10" fill="#7cc4e8" fill-opacity="0.35" stroke="#7cc4e8" stroke-width="2.2" />
      <path d="M-5.5-2q1-4 5-4.5" stroke="#fff" stroke-width="2.4" />
    </g>`;
  const note = (id) => `<g class="prop in-dance note ${id}"><g class="unflip">${lines("M-3 6V-7l9-2V4M-3 6a3 2.5 0 1 1-6 0a3 2.5 0 1 1 6 0M6 4a3 2.5 0 1 1-6 0a3 2.5 0 1 1 6 0")}</g></g>`;
  const zed = (id) => `<g class="prop in-nap zed ${id}"><g class="unflip">${lines("M-6-6H6L-6 6H6")}</g></g>`;

  styles.push({
    id: "flat",
    name: "Flat",
    html: `<svg viewBox="0 0 200 170" fill="none" stroke-linecap="round" stroke-linejoin="round">
      <style>
        .led { --on: #8fe388; --off: #3a4650; fill: var(--on); animation: flat-led 1.7s steps(2, jump-none) infinite; }
        .led.late { animation-duration: 2.3s; }
        .led.lit { --on: #f5c84c; animation: none; }
        @keyframes flat-led { 80% { opacity: 1; } 100% { opacity: 0.25; } }
        [data-mood="worried"] .led { fill: #ff5a4a; animation: flat-led 0.4s steps(2, jump-none) infinite; }
        [data-mood="hiding"] .led { fill: #56636e; animation: none; }
        .flat-arm { transform-origin: 160px 128px; transform: rotate(38deg); }
        [data-mood="news"] .flat-arm, [data-mood="bird"] .flat-arm { transform: none; }
      </style>
      <g class="legs" stroke="#c9553d" stroke-width="8">
        <path class="leg" d="M58 138l-12 26" />
        <path class="leg" d="M84 138l-7 26" />
        <path class="leg" d="M118 140l5 24" />
        <path class="leg" d="M142 140l12 24" />
      </g>
      <g class="home">
        <g class="rack">
          <rect x="16" y="38" width="100" height="110" rx="15" fill="#3d4a55" />
          <path d="M31 38h70a15 15 0 0 1 15 15v3H16v-3a15 15 0 0 1 15-15z" fill="#52626f" />
          <g class="hat">
            <path d="M40 36C44 14 56 3 73 4C88 5 97 12 102 22L88 21Q91 28 91 36Z" fill="#d93a3a" />
            <path d="M88 21Q84 14 76 13" stroke="#b32c30" stroke-width="3" />
            <circle cx="102" cy="24" r="7.5" fill="#fff" />
            <rect x="33" y="31" width="65" height="13" rx="6.5" fill="#fff" />
          </g>
          ${slot(64)}${slot(90, "loose")}${slot(116)}
          <rect x="94" y="64" width="22" height="76" rx="9" fill="#171e24" />
          <g class="when-hiding" fill="#fff">
            <circle cx="102" cy="112" r="4.5" /><circle cx="112" cy="112" r="4.5" />
            <circle cx="103" cy="113" r="2.2" fill="${INK}" /><circle cx="113" cy="113" r="2.2" fill="${INK}" />
          </g>
        </g>
        <clipPath id="flat-door"><path d="M94 -40h160v210H94z" /></clipPath>
        <g class="doorway" clip-path="url(#flat-door)">
          <g class="body"><g class="breathe">
            ${eye(126, "back")}${eye(152, "front")}
            <ellipse cx="132" cy="127" rx="38" ry="23" fill="#e8714f" />
            <path d="M104 118q8-11 24-12" stroke="#f59a7c" stroke-width="5" />
            <path class="not-worried smile" d="M133 128q6 6 12 0" stroke="${INK}" stroke-width="3" />
            <path class="when-worried" d="M132 132q3-5 7 0t7 0" stroke="${INK}" stroke-width="3" />
            <path class="prop in-dizzy" d="M130 131q2.5-4 5 0t5 0t5 0" stroke="${INK}" stroke-width="3" />
            <circle class="prop in-stretch in-bubbles in-snack mouth-o" cx="139" cy="130" r="4.5" fill="${INK}" />
            <path d="M118 140l-4 8q12 6 16-4z" fill="#d9603f" />
            <g class="when-bird"><g class="scan">
              <path d="M116 71h26l7-6h37v23h-37l-7-5h-26z" fill="#2c353d" stroke="#2c353d" stroke-width="4" />
              <path d="M112 84h30l8-7h40v26h-40l-8-6h-30z" fill="#4d5d6a" stroke="#4d5d6a" stroke-width="4" />
              <path d="M112 82v17M150 79v22" stroke="#26303a" stroke-width="6" />
              <ellipse cx="187" cy="76" rx="4" ry="11" fill="#7cc4e8" />
              <ellipse cx="191" cy="90" rx="5" ry="14" fill="#7cc4e8" />
              <path d="M190 82v7" stroke="#fff" stroke-width="3" />
            </g></g>
            <g class="arm flat-arm">
              <path d="M158 128q14 0 16-20" stroke="#d9603f" stroke-width="9" />
              <g class="prop in-snack"><g class="cookie">
                <circle cx="174" cy="80" r="9" fill="#d9a05b" />
                <path d="M170 77v.1M177 76v.1M175 83v.1" stroke="#6b4226" stroke-width="3.4" />
              </g></g>
              <g class="prop in-coffee mug-in"><g class="mug">
                <path d="M184 64q9 0 9 6t-9 6" stroke="#fffaf0" stroke-width="4" />
                <path d="M163 58h22v18a5 5 0 0 1-5 5h-12a5 5 0 0 1-5-5z" fill="#fffaf0" />
                <path d="M163 66h22v6h-22z" fill="#3d8fb8" />
                <path d="M163 58h22v3h-22z" fill="#6b4226" />
                <g class="steam-in"><g class="steam">${lines("M169 52q-3-4 0-8t0-8M179 52q-3-4 0-8t0-8")}</g></g>
              </g></g>
              <g fill="#e8714f">
                <path class="finger back" d="M170 112c-15-7-15-26-4-35l7 13 5 8 1 14z" />
                <path class="finger front" d="M173 90l10-14c13 11 11 31-4 37l-9-1z" />
              </g>
              <g class="prop in-snap click">${lines("M174 68v-9M163 70l-6-7M186 69l6-7")}</g>
              <g class="when-news">
                <rect x="153" y="50" width="42" height="29" rx="4" fill="#fffaf0" />
                <path d="M156 54l18 13 18-13" stroke="#d9b98c" stroke-width="3.5" />
                <circle cx="194" cy="51" r="6" fill="#e5483d" />
              </g>
            </g>
            <path class="prop in-snack crumbs" d="M134 136v.1M142 139v.1M149 135v.1" stroke="#d9a05b" stroke-width="4" />
          </g></g>
        </g>
        <g class="prop in-repair knock">${lines("M42 90l-6-6M36 100h-8M54 86v-8")}</g>
      </g>
      <g class="prop in-snack found">
        <circle cx="200" cy="158" r="9" fill="#d9a05b" />
        <path d="M196 155v.1M203 154v.1M201 161v.1" stroke="#6b4226" stroke-width="3.4" />
      </g>
      <path class="prop in-wipe sparkle" d="M0-11Q1.5-1.5 11 0Q1.5 1.5 0 11Q-1.5 1.5-11 0Q-1.5-1.5 0-11z" fill="#fff" stroke="#f5c84c" stroke-width="2" />
      ${bubble("a")}${bubble("b")}${bubble("c")}
      <g class="prop in-bubbles pop">${lines("M184 44v-7M200 52l6-5M168 52l-6-5M203 66h7M165 66h-7")}</g>
      ${note("a")}${note("b")}
      ${zed("a")}${zed("b")}${zed("c")}
      <g class="prop in-snowflake flake">
        <path d="M0-10V10M-8.7-5L8.7 5M-8.7 5L8.7-5" stroke="#5fb0dc" stroke-width="6.5" />
        <path d="M0-10V10M-8.7-5L8.7 5M-8.7 5L8.7-5" stroke="#fff" stroke-width="2.8" />
      </g>
      <path class="prop in-snowflake drop" d="M179 76q-6 9 0 11t0-11" fill="#5fb0dc" />
      <g class="when-worried">
        <path d="M181 40l12 22h-24z" fill="#e5483d" stroke="#e5483d" stroke-width="6" />
        <path d="M181 47v7M181 60v.2" stroke="#fff" stroke-width="3.6" />
        <path d="M107 84q-6 9 0 11t0-11" fill="#7cc4e8" />
      </g>
    </svg>`,
  });
}
