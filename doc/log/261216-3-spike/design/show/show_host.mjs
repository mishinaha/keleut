// host/keleut-host.mjs の show と argsText の変更の骨組み。X、META、VK などは本物と同じ名前で受け取る。
const enc = new TextEncoder();
export const SHOW_LIMIT = 32768;
export const SHOW_CUT = '…(以下省略)';
const ESC = new Map([[0x22, '\\"'], [0x5c, '\\\\'], [0x0a, '\\n'], [0x09, '\\t'], [0x0d, '\\r'], [0x08, '\\b']]);

export function makeShow({ X, META, VK, STAGE, strChunk, f64show, shapeLabels }) {
  // 字句を 1 つずつ書くバッファ。書くと上限を超える字句が来たら偽を返し、以後は何も書かない。
  function showBuf() {
    const buf = new Uint8Array(SHOW_LIMIT);
    let n = 0, full = false;
    return {
      put(t) {
        if (full) return false;
        const b = typeof t === 'string' ? enc.encode(t) : t;
        if (n + b.length > SHOW_LIMIT) { full = true; return false; }
        buf.set(b, n);
        n += b.length;
        return true;
      },
      done() {
        if (!full) return buf.slice(0, n);
        const c = enc.encode(SHOW_CUT), r = new Uint8Array(n + c.length);
        r.set(buf.subarray(0, n));
        r.set(c, n);
        return r;
      },
    };
  }

  // 文字列は受け渡し用のバッファの断片ごとに読み、上限に達したら残りを読まない。
  function putStr(o, v) {
    const n = X.v_n(v);
    if (!o.put('"')) return false;
    for (let off = 0; off < n; off += STAGE) {
      for (const c of strChunk(v, off, Math.min(STAGE, n - off))) {
        const t = ESC.get(c) ?? (c >= 0x20 && c <= 0x7e ? String.fromCharCode(c) : '\\' + String(c).padStart(3, '0'));
        if (!o.put(t)) return false;
      }
    }
    return o.put('"');
  }

  // 値 v0 を o に書く。上限に達したら偽を返す。
  // ワークリストの項目は、たどっている途中の並び(値、次の要素の番号、要素数、閉じる括弧、レコードのラベル)である。
  // 要素をワークリストに積まないので、項目数は値をたどる深さに等しく、上限を超えない。
  function showTo(o, v0) {
    const work = [];
    const open = (w, n, op, close, labels) => {
      work.push({ w, i: 0, n, close, labels });
      return o.put(op);
    };
    const one = (w) => {
      if (typeof w === 'number') return o.put(String(w));
      switch (X.v_kind(w)) {
        case VK.BOX_I32: return o.put(String(X.v_a(w)));
        case VK.I64: return o.put(X.v_i64(w).toString());
        case VK.F64: return o.put(f64show(X.v_i64(w)));
        case VK.STR: return putStr(o, w);
        case VK.UNIT: return o.put('()');
        case VK.BOOL: return o.put(X.v_a(w) ? 'true' : 'false');
        case VK.DATA: {
          const n = X.v_n(w);
          if (!o.put(META.ctors[X.v_a(w)][X.v_b(w)])) return false;
          return n === 0 || open(w, n, '(', ')', null);
        }
        case VK.VARIANT: {
          const p = X.v_get(w, 0);
          if (!o.put('#' + META.labels[X.v_a(w)])) return false;
          if (typeof p !== 'number' && X.v_kind(p) === VK.UNIT) return true;
          return open(w, 1, '(', ')', null);
        }
        case VK.RECORD: {
          const labels = shapeLabels(X.v_a(w));
          const n = X.v_n(w);
          if (labels.every((l) => META.items[l] === 1)) return open(w, n, '(', n === 1 ? ',)' : ')', null);
          return open(w, n, '{', '}', labels);
        }
        case VK.CLOSURE: {
          const p = META.prim[X.v_a(w)];
          return o.put(p === null || p === undefined ? '<fn>' : `<prim ${p}>`);
        }
        case VK.METHOD: return o.put(META.methods[X.v_a(w)][X.v_b(w)]);
        case VK.EXTERNU: return o.put(`<prim ${META.globals[X.v_a(w)]}>`);
        case VK.REF: return o.put('<ref>');
        case VK.ARRAY: return open(w, X.v_n(w), '[', ']', null);
        case VK.MARRAY: return open(w, X.v_n(w), '<mutable [', ']>', null);
        case VK.DICT: return o.put('<dict>');
        default: return o.put('<?>');
      }
    };
    if (!one(v0)) return false;
    while (work.length > 0) {
      const f = work[work.length - 1];
      if (f.i === f.n) {
        work.pop();
        if (!o.put(f.close)) return false;
        continue;
      }
      const i = f.i++;
      if (i > 0 && !o.put(', ')) return false;
      if (f.labels !== null && !(o.put(META.labels[f.labels[i]]) && o.put(' = '))) return false;
      if (!one(X.v_get(f.w, i))) return false;
    }
    return true;
  }

  function show(v) { const o = showBuf(); showTo(o, v); return o.done(); }

  // 付録 B の 9 番の引数の組。1 つのバッファに書くので、上限は組の全体に掛かる。
  function argsText(arr) {
    const o = showBuf(), n = X.v_n(arr);
    let ok = o.put('(');
    for (let i = 0; ok && i < n; i++) ok = (i === 0 || o.put(', ')) && showTo(o, X.v_get(arr, i));
    if (ok) o.put(n === 1 ? ',)' : ')');
    return o.done();
  }
  return { show, argsText };
}
