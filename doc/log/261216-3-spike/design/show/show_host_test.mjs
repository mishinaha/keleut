// 模型の値で show_host.mjs を走らせ、model.py と同じ形の表を出す。
import { makeShow } from './show_host.mjs';
const VK = Object.fromEntries(['BOX_I32','I64','F64','STR','UNIT','BOOL','DATA','VARIANT','RECORD','CLOSURE','METHOD','EXTERNU','REF','ARRAY','MARRAY','DICT'].map((k,i)=>[k,i]));
const LAB = [], CT = [];
const idx = (a, x) => { let i = a.indexOf(x); if (i < 0) i = a.push(x) - 1; return i; };
const META = { ctors: [CT], labels: LAB, items: new Proxy([], { get: (_, i) => (LAB[i] === '_item' ? 1 : 0) }), prim: [null], methods: [], globals: [] };
const C = (n, ...f) => ({ k: VK.DATA, a: 0, b: idx(CT, n), f }), S = (b) => ({ k: VK.STR, s: b });
const A = (n, x, m = false) => ({ k: m ? VK.MARRAY : VK.ARRAY, n, x });
const R = (...p) => ({ k: VK.RECORD, sh: p.map(([l]) => idx(LAB, l)), f: p.map(([, x]) => x) });
const T = (...f) => R(...f.map((x) => ['_item', x])), V = (l, x) => ({ k: VK.VARIANT, a: idx(LAB, l), f: [x] });
const X = { v_kind: (w) => w.k, v_a: (w) => (w.k === VK.RECORD ? w : w.a ?? 0), v_b: (w) => w.b, v_n: (w) => w.n ?? (w.s ? w.s.length : w.f.length), v_get: (w, i) => (w.f ? w.f[i] : w.x) };
const { show, argsText } = makeShow({ X, META, VK, STAGE: 65536, strChunk: (v, o, n) => v.s.subarray(o, o + n), f64show: null, shapeLabels: (w) => w.sh });
const dag = (n) => { let v = C('L'); while (n--) v = C('N', v, v); return v; };
const lst = (n) => { let v = C('Nil'); for (let i = n; i > 0; i--) v = C('Cons', i, v); return v; };
const cyc = C('Link', null); cyc.f[0] = A(1, cyc, true);
const rec = C('Link', null); rec.f[0] = R(['next', A(1, rec, true)], ['tag', V('A', C('End'))]);
const da = C('Cell', null), db = C('Cell', null), non = C('Non');
da.f[0] = R(['prev', A(1, non, true)], ['next', A(1, db, true)], ['v', 1]); db.f[0] = R(['prev', A(1, da, true)], ['next', A(1, non, true)], ['v', 2]);
const b = (c, n) => S(new Uint8Array(n).fill(c.charCodeAt(0)));
const big = b('a', 1 << 22); let bs = C('Nil'); for (let i = 0; i < 1000; i++) bs = C('Cons', big, bs);
const nl = new Uint8Array(32769).fill(10); nl[0] = 97;
const u8 = new Uint8Array(32768).map((_, i) => (i % 2 ? 0xa9 : 0xc3));
const cases = { cyc, letpat: cyc, supp: cyc, before: cyc, rec, freeze: T(A(1, cyc), 1), dll: db, ref: C('Link', { k: VK.REF }), clo: C('Link', A(1, { k: VK.CLOSURE, a: 0 }, true)), marr: T(A(3, 1, true), 1),
  dag3: dag(3), dag16: dag(16), dag20: dag(20), dag30: dag(30), suppdag: dag(30), lin1000: lst(1000), lin40000: lst(40000), lin1000000: lst(1000000),
  str_fit: b('a', 32766), str_over: b('a', 32767), esc2: S(nl), esc2b: b('\n', 32768), esc4: S(u8), int_mid: T(A(10000, 12345), 1), arr1m: T(A(1e6, 1), 1), bigarr: T(A(6e7, 1), 1), bigstr: bs,
  rec_order: T(R(['a', b('a', 32768)], ['b', b('b', 32768)]), 1) };
const dec = new TextDecoder();
const row = (n, s) => { const c = dec.decode(s).endsWith('…(以下省略)'); console.log(`| ${n} | ${s.length} | ${c ? '打ち切る' : '変わらない'} | \`${dec.decode(s.subarray(0, 30))}\` | \`${dec.decode(s.subarray(Math.max(0, s.length - 40)))}\` |`); };
for (const [n, v] of Object.entries(cases)) row(n, show(v));
row('args9', argsText({ k: VK.ARRAY, n: 1, x: b('a', 40000) }));
