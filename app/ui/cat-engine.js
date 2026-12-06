'use strict';
/* Murchyk: a 3D cat that types along with you (three.js r128).
   createCat(stage, { sleepMs }) builds the cat inside the stage element and returns an input API. */
window.createCat = function createCat(stage, opts = {}){

if (!document.getElementById('cat-engine-style')) {
  const s = document.createElement('style'); s.id = 'cat-engine-style';
  s.textContent = `
  .kchip{position:absolute;transform:translate(-50%,-100%);background:#fbf9f4;border:2px solid #2a2826;border-radius:8px;font:700 14px/1 ui-rounded,system-ui,sans-serif;color:#2a2826;padding:4px 7px;pointer-events:none;white-space:nowrap}
  .zzz{position:absolute;pointer-events:none;font:700 22px ui-rounded,system-ui,sans-serif;color:#7c8cab;display:none}
  .zzz span{display:inline-block;animation:zz 2.4s infinite ease-in-out}
  .zzz span:nth-child(2){animation-delay:.4s;font-size:.8em}
  .zzz span:nth-child(3){animation-delay:.8s;font-size:.6em}
  @keyframes zz{0%,100%{transform:translateY(0);opacity:.3}50%{transform:translateY(-10px);opacity:1}}
  .heart{position:absolute;pointer-events:none;color:#e8647a;font-size:22px;transition:transform 1.2s ease-out,opacity 1.2s ease-out}`;
  document.head.appendChild(s);
}
const V3 = (x, y, z) => new THREE.Vector3(x, y, z);
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const lerp = (a, b, t) => a + (b - a) * t;
const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
const rand = (a, b) => a + Math.random() * (b - a);

/* ---------- Coats ---------- */
// coats as in the reference (button colors copied exactly from it)
const COATS = [
  { id:'tuxedo', name:'Tuxedo', fur:'#151515', patch:'#f8f6ef', line:'#8b8f86', eye:'#e2b93b', whisker:'#f4f4ee',
    sw:'linear-gradient(135deg,#151515 55%,#f8f6ef 55%)' },
  { id:'orange', name:'Orange tabby', pattern:'tabby', fur:'#e9973f', patch:'#fbe8c9', line:'#b0662a', eye:'#5c8a3a', whisker:'#fffaf0', stripe:'#c26a1f', inner:'#eeaaa0',
    sw:'linear-gradient(135deg,#e9973f 55%,#fbe8c9 55%)' },
  { id:'tabby', name:'Brown tabby', pattern:'tabby', fur:'#a08a6c', patch:'#a08a6c', line:'#3f3324', eye:'#8fae4a', whisker:'#f4f0e4', stripe:'#4f4232', inner:'#d9a79a',
    sw:'linear-gradient(135deg,#a08a6c 55%,#4f4232 55%)' },
  { id:'calico', name:'Calico', pattern:'calico', fur:'#f8f6ef', patch:'#f8f6ef', patchA:'#e9973f', patchB:'#1d1c1a', tail:'#1d1c1a', line:'#8a8676', eye:'#c79a2e', whisker:'#b5b1a2', whiskerOut:'#b5b1a2', inner:'#e6b6b6',
    sw:'conic-gradient(#f8f6ef 0 40%,#e9973f 0 70%,#1d1c1a 0)' },
  { id:'siamese', name:'Siamese', pattern:'points', fur:'#e2d6c0', patch:'#2e2521', mask:'#2e2521', leg:'#2e2521', legFade:[0.38, 0.62], ear:'#2e2521', tail:'#2e2521', shut:'#16110f', line:'#a08a6c', eye:'#74b9ec', whisker:'#efe8dc', whiskerOut:'#8a7b66', inner:'#3a2f28',
    sw:'linear-gradient(135deg,#e2d6c0 55%,#2e2521 55%)' },
  { id:'flame-point', name:'Flame point', pattern:'points', fur:'#f1e6d4', patch:'#d98a4a', mask:'#d98a4a', leg:'#d98a4a', legFade:[0.38, 0.62], ear:'#d98a4a', tail:'#d98a4a', shut:'#b86e38', line:'#b86e38', eye:'#8fbde8', whisker:'#fffaf0', whiskerOut:'#c9875a', inner:'#e6a6a0',
    sw:'linear-gradient(135deg,#f1e6d4 55%,#d98a4a 55%)' },
  { id:'black-gold', name:'Black', fur:'#101010', patch:'#101010', line:'#8b8f86', eye:'#eab03c', whisker:'#f4f4ee', whiskerOut:'#101010',
    sw:'linear-gradient(135deg,#101010 55%,#e2a83a 55%)' },
  { id:'white', name:'White', fur:'#f8f6ef', patch:'#f8f6ef', line:'#8a8676', eye:'#5aa9c9', whisker:'#b5b1a2', whiskerOut:'#b5b1a2', inner:'#e6b6b6',
    sw:'linear-gradient(135deg,#f8f6ef 55%,#e6e1d3 55%)' },
  { id:'blue', name:'Blue-gray', fur:'#8090a0', patch:'#8090a0', line:'#6b7a89', eye:'#e0a63a', whisker:'#f4f4ee', inner:'#c59aa0',
    sw:'linear-gradient(135deg,#8090a0 55%,#6b7a89 55%)' },
  { id:'gray-white', name:'Gray & white', fur:'#77808b', patch:'#f8f6ef', line:'#6b7a89', eye:'#e0a63a', whisker:'#f4f4ee', inner:'#c59aa0',
    sw:'linear-gradient(135deg,#77808b 55%,#f8f6ef 55%)' },
  { id:'orange-white', name:'Orange & white', fur:'#e9973f', patch:'#fbf3e4', line:'#b0662a', eye:'#5c9a3a', whisker:'#fffaf0', inner:'#eeaaa0',
    sw:'linear-gradient(135deg,#e9973f 55%,#fbf3e4 55%)' },
  { id:'tortie', name:'Tortoiseshell', pattern:'calico', fur:'#24201d', patch:'#24201d', patchA:'#c8692c', patchB:'#8c4d22', tail:'#24201d', line:'#8b8f86', eye:'#e2a83a', whisker:'#e8e4da', whiskerOut:'#24201d', inner:'#b98a80',
    sw:'linear-gradient(135deg,#24201d 55%,#c8692c 55%)' },
  { id:'mottled', name:'Mottled', pattern:'tortie', fur:'#1c1a19', patch:'#1c1a19', patchA:'#c8733a', patchB:'#d9ae7a', tailTip:'#d9ae7a', pawR:'#c8733a', line:'#8b8f86', eye:'#ebbd3a', whisker:'#f4f4ee', whiskerOut:'#1c1a19', inner:'#b98a80',
    sw:'conic-gradient(#1c1a19 0 50%,#c8733a 0 75%,#d9ae7a 0)' },
  { id:'cream', name:'Cream', pattern:'tabby', fur:'#f2dcb3', patch:'#faf0dc', line:'#9a7b52', eye:'#c4722a', whisker:'#c9b48e', whiskerOut:'#c9b48e', stripe:'#e2bf8a', inner:'#eeaaa0',
    sw:'linear-gradient(135deg,#f2dcb3 55%,#faf0dc 55%)' },
  { id:'silver', name:'Silver', fur:'#d6dadd', patch:'#f4f4ee', line:'#9aa3aa', eye:'#4aa868', whisker:'#9ea6ac', whiskerOut:'#9ea6ac', inner:'#e6a6a0',
    sw:'linear-gradient(135deg,#d6dadd 55%,#9aa3aa 55%)' },
  { id:'custom', name:'Custom', fur:'#8e6bb0', patch:'#f4e9fa', line:'#5b3a70', eye:'#8bd36b', whisker:'#f4f4ee' },
];
let coat = COATS[0];

/* ---------- Scene (camera as in the reference: slightly from above) ---------- */
const renderer = new THREE.WebGLRenderer({ antialias:true, alpha:true });
renderer.setPixelRatio(Math.min(2, devicePixelRatio || 1));
stage.appendChild(renderer.domElement);
const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(23, 1, 0.1, 100);
camera.position.set(0, 5, 10.2);
camera.lookAt(V3(-0.1, 1.25, 0.45));

const basic = (color, extra = {}) => new THREE.MeshBasicMaterial(Object.assign({ color }, extra));
const layered = (color, k) => basic(color, { polygonOffset:true, polygonOffsetFactor:-4 * k, polygonOffsetUnits:-4 * k });
const M = {
  fur:    basic('#1c1c1c', { side:THREE.DoubleSide }),
  body:   basic('#ffffff', { side:THREE.DoubleSide }),
  head:   basic('#ffffff'),
  ear:    basic('#1c1c1c', { side:THREE.DoubleSide }),
  inner:  basic('#1c1c1c', { side:THREE.DoubleSide }),
  tail:   basic('#ffffff', { side:THREE.DoubleSide, vertexColors:true }),
  leg:    basic('#ffffff', { vertexColors:true, side:THREE.DoubleSide }),
  patch:  basic('#f8f6ef'),
  line:   basic('#8b8f86', { side:THREE.BackSide }),
  eye:    layered('#e1b83d', 1),
  pupil:  layered('#131313', 2),
  shut:   layered('#8b8f86', 1),
  whisker:basic('#f4f4ee'),
  whiskerOut: basic('#1c1c1c'),
};
const ellipsoid = (mat, sx, sy, sz) => { const m = new THREE.Mesh(new THREE.SphereGeometry(1, 40, 28), mat); m.scale.set(sx, sy, sz); return m; };

// interpolate profile tables with a spline
function profile(points){
  const pts = new THREE.SplineCurve(points.map(([x, y]) => new THREE.Vector2(x, y))).getPoints(120);
  return (x) => {
    let i = 0;
    while (i < pts.length - 2 && pts[i + 1].x < x) i++;
    const a = pts[i], b = pts[i + 1], t = clamp((x - a.x) / Math.max(1e-6, b.x - a.x), 0, 1);
    return a.y + (b.y - a.y) * t;
  };
}

/* ---------- Outline around the cat, keyboard and mouse ---------- */
const outline = { on:false, color:new THREE.Color('#22231f'), width:1 };
const rtOpts = { samples:4 };
const target = renderer.capabilities.isWebGL2 && THREE.WebGLMultisampleRenderTarget
  ? new THREE.WebGLMultisampleRenderTarget(1, 1, rtOpts) : new THREE.WebGLRenderTarget(1, 1);
const outlineMat = new THREE.ShaderMaterial({
  uniforms:{ map:{ value:target.texture }, px:{ value:new THREE.Vector2() }, rim:{ value:outline.color } },
  vertexShader:'varying vec2 v; void main(){ v = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }',
  fragmentShader:`uniform sampler2D map; uniform vec2 px; uniform vec3 rim; varying vec2 v;
    void main(){
      vec4 c = texture2D(map, v); float a = 0.0;
      for (int i = 0; i < 8; i++) { float k = float(i) * 0.7853982; a = max(a, texture2D(map, v + vec2(cos(k), sin(k)) * px).a); }
      gl_FragColor = vec4(c.rgb + rim * a * (1.0 - c.a), c.a + a * (1.0 - c.a));
    }`,
  depthTest:false, depthWrite:false, blending:THREE.NoBlending, toneMapped:false,
});
const quadScene = new THREE.Scene(), quadCam = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
quadScene.add(new THREE.Mesh(new THREE.PlaneGeometry(2, 2), outlineMat));
function renderFrame(){
  if (!outline.on) { renderer.render(scene, camera); return; }
  const cw = renderer.domElement.width, ch = renderer.domElement.height;
  if (target.width !== cw || target.height !== ch) target.setSize(cw, ch);
  const r = outline.width * renderer.getPixelRatio();
  outlineMat.uniforms.px.value.set(r / cw, r / ch);
  renderer.setRenderTarget(target); renderer.render(scene, camera);
  renderer.setRenderTarget(null); renderer.render(quadScene, quadCam);
}

/* ---------- Proportions ---------- */
const P = { headSize:0.86, headW:0.94, headH:1.01, headY:0.02, neckW:1.31, earSize:0.86, earSpread:0.95,
  eyeSize:1.2, eyeSpread:0.9, eyeY:0.31, eyeTilt:-0.08, bodyW:0.86, bodyH:0.98, legThick:0.97, legGap:1,
  footSize:0.89, tailThick:0.73, shoulderW:1.15, whiskY:0.08 };

/* ---------- Keyboard (faces the cat, so from our side it is upside down) ---------- */
const U = 0.18, Z0 = 0.92, KX = 0.2825;
const ROWS = [
  [['Backquote',1,'`'],['Digit1',1,'1'],['Digit2',1,'2'],['Digit3',1,'3'],['Digit4',1,'4'],['Digit5',1,'5'],['Digit6',1,'6'],['Digit7',1,'7'],['Digit8',1,'8'],['Digit9',1,'9'],['Digit0',1,'0'],['Minus',1,'-'],['Equal',1,'='],['Backspace',2,'⌫']],
  [['Tab',1.5,'⇥'],['KeyQ',1,'Q'],['KeyW',1,'W'],['KeyE',1,'E'],['KeyR',1,'R'],['KeyT',1,'T'],['KeyY',1,'Y'],['KeyU',1,'U'],['KeyI',1,'I'],['KeyO',1,'O'],['KeyP',1,'P'],['BracketLeft',1,'['],['BracketRight',1,']'],['Backslash',1.5,'\\']],
  [['CapsLock',1.75,'⇪'],['KeyA',1,'A'],['KeyS',1,'S'],['KeyD',1,'D'],['KeyF',1,'F'],['KeyG',1,'G'],['KeyH',1,'H'],['KeyJ',1,'J'],['KeyK',1,'K'],['KeyL',1,'L'],['Semicolon',1,';'],['Quote',1,"'"],['Enter',2.25,'⏎']],
  [['ShiftLeft',2.25,'⇧'],['KeyZ',1,'Z'],['KeyX',1,'X'],['KeyC',1,'C'],['KeyV',1,'V'],['KeyB',1,'B'],['KeyN',1,'N'],['KeyM',1,'M'],['Comma',1,','],['Period',1,'.'],['Slash',1,'/'],['ShiftRight',2.75,'⇧']],
  [['ControlLeft',1.25,'Ctrl'],['AltLeft',1.25,'Alt'],['MetaLeft',1.25,'⌘'],['Space',7.5,'Space'],['MetaRight',1.25,'⌘'],['AltRight',1.25,'Alt'],['ControlRight',1.25,'Ctrl']],
];
function roundBox(w, d, r, h){
  const s = new THREE.Shape(), a = w / 2, b = d / 2;
  s.moveTo(-a + r, -b); s.lineTo(a - r, -b); s.quadraticCurveTo(a, -b, a, -b + r);
  s.lineTo(a, b - r); s.quadraticCurveTo(a, b, a - r, b); s.lineTo(-a + r, b);
  s.quadraticCurveTo(-a, b, -a, b - r); s.lineTo(-a, -b + r); s.quadraticCurveTo(-a, -b, -a + r, -b);
  const g = new THREE.ExtrudeGeometry(s, { depth:h, bevelEnabled:false, curveSegments:6 });
  g.rotateX(-Math.PI / 2);
  return g;
}
const board = new THREE.Mesh(roundBox(15 * U + 0.2, 5 * U + 0.2, 0.11, 0.1), basic('#22231f'));
board.position.set(KX, 0, Z0 + 2.5 * U);
scene.add(board);
const KC = { plain:new THREE.Color('#fbfbf3'), mod:new THREE.Color('#e3dfce'), accent:new THREE.Color('#f2b25c') };
const keys = new Map(), keyMeshes = [];
ROWS.forEach((row, ri) => {
  let col = 0;
  row.forEach(([code, w, label]) => {
    const x = KX + (7.5 - (col + w / 2)) * U, z = Z0 + (4 - ri + 0.5) * U;
    const base = (code === 'Enter' || code === 'Backquote') ? KC.accent
      : (w > 1 && code !== 'Space') || /^(Alt|Meta|Control)/.test(code) ? KC.mod : KC.plain;
    const g = roundBox(w * U - 0.03, U - 0.03, 0.035, 0.09); g.translate(0, -0.045, 0);
    const mesh = new THREE.Mesh(g, basic(base.clone()));
    mesh.position.set(x, 0.145, z); mesh.userData.code = code;
    scene.add(mesh); keyMeshes.push(mesh);
    keys.set(code, { code, label, mesh, base, x, z, down:false, glow:0 });
    col += w;
  });
});
// keys for the cat's left paw (on the right from our side)
const CAT_LEFT = new Set(['Escape','F1','F2','F3','F4','F5','Backquote','Digit1','Digit2','Digit3','Digit4','Digit5','Tab','KeyQ','KeyW','KeyE','KeyR','KeyT','CapsLock','KeyA','KeyS','KeyD','KeyF','KeyG','ShiftLeft','KeyZ','KeyX','KeyC','KeyV','KeyB','ControlLeft','AltLeft','MetaLeft']);
const pawFor = (code) => CAT_LEFT.has(code) ? 'R' : 'L';

/* ---------- Mouse (on the left) ---------- */
const MOUSE_AT = V3(-1.795 + KX, 0, 1.08);
const mouse = new THREE.Group(); mouse.position.copy(MOUSE_AT); scene.add(mouse);
const mBody = new THREE.Mesh(new THREE.SphereGeometry(0.3, 24, 16), basic('#fbfbf3'));
mBody.scale.set(0.7, 0.42, 1.2); mBody.position.y = 0.1; mouse.add(mBody);
const mRim = new THREE.Mesh(mBody.geometry, basic('#1c1d1a', { side:THREE.BackSide }));
mRim.scale.set(0.77, 0.47, 1.27); mRim.position.y = 0.1; mouse.add(mRim);
const mSlot = new THREE.Mesh(new THREE.BoxGeometry(0.018, 0.02, 0.16), basic('#1c1d1a'));
mSlot.position.set(0, 0.215, 0.24); mouse.add(mSlot);
const mWheel = new THREE.Mesh(new THREE.BoxGeometry(0.04, 0.03, 0.09), basic('#f2b25c'));
mWheel.position.set(0, 0.222, 0.16); mouse.add(mWheel);
const mBtnL = new THREE.Mesh(new THREE.SphereGeometry(0.303, 16, 8, Math.PI / 2, Math.PI / 2, 0, 1.5), mWheel.material);
mBtnL.scale.copy(mBody.scale); mBtnL.position.y = 0.1; mBtnL.visible = false; mouse.add(mBtnL);

/* ---------- Cat ---------- */
const root = new THREE.Group(); root.position.z = 0.08; scene.add(root);   // does not shear (tail, hind paws)
const shear = new THREE.Group(); shear.matrixAutoUpdate = false; root.add(shear);  // body: shear/lean
const bodyGroup = new THREE.Group(); shear.add(bodyGroup);

// body: a surface of revolution with a pear-shaped profile
const T_MAX = 2.5;
const widthP = profile([[0,0.86],[0.07,0.9],[0.3,1],[0.62,1.03],[0.95,0.93],[1.3,0.75],[1.6,0.58],[1.85,0.47],[2.02,0.41],[T_MAX,0.37]]);
const frontP = profile([[0,0.4],[0.07,0.43],[0.3,0.5],[0.6,0.54],[0.95,0.52],[1.3,0.48],[1.6,0.46],[1.9,0.42],[2.02,0.4],[T_MAX,0.36]]);
const backP  = profile([[0,-1.14],[0.07,-1.19],[0.3,-1.32],[0.6,-1.38],[0.95,-1.24],[1.3,-1],[1.6,-0.76],[1.9,-0.56],[2.02,-0.5],[T_MAX,-0.44]]);
const bodyMesh = new THREE.Mesh(new THREE.ParametricGeometry((u, v, out) => {
  const t = v * T_MAX, a = u * Math.PI * 2;
  const round = Math.sqrt(1 - (1 - Math.min(1, t / 0.12)) ** 2);
  const top = 1 + 0.34 * smooth(1.72, 2.2, t);
  const s = (1 + (P.neckW - 1) * smooth(1.15, 1.95, t)) * (1 + (P.shoulderW - 1) * smooth(0.55, 1.4, t) * (1 - smooth(1.6, 2.25, t))) * top;
  const sd = 1 + (s / top - 1) * 0.3;
  const close = 1 - 0.8 * smooth(2.17, 2.46, t);
  const zc = (frontP(t) + backP(t)) / 2, zr = (frontP(t) - backP(t)) / 2;
  out.set(Math.cos(a) * widthP(t) * s * round * close, t, zc + 0.1 * (1 - close) + Math.sin(a) * zr * sd * round * close);
}, 56, 44), M.body);
bodyGroup.add(bodyMesh);
bodyGroup.scale.set(P.bodyW, P.bodyH, 1);

// paw: light pad with a thin outline
function makeFoot(parent, mat = M.patch){
  const g = new THREE.Group();
  const rim = ellipsoid(M.line, 0.216, 0.118, 0.325); rim.position.set(0, -0.012, 0.022); g.add(rim);
  const top = ellipsoid(mat, 0.2, 0.11, 0.31); g.add(top);
  g.scale.setScalar(P.footSize);
  parent.add(g);
  return g;
}
// hind paws stay in place
[-1, 1].forEach(s => { const f = makeFoot(root); f.position.set(s * 0.6 * P.bodyW, 0.1, 0.25); });

// head: does not shear with the body, only moves
const headAnchor = new THREE.Group(); headAnchor.matrixAutoUpdate = false; shear.add(headAnchor);
const head = new THREE.Group(); headAnchor.add(head);
head.scale.set(P.headSize * P.headW, P.headSize * P.headH, P.headSize);
const HA = [0.86, 0.66, 0.7];   // head semi-axes
head.add(ellipsoid(M.head, HA[0], HA[1], HA[2]));

// ears: flattened cones
const earProfile = profile([[0,0.3],[0.12,0.285],[0.32,0.22],[0.48,0.13],[0.56,0.062],[0.588,0]]);
const earGeo = new THREE.LatheGeometry(Array.from({ length:29 }, (_, i) => new THREE.Vector2(Math.max(0, earProfile(i / 28 * 0.588)), i / 28 * 0.588)), 32);
const ears = [-1, 1].map(s => {
  const g = new THREE.Group();
  g.position.set(s * 0.46 * P.earSpread, 0.3, -0.04); g.rotation.z = -s * 0.24;
  const m = new THREE.Mesh(earGeo, M.ear); m.scale.z = 0.5; g.add(m);
  const inner = new THREE.Mesh(earGeo, M.inner); inner.scale.set(0.72, 0.8, 0.3); inner.position.set(0, 0.04, 0.05); g.add(inner);
  g.scale.setScalar(P.earSize);
  head.add(g);
  return g;
});

// "decals" on the head surface: eyes, pupils
const RINGS = 6, SEGS = 32;
function decalMesh(mat, order){
  const g = new THREE.BufferGeometry(), idx = [];
  g.setAttribute('position', new THREE.BufferAttribute(new Float32Array((1 + RINGS * SEGS) * 3), 3));
  for (let j = 0; j < SEGS; j++) idx.push(0, 1 + j, 1 + (j + 1) % SEGS);
  for (let r = 0; r < RINGS - 1; r++) for (let j = 0; j < SEGS; j++) {
    const a = 1 + r * SEGS + j, b = 1 + r * SEGS + (j + 1) % SEGS;
    idx.push(a, a + SEGS, b, b, a + SEGS, b + SEGS);
  }
  g.setIndex(idx);
  const m = new THREE.Mesh(g, mat); m.renderOrder = order; m.frustumCulled = false;
  head.add(m);
  return m;
}
function onHead(x, y, z, off, attr, i){
  const k = 1 / Math.sqrt((x / HA[0]) ** 2 + (y / HA[1]) ** 2 + (z / HA[2]) ** 2);
  x *= k; y *= k; z *= k;
  const nx = x / HA[0] ** 2, ny = y / HA[1] ** 2, nz = z / HA[2] ** 2, n = Math.hypot(nx, ny, nz);
  attr.setXYZ(i, x + nx / n * off, y + ny / n * off, z + nz / n * off);
}
function placeDecal(mesh, cx, cy, rx, ry, tilt, off){
  cx = clamp(cx, -0.78, 0.78); cy = clamp(cy, -0.58, 0.58);
  const attr = mesh.geometry.attributes.position;
  const cz = HA[2] * Math.sqrt(Math.max(0.03, 1 - (cx / HA[0]) ** 2 - (cy / HA[1]) ** 2));
  let ax = 1, az = -(cx / HA[0] ** 2) / (cz / HA[2] ** 2); const la = Math.hypot(ax, az); ax /= la; az /= la;
  let by = 1, bz = -(cy / HA[1] ** 2) / (cz / HA[2] ** 2); const lb = Math.hypot(by, bz); by /= lb; bz /= lb;
  const c = Math.cos(tilt), s = Math.sin(tilt);
  onHead(cx, cy, cz, off, attr, 0);
  for (let r = 1; r <= RINGS; r++) for (let j = 0; j < SEGS; j++) {
    const a = j / SEGS * Math.PI * 2, lx = Math.cos(a) * rx * r / RINGS, ly = Math.sin(a) * ry * r / RINGS;
    const px = lx * c - ly * s, py = lx * s + ly * c;
    onHead(cx + ax * px, cy + by * py, cz + az * px + bz * py, off, attr, 1 + (r - 1) * SEGS + j);
  }
  attr.needsUpdate = true;
}
const eyes = [-1, 1].map(s => ({ s, iris:decalMesh(M.eye, 3), pupil:decalMesh(M.pupil, 4) }));
const tongue = ellipsoid(basic('#f08a98'), 0.06, 0.085, 0.04); tongue.visible = false; head.add(tongue);

// headphones: put on while music plays. Models come from phones-data.js; each is built the first time it is chosen.
const phones = new THREE.Group(); phones.visible = false; head.add(phones);
const PHONES = window.MURCHYK_PHONES || [];
const phoneModels = new Map();
const phoneMats = [];   // every headphone material (they fade when put on and taken off)
let phoneId = null;
// geometry generators (the native engine has identical ones in geom.rs)
function geoOf(pos, idx){ const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3)); g.setIndex(idx); return g; }
function torusGeo(R, r, arc){   // in the XY plane, around the z axis (like TorusGeometry)
  const rs = 10, ts = 48, pos = [], idx = [];
  for (let j = 0; j <= rs; j++) for (let i = 0; i <= ts; i++) {
    const u = i / ts * arc, v = j / rs * Math.PI * 2;
    pos.push((R + r * Math.cos(v)) * Math.cos(u), (R + r * Math.cos(v)) * Math.sin(u), r * Math.sin(v));
  }
  for (let j = 1; j <= rs; j++) for (let i = 1; i <= ts; i++) {
    const a = (ts + 1) * j + i - 1, b = (ts + 1) * (j - 1) + i - 1, c = (ts + 1) * (j - 1) + i, d = (ts + 1) * j + i;
    idx.push(a, b, d, b, c, d);
  }
  return geoOf(pos, idx);
}
function cylGeo(rTop, rBot, h, n){   // along y, with caps
  const pos = [0, h / 2, 0, 0, -h / 2, 0], idx = [];
  for (let i = 0; i < n; i++) { const a = i / n * Math.PI * 2; pos.push(rTop * Math.sin(a), h / 2, rTop * Math.cos(a), rBot * Math.sin(a), -h / 2, rBot * Math.cos(a)); }
  for (let i = 0; i < n; i++) { const t0 = 2 + 2 * i, b0 = t0 + 1, t1 = 2 + 2 * ((i + 1) % n), b1 = t1 + 1; idx.push(t0, b0, t1, t1, b0, b1, 0, t0, t1, 1, b1, b0); }
  return geoOf(pos, idx);
}
function discGeo(r, n){ const pos = [0, 0, 0], idx = [];
  for (let i = 0; i < n; i++) { const a = i / n * Math.PI * 2; pos.push(Math.cos(a) * r, Math.sin(a) * r, 0); idx.push(0, 1 + i, 1 + (i + 1) % n); }
  return geoOf(pos, idx); }
function roundRect(a, b, r){   // outline of a rounded rectangle, half sizes a × b, corner radius r
  const pts = [], C = [[a - r, b - r, 0], [-a + r, b - r, 1], [-a + r, -b + r, 2], [a - r, -b + r, 3]];
  for (const [cx, cy, q] of C) for (let i = 0; i <= 8; i++) { const t = (q + i / 8) * Math.PI / 2; pts.push([cx + Math.cos(t) * r, cy + Math.sin(t) * r]); }
  return pts;
}
function puckGeo(w, h, r, depth, bev){   // rounded rectangle extruded along +z from 0 to depth, edges rounded by bev
  const S = 4, rings = [];
  for (let j = 0; j <= S; j++) { const t = j / S * Math.PI / 2; rings.push([-bev * Math.cos(t), bev * Math.sin(t)]); }
  for (let j = 0; j <= S; j++) { const t = j / S * Math.PI / 2; rings.push([depth + bev * Math.sin(t), bev * Math.cos(t)]); }
  const a = w / 2, b = h / 2, rr = Math.min(r, a, b), pos = [], idx = [];
  let n = 0;
  for (const [z, e] of rings) { const o = roundRect(a + e, b + e, rr + e); n = o.length; for (const [x, y] of o) pos.push(x, y, z); }
  for (let k = 0; k < rings.length - 1; k++) for (let i = 0; i < n; i++) {
    const p = k * n + i, q = k * n + (i + 1) % n; idx.push(p, q, p + n, q, q + n, p + n);
  }
  const back = pos.length / 3; pos.push(0, 0, rings[0][0]); const front = back + 1; pos.push(0, 0, rings[rings.length - 1][0]);
  const last = (rings.length - 1) * n;
  for (let i = 0; i < n; i++) { idx.push(back, (i + 1) % n, i, front, last + i, last + (i + 1) % n); }
  return geoOf(pos, idx);
}
const SPH = new THREE.SphereGeometry(1, 20, 14);
function buildPhones(c){
  const root = new THREE.Group(); phones.add(root);
  const mats = {}, mat = (k) => mats[k] || (mats[k] = basic(c.col[k] || '#ff00ff', { side:THREE.DoubleSide }), phoneMats.push(mats[k]), mats[k]);
  const put = (geo, k, parent, x = 0, y = 0, z = 0, sx = 1, sy = 1, sz = 1) => {
    const m = new THREE.Mesh(geo, mat(k)); m.position.set(x, y, z); m.scale.set(sx, sy, sz); parent.add(m); return m; };
  const E = (k, parent, x, y, z, sx, sy, sz) => put(SPH, k, parent, x, y, z, sx, sy, sz);
  const tube = (k, pts, r) => put(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts), Math.max(24, pts.length * 8), r, 10), k, root);
  if (c.kind === 'walkman') {
    const pts = Array.from({ length:15 }, (_, i) => { const a = 0.12 + i / 14 * (Math.PI - 0.24), q = Math.cos(a); return V3(q * 0.96, 0.1 + Math.sin(a) * 0.76, 0.12 - 0.1 * q ** 4); });
    put(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts), 64, 0.022, 12), 'band', root);
    for (const s of [-1, 1]) { E('band', root, s * 0.97, 0.08, 0.02, 0.05, 0.12, 0.12); E('cushion', root, s * 0.93, 0.08, 0.04, 0.1, 0.22, 0.22).rotation.y = s * 0.3; }
    return root;
  }
  const R = c.r, OV = c.oval || 1, W = 2 * R, Hh = 2 * R * OV, corner = c.rect ? R * 0.45 : R, ct = c.cushT || 0.07, depth = c.depth || 0.1;
  const tops = [];
  for (const s of [-1, 1]) {
    // the cup sits on the head: contact point on the head ellipsoid, local +z = surface normal, pressed in a little
    const swung = c.dj && s === 1, yc = swung ? 0.42 : (c.yc ?? 0.04), zc = swung ? -0.42 : (c.zc ?? 0.2);
    const xc = s * HA[0] * Math.sqrt(Math.max(0.02, 1 - (yc / HA[1]) ** 2 - (zc / HA[2]) ** 2));
    const n = V3(xc / HA[0] ** 2, yc / HA[1] ** 2, zc / HA[2] ** 2).normalize();
    const g = new THREE.Group(); root.add(g);
    g.quaternion.setFromUnitVectors(V3(0, 0, 1), n);
    g.position.set(xc, yc, zc).addScaledVector(n, -(c.sink ?? 0.035));
    g.updateMatrix();
    if (c.fluffy) {
      for (let i = 0; i < 46; i++) { const a = i * 2.39996, rr = Math.sqrt(i / 46) * R * 1.05;
        E('cup', g, Math.cos(a) * rr, Math.sin(a) * rr * OV, 0.12 + (1 - rr / R) * 0.12, 0.09, 0.09, 0.08); }
      E('cup2', g, 0, 0, 0.1, R * 1.02, R * OV * 1.02, 0.14);
    } else {
      put(torusGeo(R * 0.8, ct, Math.PI * 2), 'cushion', g, 0, 0, ct * 0.7, 1, OV, 1);
      put(discGeo(R * 0.8, 32), 'fabric', g, 0, 0, ct * 0.3, 1, OV, 1);
      const z0 = ct * 1.3, zf = z0 + depth + 0.035, zl = zf + 0.035;
      put(puckGeo(W * 0.9, Hh * 0.9, corner * 0.9, depth, 0.035), 'shell', g, 0, 0, z0);
      if (!c.rect) put(torusGeo(R * 0.93, 0.02, Math.PI * 2), 'ring', g, 0, 0, zf - 0.01, 1, OV, 1);
      put(puckGeo(W * 0.66, Hh * 0.66, corner * 0.66, 0.02, 0.012), 'cap', g, 0, 0, zf);
      if (c.led) put(torusGeo(R * 0.72, 0.016, Math.PI * 2), 'led', g, 0, 0, zl - 0.005, 1, OV, 1);
      if (c.logo === 'paw') { E('logo', g, 0, -0.03, zl, 0.055, 0.045, 0.012);
        for (const [x, y] of [[-0.07, 0.035], [-0.025, 0.07], [0.025, 0.07], [0.07, 0.035]]) E('logo', g, x, y, zl, 0.022, 0.026, 0.012); }
      if (c.logo === 'ring') { put(torusGeo(0.07, 0.014, Math.PI * 2), 'logo', g, 0, 0, zl); E('logo', g, 0, 0, zl - 0.004, 0.025, 0.025, 0.01); }
      if (c.logo === 'grille') for (let i = -9; i <= 9; i++) for (let j = -12; j <= 12; j++) {
        const x = i * 0.055, y = j * 0.055;
        if ((x / (R * 0.6)) ** 2 + (y / (R * 0.6 * OV)) ** 2 < 1) E('logo', g, x, y, zl - 0.004, 0.015, 0.015, 0.008); }
      if (c.crown) put(cylGeo(0.045, 0.045, 0.06, 20), 'ring', g, R * 0.55, Hh * 0.48, z0 + depth * 0.6);
      if (c.buttons) for (const x of [-0.08, 0, 0.08]) put(new THREE.BoxGeometry(0.045, 0.03, 0.04), 'led', g, x, -Hh * 0.47, z0 + depth * 0.6);
    }
    // fork and slider; the band starts at the top of the slider
    const zm = c.fluffy ? 0.1 : ct * 1.3 + depth * 0.5;
    let top;
    if (c.yoke) {
      const yr = R * 1.1, y0 = yr * OV, len = c.slider ?? 0.06;
      put(torusGeo(yr, 0.024, Math.PI), 'metal', g, 0, 0, zm, 1, OV, 1);
      for (const sx of [-1, 1]) put(cylGeo(0.035, 0.035, 0.05, 14), 'screw', g, sx * yr, 0, zm).rotation.z = Math.PI / 2;
      put(cylGeo(0.022, 0.022, len, 10), 'metal', g, 0, y0 + len / 2, zm);
      for (let i = 1; i < 4; i++) put(torusGeo(0.026, 0.008, Math.PI * 2), 'screw', g, 0, y0 + len * i / 4, zm).rotation.x = Math.PI / 2;
      top = V3(0, y0 + len, zm);
    } else top = V3(0, Hh * 0.46, zm);
    tops.push(top.applyMatrix4(g.matrix));
    // cable: down from the cup, then into the body behind the chest, so its end stays hidden however the head turns
    if (c.cable && s === -1) {
      const b = V3(0, -Hh * 0.5, zm).applyMatrix4(g.matrix);
      const path = new THREE.CatmullRomCurve3([b, V3(b.x - 0.02, b.y - 0.22, b.z - 0.05), V3(b.x + 0.05, b.y - 0.5, b.z - 0.25),
        V3(b.x * 0.6, b.y - 0.85, b.z - 0.5), V3(b.x * 0.15, b.y - 1.25, -0.55)]);
      if (c.coil) {
        const U0 = 0.12, pts = [], t = V3(0, 0, 0), nx = V3(0, 0, 0), ny = V3(0, 0, 0), up = V3(0, 1, 0);
        for (let i = 0; i <= 200; i++) {
          const u = U0 + i / 200 * (1 - U0), p = path.getPoint(u); path.getTangent(u, t);
          nx.crossVectors(t, up).normalize(); ny.crossVectors(nx, t).normalize();
          const a = i / 200 * Math.PI * 2 * 16, rr = 0.035 * Math.min(1, i / 8);
          pts.push(p.addScaledVector(nx, Math.cos(a) * rr).addScaledVector(ny, Math.sin(a) * rr));
        }
        tube('cable', Array.from({ length:7 }, (_, i) => path.getPoint(i / 6 * U0)), 0.016);
        tube('cable', pts, 0.011);
      } else put(new THREE.TubeGeometry(path, 48, 0.022, 10), 'cable', root);
      put(cylGeo(0.035, 0.035, 0.08, 12), 'shell', root, b.x + 0.01, b.y - 0.05, b.z + 0.03);
    }
    if (c.mic && s === 1) {
      const b = V3(R * 0.5, -Hh * 0.2, zm).applyMatrix4(g.matrix);
      tube('mic', [b, V3(b.x - 0.1, b.y - 0.15, b.z + 0.25), V3(b.x - 0.4, b.y - 0.25, b.z + 0.48), V3(0.25, -0.3, 0.7)], 0.025);
      E('micTip', root, 0.23, -0.3, 0.71, 0.07, 0.06, 0.06);
    }
  }
  // headband: follows the skull in the plane z = zb, just its own thickness above it, down to the cup tops
  const [L, Rt] = tops, zb = c.zb ?? -0.27, bandR = c.bandR || 0.04;
  const k = Math.sqrt(1 - (zb / HA[2]) ** 2), ax = HA[0] * k, by = HA[1] * k;
  const arc = (lift, a0, n) => {
    const off = (c.pad ? c.pad * 1.6 : 0) + bandR + 0.012 + lift;
    const aE = Math.asin(Math.min(0.98, Math.max(0.2, (Math.min(L.y, Rt.y) + 0.06) / (by + off))));
    const pts = a0 ? [] : [L.clone()];
    for (let i = 0; i <= n; i++) { const a = Math.PI - aE - i / n * (Math.PI - 2 * aE);
      if (!a0 || (a >= a0 && a <= Math.PI - a0)) pts.push(V3(Math.cos(a) * (ax + off), Math.sin(a) * (by + off), zb)); }
    if (!a0) pts.push(Rt.clone());
    return pts;
  };
  if (c.band === 'double') {
    for (const dz of [-0.04, 0.04]) tube('band', arc(0, 0, 24).map(p => p.setZ(p.z + dz)), bandR * 0.6);
    for (const p of arc(0, 0.5, 6)) put(cylGeo(bandR * 0.5, bandR * 0.5, 0.1, 8), 'accent', root, p.x, p.y, p.z).rotation.x = Math.PI / 2;
  } else if (c.band === 'knit') arc(0, 0, 40).forEach((p, i) => E(i % 2 ? 'band' : 'band2', root, p.x, p.y, p.z, 0.05, 0.05, 0.05));
  else tube('band', arc(0, 0, 24), bandR);
  if (c.pad) {
    const lift = -(bandR + c.pad * 0.6);
    tube('pad', arc(lift, 0.55, 24), c.pad);
    tube('seam', arc(lift, 0.6, 24).map(p => p.setZ(p.z + c.pad * 0.95)), 0.008);
  }
  if (c.catEars) { const A = arc(0, 0, 24);
    for (const s of [-1, 1]) { const p = A[s < 0 ? 9 : A.length - 10];
      put(cylGeo(0, 0.11, 0.2, 20), 'band', root, p.x, p.y + 0.08, p.z, 1, 1, 0.5).rotation.z = -s * 0.35;
      put(cylGeo(0, 0.06, 0.12, 20), 'logo', root, p.x - s * 0.005, p.y + 0.07, p.z + 0.04, 1, 1, 0.4).rotation.z = -s * 0.35; } }
  return root;
}
function setPhones(id){
  const c = PHONES.find(p => p.id === id) || PHONES[0];
  if (!c) return;
  if (!phoneModels.has(c.id)) phoneModels.set(c.id, buildPhones(c));
  phoneId = c.id;
  phoneModels.forEach((g, k) => { g.visible = k === phoneId; });
}
setPhones(PHONES[0] && PHONES[0].id);

// whiskers
[-1, 1].forEach(s => { for (let i = 0; i < 3; i++) {
  const piv = new THREE.Group(); head.add(piv);
  const pts = new THREE.QuadraticBezierCurve3(V3(0, 0, 0), V3(s * 0.24, 0.005, 0), V3(s * 0.44, -0.075, 0)).getPoints(14);
  piv.add(new THREE.Mesh(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts.slice(0, 7)), 8, 0.008, 5), M.whisker));
  piv.add(new THREE.Mesh(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts.slice(6)), 10, 0.008, 5), M.whiskerOut));
  const x = s * 0.4, y = P.eyeY * 0.35 - 0.2 + P.whiskY - i * 0.085;
  const z = HA[2] * Math.sqrt(Math.max(0.03, 1 - (x / HA[0]) ** 2 - (y / HA[1]) ** 2));
  piv.position.set(x, y, z + 0.008);
  piv.rotation.set(0, -s * 0.52, s * (0.2 - i * 0.2));
  piv.scale.setScalar(0.78);
} });

// tube with a rounded tip (legs, tail)
const TS = 48, TR = 14, TCAP = 5, TROWS = TS + 1 + TCAP;
function tubeMesh(mat, order){
  const g = new THREE.BufferGeometry(), idx = [];
  g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(TROWS * TR * 3), 3));
  for (let i = 0; i < TROWS - 1; i++) for (let j = 0; j < TR; j++) {
    const a = i * TR + j, b = i * TR + (j + 1) % TR;
    idx.push(a, b, a + TR, b, b + TR, a + TR);
  }
  g.setIndex(idx);
  const m = new THREE.Mesh(g, mat); m.frustumCulled = false; m.renderOrder = order;
  return m;
}
const _p = V3(0, 0, 0), _t = V3(0, 0, 0), _n = V3(0, 0, 0), _b = V3(0, 0, 0);
function shapeTube(mesh, curve, radius, ref){
  const attr = mesh.geometry.attributes.position; let k = 0, endR = 0;
  for (let i = 0; i < TROWS; i++) {
    let r;
    if (i <= TS) { const u = i / TS; curve.getPoint(u, _p); curve.getTangent(u, _t); r = radius(u); if (i === TS) endR = r; }
    else { const a = (i - TS) / TCAP * Math.PI / 2; curve.getPoint(1, _p); curve.getTangent(1, _t); _p.addScaledVector(_t, endR * Math.sin(a)); r = endR * Math.cos(a); }
    _n.copy(ref).addScaledVector(_t, -ref.dot(_t)).normalize(); _b.crossVectors(_t, _n);
    for (let j = 0; j < TR; j++) {
      const a = j / TR * Math.PI * 2, c = Math.cos(a) * r, s = Math.sin(a) * r;
      attr.setXYZ(k++, _p.x + _n.x * c + _b.x * s, _p.y + _n.y * c + _b.y * s, _p.z + _n.z * c + _b.z * s);
    }
  }
  attr.needsUpdate = true;
}

// tail
const TAIL_UP = [V3(0.3,0.36,-0.75), V3(0.82,0.2,-0.64), V3(1.16,0.3,-0.5), V3(1.3,0.58,-0.42), V3(1.46,0.8,-0.37), V3(1.66,0.87,-0.35)];
const TAIL_DOWN = [V3(0.3,0.36,-0.75), V3(0.84,0.15,-0.62), V3(1.22,0.12,-0.42), V3(1.44,0.12,-0.1), V3(1.46,0.12,0.26), V3(1.3,0.12,0.52)];
const tailCurve = new THREE.CatmullRomCurve3(TAIL_UP.map(v => v.clone()), false, 'catmullrom', 0.5);
const tail = tubeMesh(M.tail, 1); root.add(tail);
tail.geometry.setAttribute('color', new THREE.BufferAttribute(new Float32Array(TROWS * TR * 3), 3));
const Z_AXIS = V3(0, 0, 1), X_AXIS = V3(1, 0, 0);
let tailK = -1;
function shapeTail(k){
  if (Math.abs(k - tailK) < 0.002) return; tailK = k;
  const e = k * k * (3 - 2 * k);
  tailCurve.points.forEach((p, i) => p.lerpVectors(TAIL_UP[i], TAIL_DOWN[i], e));
  shapeTube(tail, tailCurve, u => 0.16 * P.tailThick * (1 + 0.7 * (1 - smooth(0, 0.16, u)) ** 2), Z_AXIS);
}
shapeTail(0);

// front legs
const SHOULDER = { L:V3(-0.25, 1.5 * P.bodyH, 0.19), R:V3(0.25, 1.5 * P.bodyH, 0.19) };
const REST = { L:V3(-0.23 * P.legGap, 0.11, 0.76), R:V3(0.23 * P.legGap, 0.11, 0.76) };              // sitting upright
const UP   = { L:V3(-0.46 * P.legGap, 1.1 * P.bodyH, 0.9), R:V3(0.46 * P.legGap, 1.1 * P.bodyH, 0.9) }; // paw raised
const LEG_R = 0.16 * P.legThick;
const legR = (u) => LEG_R * lerp(1.6, 0.8, smooth(0, 0.8, u));
let rimExtra = 0.03;
const rimR = (u) => legR(u) + rimExtra * smooth(0.3, 0.6, u);   // gray rim appears below the chest
const paws = {};
for (const side of ['L', 'R']) {
  const rim = tubeMesh(M.line, 1), core = tubeMesh(M.leg, 2);
  core.geometry.setAttribute('color', new THREE.BufferAttribute(new Float32Array(TROWS * TR * 3), 3));
  const cap = ellipsoid(M.fur, 1, 1, 1);
  scene.add(rim, core, cap);
  const footMat = basic('#f8f6ef'); M['paw' + side] = footMat;
  const foot = makeFoot(scene, footMat);
  paws[side] = { side, rim, core, cap, foot, pos:REST[side].clone(), from:V3(0, 0, 0), to:REST[side].clone(),
    tapAt:-1e9, landed:true, key:null, held:false, mode:'rest' };
}
const legCurve = new THREE.QuadraticBezierCurve3(V3(0, 0, 0), V3(0, 0, 0), V3(0, 0, 0));
const _end = V3(0, 0, 0);
function shapeLeg(p, sh){
  const s = p.side === 'L' ? -1 : 1;
  _end.copy(p.pos); _end.y += 0.05 * P.footSize; _end.z -= 0.1 * P.footSize;
  p.foot.position.copy(p.pos);
  const dx = _end.x - sh.x, dz = _end.z - sh.z, h = sh.y - _end.y, f = clamp(1 - h / 1.25, 0, 1), d = Math.hypot(dx, dz);
  legCurve.v0.copy(sh); legCurve.v2.copy(_end);
  legCurve.v1.set(sh.x + dx * 0.5 + s * (0.1 * f + 0.04 * d), _end.y + h * (0.5 - 0.35 * f) + 0.16 * d, sh.z + dz * 0.5 + 0.08 + 0.45 * f + 0.1 * d);
  const far = smooth(0.6, 1, d), up = smooth(0.25, 0.7, p.pos.y);
  const rimFoot = p.foot.children[0];
  rimFoot.position.set(0, -0.012 - 0.024 * up, 0.022 * (1 - up));
  rimFoot.scale.set(0.216 - 0.01 * up, 0.118, 0.325 - 0.01 * up);
  legCurve.v1.z = lerp(Math.max(legCurve.v1.z, _end.z + 0.32), legCurve.v1.z, Math.max(far, up));
  rimExtra = lerp(0.03, 0.013, Math.max(far, up));
  shapeTube(p.rim, legCurve, rimR, X_AXIS);
  shapeTube(p.core, legCurve, legR, X_AXIS);
  p.cap.position.copy(sh); p.cap.scale.setScalar(legR(0) * 1.02);
}

/* ---------- Color ---------- */
// patterns are painted onto the body and head textures (as in the reference)
const TEX = 256;
function canvasTex(){ const c = document.createElement('canvas'); c.width = c.height = TEX; return { g:c.getContext('2d'), t:new THREE.CanvasTexture(c) }; }
const bodyTex = canvasTex(), headTex = canvasTex();
M.body.map = bodyTex.t; M.head.map = headTex.t;
function blob(g, u, v, w, h, color, rot = 0){
  g.fillStyle = color;
  for (const o of [-1, 0, 1]) { g.beginPath(); g.ellipse((u + o) * TEX, (1 - v) * TEX, w * TEX, h * TEX, rot, 0, 7); g.fill(); }
}
function stripe(g, u1, v1, u2, v2, w, color){
  g.fillStyle = color;
  for (const o of [-1, 0, 1]) {
    const x1 = (u1 + o) * TEX, y1 = (1 - v1) * TEX, x2 = (u2 + o) * TEX, y2 = (1 - v2) * TEX;
    const mx = (x1 + x2) / 2, my = (y1 + y2) / 2, d = Math.hypot(x2 - x1, y2 - y1);
    const nx = -(y2 - y1) / d * w * TEX, ny = (x2 - x1) / d * w * TEX;
    g.beginPath(); g.moveTo(x1, y1); g.quadraticCurveTo(mx + nx, my + ny, x2, y2); g.quadraticCurveTo(mx - nx * 0.9, my - ny * 0.9, x1, y1); g.fill();
  }
}
// patch with a wavy edge: ellipse + bumps around it (deterministic pseudo-random)
function mottle(g, u, v, w, h, color, seed){
  let x = seed * 9301 + 49297; const rnd = () => ((x = (x * 9301 + 49297) % 233280) / 233280);
  blob(g, u, v, w, h, color, rnd() - 0.5);
  const n = 7 + Math.floor(rnd() * 4);
  for (let i = 0; i < n; i++) {
    const a = i / n * Math.PI * 2 + rnd() * 0.6, r = 0.75 + rnd() * 0.35, k = 0.28 + rnd() * 0.3;
    blob(g, u + Math.cos(a) * w * r, v + Math.sin(a) * h * r, w * k, h * k, color);
  }
}
function paintCoat(c){
  const b = bodyTex.g, h = headTex.g, pat = c.pattern || '';
  for (const g of [b, h]) { g.fillStyle = c.fur; g.fillRect(0, 0, TEX, TEX); }
  if (pat === 'tabby') {
    for (const [y, len, dy] of [[0.2,0.17,0.05],[0.285,0.1,0.03],[0.37,0.19,0.06],[0.455,0.12,0.035],[0.54,0.16,0.05],[0.62,0.09,0.03]]) {
      stripe(b, 0.86, y + 0.02, 0.86 + len + 0.12, y - dy, 0.02, c.stripe);
      stripe(b, 0.64, y + 0.02, 0.64 - len - 0.12, y - dy, 0.02, c.stripe);
    }
    stripe(b, 0.75, 0.12, 0.75, 0.7, 0.02, c.stripe);
    stripe(h, 0.75, 0.35, 0.75, 0.85, 0.022, c.stripe);
    stripe(h, 0.68, 0.45, 0.62, 0.72, 0.016, c.stripe);
    stripe(h, 0.82, 0.45, 0.88, 0.72, 0.016, c.stripe);
  }
  if (pat === 'calico') {
    blob(b, 0.04, 0.42, 0.15, 0.2, c.patchA); blob(b, 0.56, 0.22, 0.13, 0.13, c.patchB);
    blob(b, 0.78, 0.5, 0.16, 0.22, c.patchB); blob(b, 0.5, 0.56, 0.1, 0.12, c.patchA);
    blob(h, 0.11, 0.7, 0.13, 0.24, c.patchA, 0.3); blob(h, 0.42, 0.72, 0.11, 0.22, c.patchB, -0.3); blob(h, 0.75, 0.5, 0.2, 0.3, c.patchB);
  }
  if (pat === 'tortie') {
    // u: body: 0.25 = front, toward 0 = right side (away from us); head: 0.25 = front, larger = right side
    const A = c.patchA, B = c.patchB;
    [[0.30,0.66,0.07,0.07,A],[0.25,0.60,0.05,0.05,A],[0.21,0.52,0.06,0.06,B],[0.26,0.47,0.04,0.05,B],[0.33,0.48,0.03,0.04,B],
     [0.08,0.66,0.05,0.09,A],[0.43,0.56,0.04,0.08,A],[0.12,0.44,0.02,0.03,B],[0.30,0.24,0.03,0.04,B],[0.16,0.27,0.03,0.04,B],
     [0.36,0.18,0.03,0.035,B],[0.20,0.12,0.03,0.035,A],[0.62,0.45,0.07,0.08,A],[0.80,0.30,0.06,0.07,B],[0.92,0.55,0.05,0.06,A]]
      .forEach(([u, v, w, hh, col], n) => mottle(b, u, v, w, hh, col, n + 1));
    [[0.335,0.60,0.06,0.10,A],[0.14,0.42,0.035,0.06,A],[0.46,0.50,0.02,0.03,B],[0.70,0.70,0.06,0.08,A]]
      .forEach(([u, v, w, hh, col], n) => mottle(h, u, v, w, hh, col, n + 40));
  }
  if (pat === 'points') {
    const col = new THREE.Color(c.mask), rgb = [col.r, col.g, col.b].map(x => Math.round(x * 255)).join(',');
    for (const o of [-1, 0, 1]) {
      h.save(); h.translate((0.25 + o) * TEX, (1 - 0.465) * TEX); h.scale(0.18 * TEX, 0.24 * TEX);
      const gr = h.createRadialGradient(0, 0, 0, 0, 0, 1);
      gr.addColorStop(0, `rgba(${rgb},1)`); gr.addColorStop(0.62, `rgba(${rgb},1)`); gr.addColorStop(1, `rgba(${rgb},0)`);
      h.fillStyle = gr; h.beginPath(); h.arc(0, 0, 1, 0, 7); h.fill(); h.restore();
    }
  }
  bodyTex.t.needsUpdate = headTex.t.needsUpdate = true;
}
// leg color: fur on top, fading to the "sock" color toward the bottom (for points)
const _c1 = new THREE.Color(), _c2 = new THREE.Color(), _c3 = new THREE.Color();
function paintLegs(c){
  _c1.set(c.fur); _c2.set(c.leg || c.fur);
  const [a, b] = c.legFade || [0.5, 0.5];
  for (const side of ['L', 'R']) {
    const attr = paws[side].core.geometry.attributes.color; let k = 0;
    for (let i = 0; i < TROWS; i++) {
      const u = i <= TS ? i / TS : 1, f = a === b ? (u < a ? 0 : 1) : smooth(a, b, u);
      _c3.copy(_c1).lerp(_c2, f);
      for (let j = 0; j < TR; j++) attr.setXYZ(k++, _c3.r, _c3.g, _c3.b);
    }
    attr.needsUpdate = true;
    paws[side].cap.material = M.fur;
  }
}
function applyCoat(){
  const c = coat;
  M.fur.color.set(c.fur);
  M.ear.color.set(c.ear || c.fur); M.inner.color.set(c.inner || c.ear || c.fur); 
  M.patch.color.set(c.patch); M.eye.color.set(c.eye); M.line.color.set(c.line); M.shut.color.set(c.shut || c.line);
  M.whisker.color.set(c.whisker || '#f4f4ee'); M.whiskerOut.color.set(c.whiskerOut || c.whisker || '#f4f4ee');
  M.pawL.color.set(c.pawL || c.patch); M.pawR.color.set(c.pawR || c.patch);
  { // tail: color + a different tip
    const attr = tail.geometry.attributes.color; _c1.set(c.tail || c.fur); _c2.set(c.tailTip || c.tail || c.fur); let k = 0;
    for (let i = 0; i < TROWS; i++) { const u = i <= TS ? i / TS : 1; _c3.copy(_c1).lerp(_c2, u > 0.86 ? 1 : 0); for (let j = 0; j < TR; j++) attr.setXYZ(k++, _c3.r, _c3.g, _c3.b); }
    attr.needsUpdate = true;
  }
  paintCoat(c); paintLegs(c);
}

/* ---------- State ---------- */
const STRIKE_UP = 30, STRIKE_DOWN = 46, STRIKE = STRIKE_UP + STRIKE_DOWN;   // ms: raise paw / strike
const LOUD = 0.5, BEAT_MS = 556, PHONES_S = 0.9;   // music: level from which it counts as loud; sway tempo (108 bpm); seconds to put headphones on/off
const SLEEP_MS = opts.sleepMs || 25000;
const now0 = performance.now();
const st = {
  last:now0, lastKey:-1e9, lastMouse:-1e9, lastInput:now0, sleepAt:0,
  down:new Map(), lastSide:'L', fwd:0, fwdGoal:0.14, sx:0, mouseLean:0, turn:0, nod:0, tilt:0, lid:0,
  blinkAt:now0 + 2500, blinkUntil:0, gazeX:0, gazeY:0, pointer:null, pointerAt:-1e9, phase:0,
  mouseDown:false, wigX:0, wigZ:0, lastWheel:-1e9, wheelAt:-1e9, wheelDir:1, pet:false, petUntil:0,
  tailDown:0, pupil:1, thump:0, chips:[], earAt:-1e9, act:null, actUntil:0, nextAct:now0 + 6000,
  music:false, musicLevel:0, hp:0, ph:0, dance:0, swayPh:0,
};
const isSleeping = (t) => st.sleepAt && t > st.sleepAt;
function wake(t){
  if (st.sleepAt) { st.sleepAt = 0; st.blinkUntil = t + 320; }
  st.lastInput = t;
}

/* ---------- Paws: striking a key ---------- */
function land(p, t){
  p.landed = true; st.thump = 1;
  const k = p.key; p.key = null;
  if (!k) return;
  k.glow = 1;
  spawnChip(k, t, p.text);
}
function strike(side, k, t, text){
  const p = paws[side];
  if (!p.landed) land(p, t);
  if (p.mode === 'up') p.pos.copy(UP[side]);
  p.from.copy(p.pos);
  p.to.set(k.x, 0.29, k.z);
  p.tapAt = p.mode === 'up' ? t - STRIKE_UP : t;   // from the raised position, go straight down
  p.landed = false; p.key = k; p.text = text; p.mode = 'key';
  st.lastKey = t; st.lastSide = side;
}
// what exactly was typed, respecting language/layout
const typed = new Map();   // code -> last character this key produced
let layoutMap = null;
if (navigator.keyboard && navigator.keyboard.getLayoutMap) {
  const refresh = () => navigator.keyboard.getLayoutMap().then(m => { layoutMap = m; }).catch(() => {});
  refresh(); addEventListener('focus', refresh);
}
function keyText(code, key){
  if (key && [...key].length === 1 && key !== ' ') { typed.set(code, key); return key.toLocaleUpperCase(); }
  const k = keys.get(code);
  if (key === undefined) {             // click on a drawn key
    const ch = typed.get(code) || (layoutMap && layoutMap.get(code));
    if (ch && [...ch].length === 1) return ch.toLocaleUpperCase();
  }
  return k ? k.label : '';
}
function press(code, t = performance.now(), key){
  if (st.down.has(code)) return;
  wake(t);
  const k = keys.get(code);
  if (!k) return;
  const side = code === 'Space' ? (st.lastSide === 'L' ? 'R' : 'L') : pawFor(code);
  st.down.set(code, side);
  k.down = true;
  strike(side, k, t, keyText(code, key));
  paws[side].held = true;
}
function release(code){
  const side = st.down.get(code);
  if (!side) return;
  st.down.delete(code);
  const k = keys.get(code); if (k) k.down = false;
  if (![...st.down.values()].includes(side)) paws[side].held = false;
  const t = performance.now();
  st.chips.forEach(c => { if (c.code === code && !c.gone) c.gone = t; });
}
function releaseAll(){ [...st.down.keys()].forEach(release); st.mouseDown = false; st.pet = false; }

function spawnChip(k, t, text){
  const el = document.createElement('div');
  el.className = 'kchip'; el.textContent = text || k.label;
  stage.appendChild(el);
  st.chips.push({ el, k, code:k.code, born:t, gone:k.down ? 0 : t + 160 });
}


const ray = new THREE.Raycaster(), ndc = new THREE.Vector2();
function hit(e, objs){
  const r = renderer.domElement.getBoundingClientRect();
  ndc.set((e.clientX - r.left) / r.width * 2 - 1, -((e.clientY - r.top) / r.height * 2 - 1));
  ray.setFromCamera(ndc, camera);
  return ray.intersectObjects(objs, true);
}

const zzz = document.createElement('div'); zzz.className = 'zzz'; zzz.innerHTML = '<span>Z</span><span>Z</span><span>Z</span>'; stage.appendChild(zzz);
let nextHeart = 0;

/* ---------- Frame ---------- */
const _v = V3(0, 0, 0), _hs = V3(0, 0, 0), _sh = V3(0, 0, 0), _m = V3(0, 0, 0), _chip = V3(0, 0, 0);
function toScreen(v, w, h){ _v.copy(v).project(camera); return { x:(_v.x + 1) / 2 * w, y:(1 - _v.y) / 2 * h }; }

/* ---------- Frame rate ----------
   Active (typing, mouse, petting, letters): every display frame; idle: 30 fps; asleep: 10 fps
   (dt is clamped to 0.12 s, so motion keeps the correct speed even at 10 fps). Hidden window: paused. */
const FPS_IDLE = 30, FPS_SLEEP = 10;
let pending = 0, timer = 0, paused = false;   // pending: 0 = nothing, 1 = rAF, 2 = timer
function schedule(delay){
  if (paused || document.hidden) return;
  if (delay > 4) { pending = 2; timer = setTimeout(() => { timer = 0; pending = 1; requestAnimationFrame(frame); }, delay); }
  else { pending = 1; requestAnimationFrame(frame); }
}
// input during the slow mode: draw right away instead of waiting for the timer
function kick(){
  if (pending === 2) { clearTimeout(timer); timer = 0; pending = 1; requestAnimationFrame(frame); }
  else if (!pending) schedule(0);
}
function setPaused(v){
  paused = !!v;
  if (paused) { if (timer) clearTimeout(timer); timer = 0; if (pending === 2) pending = 0; }
  else { st.last = performance.now(); kick(); }   // reset st.last so there is no jump after a pause
}
document.addEventListener('visibilitychange', () => { if (!document.hidden) { st.last = performance.now(); kick(); } });

function frame(){
  pending = 0;
  if (paused || document.hidden) return;
  const t = performance.now();
  const dtRaw = Math.min(1, (t - st.last) / 1000), dt = Math.min(0.12, dtRaw); st.last = t;
  const ease = (k) => 1 - Math.exp(-dt * k);

  const loud = st.music && st.musicLevel >= LOUD;
  if (loud && !st.sleepAt) st.lastInput = t;        // loud music keeps the cat awake (it does not wake it up)
  if (!st.sleepAt && t - st.lastInput > SLEEP_MS) st.sleepAt = t;
  const sleeping = isSleeping(t);
  const typing = t - st.lastKey < 900;              // still typing: keep the paws raised
  const recentKey = t - st.lastKey < 1000;
  const recentTyping = t - st.lastKey < 3000;
  // a manually started action (act) is not interrupted by mouse movement, only by typing, sleep or petting
  const forced = st.act && st.actForced && t < st.actUntil && st.lastKey < st.actAt;
  const mouseActive = t - st.lastMouse < 1600 && !sleeping && !forced;
  const leanToMouse = t - st.lastMouse < 2200 && st.lastMouse > st.lastKey && !sleeping && !forced;
  const petting = st.pet || t < st.petUntil;

  // music: headphones while it plays; when it is loud and nobody is typing, the cat sways to it
  const dancing = loud && !recentTyping && !sleeping && !petting && !leanToMouse && !forced && st.down.size === 0;
  st.hp += ((st.music ? 1 : 0) - st.hp) * ease(4);
  st.dance += ((dancing ? 1 : 0) - st.dance) * ease(2.5);
  if (st.music || st.dance > 0.001) { st.swayPh += dt * Math.PI * 1000 / BEAT_MS; if (st.swayPh > Math.PI * 2) st.swayPh -= Math.PI * 2; }
  const groove = st.dance * (0.75 + 0.5 * clamp((st.musicLevel - LOUD) / (1 - LOUD), 0, 1));
  const swing = Math.sin(st.swayPh), sway = swing * groove, bob = Math.abs(swing) ** 3 * groove;
  // taking them off: the cups spread apart, then the headphones lift a little and fade (putting on = the reverse)
  st.ph = clamp(st.ph + (st.music ? dt : -dt) / PHONES_S, 0, 1);
  { const q = 1 - st.ph, out3 = (x) => 1 - (1 - x) ** 3, io3 = (x) => x < 0.5 ? 4 * x ** 3 : 1 - (2 - 2 * x) ** 3 / 2;
    const spread = out3(clamp(q / 0.45, 0, 1)), lift = io3(clamp((q - 0.3) / 0.7, 0, 1)), a = 1 - clamp((q - 0.55) / 0.45, 0, 1);
    phones.visible = st.ph > 0.01;
    phones.position.set(0, lift * 0.25, 0);
    phones.scale.set(1 + spread * 0.28, 1 + spread * 0.06, 1 + spread * 0.1);
    for (const m of phoneMats) { m.transparent = a < 0.999; m.opacity = a; } }

  // the mouse moves
  st.wigX *= Math.exp(-dt * 5); st.wigZ *= Math.exp(-dt * 5);
  mouse.position.set(MOUSE_AT.x + Math.min(st.wigX, 0.05), 0, MOUSE_AT.z + st.wigZ);
  mBtnL.visible = st.mouseDown && mouseActive;
  { const wheeling = t - st.lastWheel < 260;
    mWheel.scale.set(1, wheeling ? 1.4 : 1, 1);
    mWheel.rotation.x = wheeling ? Math.sin(clamp((t - st.wheelAt) / 170, 0, 1) * Math.PI) * 0.4 * st.wheelDir : 0; }

  // keys
  keys.forEach(k => {
    if (!k.down && k.glow > 0) k.glow = Math.max(0, k.glow - dt * 5);
    k.mesh.position.y = 0.145 - (k.down ? 0.045 : 0);
    k.mesh.material.color.copy(k.base).lerp(M.eye.color, k.glow);
  });

  // breathing
  st.phase += dt * (sleeping ? 0.9 : 1.7);
  const breathe = Math.sin(st.phase);
  st.thump *= Math.exp(-dt * 13);

  // lean forward while typing and shift the body toward the mouse
  let reach = 0;
  for (const s of ['L', 'R']) { const p = paws[s]; if (p.held || t - p.tapAt < 260) reach = Math.max(reach, p.to.z); }
  if (reach) st.fwdGoal = clamp(0.14 + (reach - Z0) * 0.32, 0.14, 0.42);
  st.fwd += ((sleeping ? 0 : leanToMouse ? 0.2 : typing ? st.fwdGoal : 0) - st.fwd) * ease(7);
  st.mouseLean += ((leanToMouse ? 1 : 0) - st.mouseLean) * ease(6);
  const pawShift = (paws.L.pos.z > 0.86 ? paws.L.pos.x - REST.L.x : 0) + (paws.R.pos.z > 0.86 ? paws.R.pos.x - REST.R.x : 0);
  st.sx += (clamp(pawShift * 0.13, -0.2, 0.2) - st.mouseLean * 0.24 - st.sx) * ease(9);
  const sx = st.sx + st.thump * 0.012 * (st.lastSide === 'L' ? -1 : 1) + sway * 0.07, fwd = st.fwd;
  shear.matrix.set(1, sx, 0, 0, 0, 1 - fwd * fwd * 0.35, 0, 0, 0, fwd, 1, 0, 0, 0, 0, 1);
  bodyGroup.scale.set(P.bodyW * (1 + breathe * 0.012), P.bodyH * (1 + breathe * 0.012 - st.thump * 0.012 - bob * 0.015), 1 + breathe * 0.02);

  // tail
  st.tailDown += ((sleeping ? 1 : 0) - st.tailDown) * ease(2.6);
  shapeTail(st.tailDown < 0.003 ? 0 : st.tailDown > 0.997 ? 1 : st.tailDown);
  tail.rotation.z = Math.sin(t / 900) * 0.05 * (1 - st.tailDown) + (recentKey ? Math.sin(t / 160) * 0.02 : 0)
    + swing * 0.05 * st.hp * (1 - st.tailDown) + sway * 0.06;   // taps the tail to the music

  // head: where it looks
  // random actions when nothing is happening: glance aside, tilt the head, twitch an ear, stare
  const calm = !recentTyping && !sleeping && !petting && !leanToMouse && !dancing;
  if (calm && t > st.nextAct) {
    const ACTS = ['lookL', 'lookR', 'tilt', 'ear', 'ear', 'lick', 'lick', 'stare', 'stare'];
    st.act = ACTS[Math.floor(Math.random() * ACTS.length)];
    st.actUntil = t + ({ ear:420, lick:3200, stare:4200 }[st.act] || 1700);
    st.nextAct = t + rand(6000, 14000);
    if (st.act === 'ear') st.earAt = t;
  }
  if (st.act && (t > st.actUntil || !calm)) { st.act = null; st.actForced = false; }
  const lick = st.act === 'lick';                        // licking its paw
  const lickBob = Math.sin(t / 140);

  // where the head looks: as in the reference, relative to the head's position on screen
  const p = st.pointer;
  head.getWorldPosition(_hs).project(camera);           // head position from the previous frame
  const limit = (x, y, m) => { const d = Math.hypot(x, y); if (d <= m) return [x, y]; const k = (m + (1 - m) * (1 - Math.exp(-(d - m) / 4))) / d; return [x * k, y * k]; };
  const follow = leanToMouse && p;                       // reaching for the mouse: follows the cursor
  const [gx, gy] = follow ? limit((p.x - _hs.x) * 2.2, (p.y + _hs.y) * 2.2, 0.8) : p ? limit(p.x * 1.2, p.y * 1.3, 0.8) : [0, 0];
  const idleStare = !sleeping && !recentTyping && !petting && !leanToMouse && !dancing && (st.act === 'stare' || (!st.act && t - Math.max(st.lastMouse, st.lastKey) > 9000));
  const turn = sleeping || idleStare ? 0
    : follow ? gx * 0.4
    : leanToMouse ? -0.36
    : recentKey ? (st.lastSide === 'L' ? -0.3 : 0.3)
    : st.act === 'lookL' ? -0.45 : st.act === 'lookR' ? 0.45 : lick ? 0
    : p && !recentTyping ? gx * 0.22 : 0;
  const nod = sleeping ? 0.5 : idleStare ? -0.03 : petting ? -0.12 : lick ? 0.34 + lickBob * 0.09 : recentKey ? 0.3
    : follow ? clamp(gy * 0.4, -0.28, 0.4)
    : leanToMouse ? 0.22
    : p && !recentTyping ? clamp(gy * 0.2, -0.16, 0.2) : 0;
  const tilt = sleeping ? 0.16 : lick ? -0.12 : st.act === 'tilt' ? 0.2 : petting ? Math.sin(t / 330) * 0.06 - 0.1 : 0;
  st.turn += (turn - st.turn) * ease(7);
  st.nod += (nod - st.nod) * ease(6);
  st.tilt += (tilt - st.tilt) * ease(5);
  const earWiggle = t - st.earAt < 420 ? Math.sin((t - st.earAt) / 420 * Math.PI * 2) * 0.28 : 0;
  ears[0].rotation.z = 0.24 + earWiggle + bob * 0.08; ears[1].rotation.z = -0.24 - earWiggle * 0.5 - bob * 0.08;

  head.rotation.set(st.nod + st.thump * 0.05 + bob * 0.12, st.turn + sway * 0.1, st.tilt - sway * 0.16);
  const hy = 2.3 * P.bodyH + P.headY + breathe * 0.018 - (sleeping ? 0.14 : 0) - st.thump * 0.02 - bob * 0.025;
  headAnchor.matrix.set(1, -sx, 0, sx * hy, 0, 1, 0, 0, 0, -fwd, 1, fwd * hy, 0, 0, 0, 1);
  head.position.set(0, hy, 0.1 - fwd * 0.5);

  // eyes, blinking, pupils
  if (dtRaw > 0.4) st.blinkAt = t + rand(1500, 3000);
  if (t > st.blinkAt) { st.blinkUntil = t + 130; st.blinkAt = t + rand(2600, 5600); }
  const shut = sleeping || petting || lick || t < st.blinkUntil ? 1 : 0.3 * st.dance;   // dancing: eyes half closed
  st.lid += (shut - st.lid) * (1 - Math.exp(-dtRaw * (shut > st.lid ? 34 : 16)));
  const gazeX = idleStare ? 0 : follow ? gx : leanToMouse ? -0.8 : recentKey ? (st.lastSide === 'L' ? -0.5 : 0.5) : p ? gx : 0;
  const gazeY = idleStare ? 0 : follow ? gy : recentKey || leanToMouse ? 1 : p ? gy : 0;
  st.gazeX += (gazeX - st.gazeX) * ease(9); st.gazeY += (gazeY - st.gazeY) * ease(9);
  const near = p && !sleeping ? 1 - smooth(0.25, 1.6, Math.hypot(p.x - _hs.x, p.y + _hs.y)) : 0;
  st.pupil += ((sleeping ? 1 : idleStare ? 1.5 : 0.85 + 0.6 * near) - st.pupil) * ease(4);
  const spread = 0.37 * P.eyeSpread, rx = 0.205 * P.eyeSize, ry0 = rx * 0.74, lid = st.lid, closed = lid > 0.7;
  for (const e of eyes) {
    const ry = ry0 * lerp(1, 0.3, smooth(0, 0.8, lid));
    const cy = P.eyeY + (ry * 0.7 - ry0) * smooth(0.35, 0.7, lid);
    e.iris.material = closed ? M.shut : M.eye;
    placeDecal(e.iris, e.s * spread, cy, rx * (closed ? 0.92 : 1), ry, e.s * P.eyeTilt, 0.008);
    const pr = rx * 0.3 * (recentKey ? 1.25 : 1) * st.pupil;
    const ox = clamp(st.gazeX * rx * 0.42, -(rx * 0.9 - pr), rx * 0.9 - pr);
    const room = ry * Math.sqrt(Math.max(0, 1 - ((Math.abs(ox) + pr * 0.7) / rx) ** 2));
    const pry = Math.min(rx * 0.62, room * 0.68);
    const oy = clamp(-st.gazeY * ry0 * 0.34, -(room - pry), room - pry);
    e.pupil.visible = lid < 0.45;
    placeDecal(e.pupil, e.s * spread + ox, cy + oy, pr, pry, e.s * P.eyeTilt * 0.5, 0.013);
  }

  // paws
  let licking = false;
  for (const side of ['L', 'R']) {
    const pw = paws[side], since = t - pw.tapAt;
    if (since < STRIKE) {
      // raise the paw and strike the key
      const e = 1 - Math.pow(1 - Math.min(1, since / 60), 3);
      pw.pos.lerpVectors(pw.from, pw.to, e);
      const peak = Math.max(pw.from.y, pw.to.y + 0.7);
      pw.pos.y = since < STRIKE_UP ? lerp(pw.from.y, peak, since / STRIKE_UP) : lerp(peak, pw.to.y - 0.03, ((since - STRIKE_UP) / STRIKE_DOWN) ** 2);
    } else {
      if (!pw.landed) land(pw, t);
      if (pw.held) {
        pw.pos.x += (pw.to.x - pw.pos.x) * ease(30); pw.pos.z += (pw.to.z - pw.pos.z) * ease(30); pw.pos.y += (pw.to.y - 0.04 - pw.pos.y) * ease(30);
      } else if (side === 'L' && mouseActive && since > STRIKE + 110) {
        // reaching for the mouse
        pw.mode = 'mouse';
        _m.copy(mouse.position); _m.y = 0.3 - (st.mouseDown ? 0.05 : 0); _m.z += 0.02;
        if (t - st.lastWheel < 420) {
          const k = clamp((t - st.wheelAt) / 170, 0, 1);
          _m.y = 0.34 - 0.045 * Math.sin(Math.PI * k); _m.z += 0.04 + st.wheelDir * lerp(0.015, -0.015, k);
          pw.pos.lerp(_m, ease(30));
        } else pw.pos.lerp(_m, ease(16));
      } else if (lick && side === 'R' && since > STRIKE + 110) {
        // brings the right paw to the mouth
        pw.mode = 'lick';
        head.getWorldPosition(_m);
        _m.x += 0.06; _m.y += -0.56 * P.headSize - lickBob * 0.05; _m.z += 0.66 * P.headSize;
        pw.pos.lerp(_m, ease(12));
        licking = pw.pos.distanceTo(_m) < 0.12;
      } else if (since > STRIKE + 110) {
        // between strikes the paw stays raised to the chest, then the cat sits upright
        pw.mode = typing ? 'up' : 'rest';
        let target = REST[side];
        if (typing) { target = _m.copy(UP[side]); target.z += fwd * 0.6; }
        else if (st.dance > 0.01) { target = _m.copy(REST[side]); target.y += Math.max(0, swing * (side === 'L' ? 1 : -1)) * 0.07 * groove; }   // taps its paws
        pw.pos.lerp(target, ease(typing ? 20 : 9));
        if (typing) pw.pos.y += Math.sin(t / 240 + (side === 'L' ? 0 : 1.8)) * 0.004;
      }
    }
    _sh.copy(SHOULDER[side]);
    _sh.x += sx * _sh.y; _sh.z += fwd * _sh.y;
    _sh.y = _sh.y * (1 - fwd * fwd * 0.35) + breathe * 0.02;
    shapeLeg(pw, _sh);
  }

  // tongue
  tongue.visible = lick && licking;
  if (tongue.visible) { const th = 0.075 + 0.03 * Math.max(0, -lickBob); tongue.position.set(0.02, -0.32 - th, 0.64); tongue.scale.set(0.05, th, 0.035); }

  // size
  const w = stage.clientWidth, h = stage.clientHeight, pr = renderer.getPixelRatio();
  if (renderer.domElement.width !== Math.round(w * pr) || renderer.domElement.height !== Math.round(h * pr)) {
    renderer.setSize(w, h, false);
    camera.aspect = w / h; camera.fov = (w / h < 1 ? 27 : 23) * (opts.zoom || 1); camera.updateProjectionMatrix();
  }
  renderFrame();

  // sleep
  zzz.style.display = sleeping ? 'block' : 'none';
  if (sleeping) { head.getWorldPosition(_v); _v.x += 0.5; _v.y += 0.5; const s = toScreen(_v, w, h); zzz.style.left = s.x + 'px'; zzz.style.top = s.y + 'px'; }
  // hearts when being petted
  if (st.pet && t > nextHeart) {
    nextHeart = t + 420;
    head.getWorldPosition(_v); _v.x += rand(-0.6, 0.6); _v.y += 0.6;
    const s = toScreen(_v, w, h), el = document.createElement('div');
    el.className = 'heart'; el.textContent = '♥'; el.style.left = s.x + 'px'; el.style.top = s.y + 'px';
    stage.appendChild(el);
    requestAnimationFrame(() => { el.style.transform = 'translateY(-50px)'; el.style.opacity = '0'; });
    setTimeout(() => el.remove(), 1300);
  }
  // letters above the keys
  st.chips = st.chips.filter(c => {
    if (!c.gone && !st.down.has(c.code) && t - c.born > 300) c.gone = t;
    const f = c.gone ? Math.max(0, (t - c.gone) / 240) : 0;
    if (f >= 1) { c.el.remove(); return false; }
    const s = toScreen(_chip.set(c.k.x, 0.75, c.k.z), w, h);
    c.el.style.left = s.x + 'px'; c.el.style.top = s.y - f * 8 + 'px';
    c.el.style.opacity = String(Math.min(1, (t - c.born) / 80) * (1 - f));
    return true;
  });
  const busy = recentTyping || t - st.lastMouse < 2200 || t - st.lastInput < 1500 || petting || forced || st.dance > 0.01 || (st.hp > 0.002 && st.hp < 0.998) || (st.ph > 0 && st.ph < 1)
    || st.down.size > 0 || st.chips.length > 0;
  const fps = busy ? 0 : sleeping ? FPS_SLEEP : FPS_IDLE;
  schedule(fps ? 1000 / fps - (performance.now() - t) : 0);
}

/* ---------- API for external input ---------- */
let virtKey = null;
function setCoat(c){
  if (typeof c === 'string') c = COATS.find(x => x.id === c) || COATS[0];
  coat = c; applyCoat();
}
applyCoat();
schedule(0);
return {
  coats: COATS,
  setCoat,
  // outline: { on, color, width (px) }
  setOutline(o){ if ('on' in o) outline.on = !!o.on; if (o.color) outline.color.set(o.color); if (o.width) outline.width = clamp(+o.width, 0.5, 6); },
  getCoat: () => coat,
  // keyboard: code = KeyboardEvent.code, text = what was typed (respecting the layout)
  keyDown(code, text){ const t = performance.now(); if (st.down.has(code)) { wake(t); return; } press(code, t, text); kick(); },
  keyUp(code){ release(code); kick(); },
  releaseAll,
  // cursor in scene coordinates: x, y from -1 to 1 (null = no cursor)
  pointer(x, y){ if (x == null) { st.pointer = null; return; } st.pointer = { x, y }; st.pointerAt = performance.now(); },
  // mouse moved by dx, dy pixels
  mouseMoved(dx, dy){
    if (Math.abs(dx) + Math.abs(dy) <= 2) return;
    const t = performance.now(); wake(t); st.lastMouse = t;
    st.wigX = clamp(st.wigX + dx * 0.004, -0.16, 0.16);
    st.wigZ = clamp(st.wigZ + dy * 0.004, -0.12, 0.12);
    kick();
  },
  mouseButton(down){ const t = performance.now(); if (down) wake(t); st.mouseDown = down; st.lastMouse = t; kick(); },
  wheel(dir){
    if (!dir) return;
    const t = performance.now(); dir = Math.sign(dir);
    wake(t); st.lastMouse = t; st.lastWheel = t;
    if (t - st.wheelAt > 170 || dir !== st.wheelDir) { st.wheelAt = t; st.wheelDir = dir; }
    kick();
  },
  // what is under the point (clientX/Y): 'head', 'key' or null; press a drawn key
  hitTest(e){ if (hit(e, [head]).length) return 'head'; return hit(e, keyMeshes).length ? 'key' : null; },
  pressAt(e){ const k = hit(e, keyMeshes)[0]; if (!k) return false; virtKey = k.object.userData.code; press(virtKey, performance.now()); kick(); return true; },
  releaseVirtual(){ if (virtKey) { release(virtKey); virtKey = null; } },
  pet(on){ const t = performance.now(); if (on) { wake(t); st.pet = true; } else if (st.pet) { st.pet = false; st.petUntil = t + 900; } kick(); },
  // force an idle action: 'lick', 'stare', 'lookL', 'lookR', 'tilt', 'ear'
  act(name){ const t = performance.now(); wake(t); st.act = name; st.actForced = true; st.actAt = t; st.actUntil = t + ({ ear:420, lick:3200, stare:4200 }[name] || 1700); st.nextAct = t + rand(6000, 14000); st.lastKey = Math.min(st.lastKey, t - 3100); if (name === 'ear') st.earAt = t; kick(); },
  sleep(){ releaseAll(); st.sleepAt = performance.now() + 300; st.lastKey = st.lastMouse = -1e9; kick(); },
  wake(){ wake(performance.now()); kick(); },
  // headphone model: an id from phones-data.js
  setPhones(id){ setPhones(id); kick(); },
  phones: PHONES,
  // music: on = something is playing (headphones), level = loudness 0…1 (from 0.5 the cat sways to it)
  music(on, level){ st.music = !!on; st.musicLevel = clamp(+level || 0, 0, 1); kick(); },
  // pause/resume rendering (window hidden)
  setPaused,
  isSleeping: () => isSleeping(performance.now()),
};
};
