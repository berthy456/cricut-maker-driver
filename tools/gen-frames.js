const fs = require("fs");
const hx = a => a.map(x => x.toString(16).padStart(2, "0")).join(" ");
const f32le = v => { const b = Buffer.alloc(4); b.writeFloatLE(v); return [...b]; };
const L = (op, args) => hx([op, ...args]);
const vec = (t, x, y) => hx([t, ...f32le(x), ...f32le(y)]);

const poll = [L(0x60, [0, 0, 0]), L(0x73, []), L(0xb9, [])];
const P = n => { const o = []; for (let i = 0; i < n; i++) o.push(...poll); return o; };

// The Cricut Joy geometry table from cutcapture2 (accepted by the Maker, echoed verbatim).
const GEOM = "31 0f 0f 0f 0f 0f 01 2c 01 2c 01 90 01 90 03 e8 01 2c 01 2c 01 90 01 90 03 e8 03 e8 03 e8 07 d0 07 d0 09 c4 03 e8 03 e8 0f 14 0f 14 61 a8";
const LOAD = "11 00 40 99 99 9a 41 40 00 00 00 00 00 00 00 00 00 00";
const STATE_JOY = "30 88 00 00 05 0c 00 00 00 00 02 00 00";
// Design Space's pen start (Plotter Studio capture, clamp A, pressure 120).
const STATE_PEN = "30 a9 00 00 0d 0c 03 e8 03 e8 02 00 78";

const square = [vec(2, 2, 1), vec(0, 4, 1), vec(0, 4, 3), vec(0, 2, 3), vec(0, 2, 1)];
const tri = [vec(2, 5, 4), vec(0, 7, 4), vec(0, 6, 6), vec(0, 5, 4)];

const mode = process.argv[2];
const out = process.argv[3];
let lines = [];

if (mode === "btn") {
  // Five ~24 s windows separated by ClearButtons, so each press starts from a clean latch.
  lines = ["# button discovery: 5 windows, @clear between them"];
  for (let w = 0; w < 5; w++) lines.push("@clear", ...P(20));
}

if (mode === "lights") {
  lines = [
    "# baseline", ...P(10),
    "# Go blinking -- press the Cricut button when it blinks",
    "@lights 02 08", ...P(60),
    "# Go solid", "@lights 02 04", ...P(20),
    "# lights off", "@lights 46 00", ...P(10),
  ];
}

if (mode === "latch") {
  lines = [
    "# A: cleared baseline", "@clear", ...P(10),
    "# B: press GO once in this window", ...P(60),
    "# C: cleared again", "@clear", ...P(10),
    "# D: press PAUSE once in this window", ...P(60),
    "# E: cleared again", "@clear", ...P(10),
  ];
}

if (mode === "pen") {
  lines = [
    "# baseline status",
    ...P(4),
    "# --- press the Cricut (Go) button when it blinks ---",
    "@go",
    "# --- section A: the proven recipe, pressure 0 ---",
    LOAD,
    STATE_JOY,
    GEOM,
    "3e 00 02 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00",
    "ee 41 40 00 00",
    "21 00 00 00",
    "43 " + square.join(" "),
    "22 00 00 00",
    ...P(3),
    "# --- section B: Design Space pen state, pressure 120 ---",
    "@go",
    STATE_PEN,
    GEOM,
    "21 00 00 00",
    "43 " + tri.join(" "),
    "22 00 00 00",
    ...P(4),
  ];
}

fs.writeFileSync(out, lines.join("\n") + "\n");
console.log(out, lines.filter(l => !l.startsWith("#")).length, "frames");
