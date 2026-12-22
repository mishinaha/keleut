#!/usr/bin/env python3
"""LangSpec §18 の「意味を変えない変換」をコーパスに施し、前と後の結果を比べる。

使い方は conformance/README.md の「意味を変えない変換」の節にある。

  transform.py --impl 'CMD' [--impl 'CMD' ...] --work DIR [オプション]

CMD は、後ろに .kel のパスを付けて動かすコマンドである。
変換は、ソースの文字列の書き換えで行う。
処理系の誤りを変換に持ち込まないように、処理系の字句解析と構文解析は使わず、本書の字句解析だけを使う。
そのため、書き換える場所をはっきり判別できないときは、変換しない。

変換の種類(--only に書く名前)
  fresh   改名。変数と型パラメータを、どこにも現れない綴りにする(§18.1)
  perm    改名。変数の綴りどうし、型パラメータの綴りどうしを入れ替える(§18.1)
  pun     フィールドの省略記法を {a = a} の形に書き直す(§18.1 の改名の準備)
  swap    トップレベルの隣り合う 2 つの文を入れ替える(§18.2)
  rec     再帰群の束縛を並べ替える(§18.2)
  label   型とレコードのパターンのラベルを並べ替える(§18.3)
  base    基本型を型エイリアスに置き換える(§18.4)
  alias   型の部分式を型エイリアスに置き換える(§18.4)

結果の比べ方
  fresh、perm、pun では、前が受理されれば、後も受理され、標準出力と終了コードが同じである。
  label、base、alias では、逆向きも変換なので、受理されるかどうかも、標準出力と終了コードも同じである。
  swap と rec では、前も後も受理されれば、標準出力と終了コードが同じである。
  base と alias の前は、使わないエイリアスの宣言を足したプログラムである。宣言を足すことは §18.4 の変換ではないからである。
  終了コードが 0、1、3 のどれでもない結果(構文エラー、内部エラーなど)は、前と後が同じでも違いに数える。
  ただし、変換する前のコーパスのプログラムが同じ終了コードで終わり、それが 2(構文エラー)か 4(未実装の構文)のときは、
  違いに数えず、「元が異常」に数える。コーパスには、この 2 つで終わるプログラムがあるからである。
  ほかの終了コード(内部エラーの 70、シグナルなど)は、変換する前から同じでも違いに数える。
  base と alias で、コーパスのプログラムが受理され、宣言を足したプログラムが拒否されるときは、「宣言で拒否」に数える。
  足した宣言が誤っていると、前も後も拒否になり、置き換えを比べられないからである。違いと同じく、終了コード 1 で終わる。

alias が作るエイリアスには、置き換える式を書いた位置から決めたカインドを注釈する(§3.2、§3.3)。
  結果のカインドは、@ の右と EffectRow のパラメータへの型引数では EffectRow、
  ほかの位置では Type である。RecordRow と VariantRow のパラメータへの型引数、レコード型の extends の右、
  ヴァリアント型の末尾は、型として読むので、レコード型かヴァリアント型に展開される Type のエイリアスを書ける。
  ただし、VariantRow のパラメータへの型引数の {} は、空の行と読む例外の形なので、置き換えない(§18.4)。
  パラメータのカインドは、置き換える式の中でそのパラメータを書いた位置から決める。
  型構成子と型エイリアスへの型引数の位置は、宣言のパラメータに書いた形を字句から読んだ表で決める。
  F[_] の形に書いた型パラメータへの型引数の位置は Type である。
  リージョンの位置の式と、カインドを 1 つに決められない式は、置き換えない。

--fault は、条件を 1 つ外して変換する。違いを検出できることを確かめるときに使う。
  rename        1 つの出現だけ、名前を変えない
  label         同じラベルどうしも入れ替える
  cond1〜cond3  §18.2 の条件 1〜3 のどれかに反する 2 つの文だけを入れ替える
                cond1 では、インスタンス宣言と隣の文も入れ替える
  group         完全なシグネチャを持たない束縛を、群のほかの束縛が参照する再帰群だけを並べ替える
  kind          alias が作るエイリアスに、カインドの注釈を書かない(「宣言で拒否」が出る)

比べて違いか「宣言で拒否」があれば、その組を DIR に残して終了コード 1 で終わる。
"""

import argparse
import concurrent.futures
import os
import random
import re
import shlex
import subprocess
import sys
from collections import Counter, namedtuple

HERE = os.path.dirname(os.path.abspath(__file__))

# 残すと決めた違い。(コーパスのパス, 変換の種類): 理由
KNOWN = {}

# ---- 字句解析 ----

Tok = namedtuple("Tok", "kind text start end")

TOKEN = re.compile(
    r"""(?P<ws>[ \t\r\n]+)|(?P<line>//[^\n]*)|(?P<block>/\*)|(?P<str>"(?:\\.|[^"\\])*")
      |(?P<num>0[xob][0-9A-Za-z_]+|[0-9][0-9_]*(?:\.(?:[0-9][0-9_]*)?)?(?:[eE][+-]?[0-9]+)?(?:[iuf][0-9]+)?)
      |(?P<hash>\#[A-Z]\w*)|(?P<id>[A-Za-z_]\w*)
      |(?P<op>\?\?\?|\.\.\.|=>|==|!=|<=|>=|&&|\|\||.)""",
    re.S | re.X,
)

KEYWORDS = set(
    "let rec and type newtype effect class instance module pub extern val with perform resume run fn from import"
    " if then else match handle case extends true false".split()
)
# 文を始められるキーワードと記号(付録 A.3)
STARTERS = set("let type newtype effect module pub extern val with perform resume run fn from if true false ??? ! { (".split())
BASE_TYPES = ("Int32", "Int64", "Float64", "String", "Boolean")
# コーパスのプログラムにある、受理でも型エラーでも実行時エラーでもない終了コード。2 は構文エラー、4 は未実装の構文である
CORPUS_ABNORMAL = (2, 4)
ROW_KINDS = ("EffectRow", "RecordRow", "VariantRow", "Region")  # カインドの注釈に書く語(§3.2)
# 標準環境の型構成子とエフェクトの、(パラメータのカインドの列, 結果のカインド)。Label はエフェクトのラベルである
BUILTIN_SIGS = {
    "Heap": (("Region",), "Label"),
    "Ref": (("Region", "Type"), "Type"),
    "MutableArray": (("Region", "Type"), "Type"),
    "Array": (("Type",), "Type"),
    "Option": (("Type",), "Type"),
    "List": (("Type",), "Type"),
    "Blocking": ((), "Label"),
}
# 標準環境の名前のうち、プレリュードのソースに現れないもの
BUILTINS = set(
    "add sub mul div rem neg eq ne lt le gt ge show compare pinned cleanup new get set length each freeze fill"
    " print write return cancel".split()
)
BUILTIN_TYPES = set(BASE_TYPES) | set("Unit Never Ref Array MutableArray Heap Blocking Console Print Option List".split())


def lex(src):
    """トークンの列を返す。読めない文字があれば None を返す。"""
    out, i = [], 0
    if src.startswith("#!"):
        i = src.find("\n") + 1 or len(src)
    while i < len(src):
        m = TOKEN.match(src, i)
        if not m:
            return None
        if m.lastgroup == "block":
            depth, j = 1, i + 2
            while depth and j < len(src):
                two = src[j : j + 2]
                if two == "/*" or two == "*/":
                    depth += 1 if two == "/*" else -1
                    j += 2
                else:
                    j += 1
            i = j
            continue
        if m.lastgroup not in ("ws", "line"):
            out.append(Tok(m.lastgroup, m.group(), i, m.end()))
        i = m.end()
    return out


class Source:
    """ソースと、そのトークンの列である。"""

    def __init__(self, src):
        self.src = src
        self.toks = lex(src)
        self.parent = []  # 各トークンを囲む開き括弧の番号。なければ -1
        self.partner = {}  # 開き括弧の番号から、閉じ括弧の番号
        stack = []
        for k, t in enumerate(self.toks or []):
            closing = t.kind == "op" and t.text in ")]}"
            if closing and stack:
                self.partner[stack.pop()] = k
            self.parent.append(stack[-1] if stack else -1)
            if t.kind == "op" and t.text in "([{":
                stack.append(k)
        self.ok = bool(self.toks) and not stack

    def at(self, k):
        return self.toks[k].text if 0 <= k < len(self.toks) else ""

    def text(self, a, b):
        """a 番目から b 番目の手前までのトークンの、ソースの文字列。"""
        return self.src[self.toks[a].start : self.toks[b - 1].end]

    def newline_between(self, a, b):
        """a 番目と b 番目のトークンの間に、文の区切りになりうる改行があるか。"""
        return "\n" in self.src[self.toks[a].end : self.toks[b].start]

    def replace_tokens(self, new):
        """番号から新しい綴りへの表 new に従って、トークンを書き換える。"""
        out, pos = [], 0
        for k in sorted(new):
            t = self.toks[k]
            out += [self.src[pos : t.start], new[k]]
            pos = t.end
        return "".join(out) + self.src[pos:]

    def replace_spans(self, spans):
        """重ならない区間の列 [(a, b, 文字列)] を書き換える。"""
        out, pos = [], 0
        for a, b, s in sorted(spans):
            out += [self.src[pos : self.toks[a].start], s]
            pos = self.toks[b - 1].end
        return "".join(out) + self.src[pos:]

    def separates(self, k):
        """k-1 番目と k 番目のトークンの間が、文の区切りになるか(付録 A.3)。どちらも括弧の外にあるとする。"""
        a, b = self.toks[k - 1], self.toks[k]
        ends = a.kind in ("id", "num", "str", "hash") and (a.text not in KEYWORDS or a.text in ("true", "false"))
        ends = ends or a.text in (")", "]", "}", "???")
        begins = b.kind in ("id", "num", "str", "hash") and b.text not in KEYWORDS or b.text in STARTERS
        return ends and begins and self.newline_between(k - 1, k)

    def statements(self):
        """トップレベルの文の区間 [(a, b)] を返す。"""
        out, a = [], 0
        for k in range(len(self.toks)):
            if self.parent[k] != -1 or self.toks[k].text in (")", "]", "}") and self.toks[k].kind == "op":
                continue
            if self.at(k) == ";":
                if a < k:
                    out.append((a, k))
                a = k + 1
            elif k > a and self.separates(k):
                out.append((a, k))
                a = k
        if a < len(self.toks):
            out.append((a, len(self.toks)))
        return out

    def split(self, a, b, sep=","):
        """区間を、最も外側の sep で分ける。空の要素は除く。"""
        if a >= b:
            return []
        level, out, start = self.parent[a], [], a
        for k in range(a, b):
            if self.parent[k] == level and self.at(k) == sep and self.toks[k].kind == "op":
                out.append((start, k))
                start = k + 1
        out.append((start, b))
        return [(x, y) for x, y in out if x < y]


def is_lower(t):
    return t.kind == "id" and t.text not in KEYWORDS and (t.text[0].islower() or t.text[0] == "_")


def is_upper(t):
    return t.kind == "id" and t.text[0].isupper()


def prelude_names(path):
    """プレリュードの値、メソッド、操作の名前と、宣言した大文字の名前を返す。引数や局所の変数は含めない。"""
    src = Source(open(path, encoding="utf-8").read())
    lower, upper = set(), set()
    for k, t in enumerate(src.toks):
        p = src.at(k - 1)
        if is_lower(t) and (p in ("let", "rec", "and", "val") or effect_body(src, k)):
            lower.add(t.text)
        if is_upper(t) and p in ("type", "newtype", "effect", "class", "module", "|", "="):
            upper.add(t.text)
    return lower | BUILTINS, upper | BUILTIN_TYPES


# ---- 改名(§18.1) ----


def classify(s, k):
    """小文字の識別子の出現の種類を返す。

    var は変数、label はラベル、pun はフィールドの省略記法、other は改名できない名前(操作、修飾名など)である。
    """
    p, n, e = s.at(k - 1), s.at(k + 1), s.parent[k]
    b = s.at(e) if e >= 0 else ""
    if p == ".":
        return "other" if k >= 2 and is_upper(s.toks[k - 2]) else "label"
    if p == "\\":
        return "label"
    if p in ("val", "perform", "import") or n == ".":
        return "other" if n != "." or p in ("val", "perform", "import") else "var"
    if b == "{" and s.at(e - 1) == "import":
        return "other"
    if b == "{":
        if p == "with" and n == "=" and e == k - 3:
            return "label"  # レコードの更新 {r with a = 1}
        if p in ("{", ",") and n in (":", "="):
            return "label"
        if p in ("{", ",") and n in (",", "}", "extends"):
            if p == "{" and n == "}":
                # {x} は、パターンなら省略記法、式なら x だけのブロックである
                if in_pattern(s, e):
                    return "pun"
                return "var" if s.at(e - 1) in ("=>", "=", "then", "else", ")") else "other"
            return "pun"
    if b == "(" and p in ("(", ",") and n == "=":
        return "label"
    if b == "(" and p in ("(", ",") and n == ":" and e > 0:
        h = e - 1
        if s.at(h) == "]":
            h = next(o for o, c in s.partner.items() if c == h) - 1  # 型パラメータの並びの前
        if is_upper(s.toks[h]):
            return "label"  # コンストラクタの宣言のフィールド
    return "var"


def in_pattern(s, k):
    """k 番目の開き括弧が、case の節のパターンか let と with の左辺にあるか。"""
    while s.parent[k] >= 0 and s.at(s.parent[k]) in ("{", "(") and not starts_block(s, s.parent[k]):
        k = s.parent[k]
    for j in range(k - 1, -1, -1):
        if s.parent[j] != s.parent[k]:
            continue
        if s.at(j) in ("case", "let", "with"):
            return True
        if s.at(j) in ("=>", "=", "if", ";", "match", "handle") or s.toks[j].kind == "op" and s.at(j) == "}":
            return False
    return False


def starts_block(s, k):
    """k 番目の開き括弧が、文か節の並びを囲む波括弧か。"""
    return s.at(k) == "{" and (s.at(k + 1) in ("let", "case", "with") or s.at(k - 1) in ("match", "handle", "=>", "then", "else"))


def rename_targets(s, names):
    """改名してよい綴りの表(綴りから出現の番号の列)を、変数と型パラメータについて返す。"""
    prelude_lower, prelude_upper = names
    uses, bad = {}, set(prelude_lower)
    tparams, declared = set(), set(prelude_upper)
    uppers = {}
    for k, t in enumerate(s.toks):
        p, n = s.at(k - 1), s.at(k + 1)
        if is_lower(t) and t.text != "_":
            kind = classify(s, k)
            if kind == "other" or re.fullmatch(r"_\d+", t.text):
                bad.add(t.text)
            elif kind != "label":
                uses.setdefault(t.text, []).append((k, kind))
            if kind == "label" and effect_body(s, k):
                bad.add(t.text)
        elif is_upper(t):
            uppers.setdefault(t.text, []).append(k)
            b = s.at(s.parent[k]) if s.parent[k] >= 0 else ""
            if b == "[" and p in ("[", ",") and n in ("]", ",", ":", "["):
                tparams.add(t.text)
            if p in ("type", "newtype", "effect", "class", "module", "instance", "|", ".", "case", "import", "+") or n in (".", "("):
                declared.add(t.text)
            if p == ":" and b == "[":
                declared.add(t.text)
        if t.kind == "str" and n == "let":
            bad.add(s.at(k + 2))  # extern の名前
    low = {w: u for w, u in uses.items() if w not in bad}
    up = {w: [(k, "var") for k in uppers[w]] for w in tparams - declared}
    return low, up


def effect_body(s, k):
    """k 番目のトークンが、エフェクトの宣言の操作名か。"""
    e = s.parent[k]
    return e >= 2 and s.at(e) == "{" and s.at(e - 1) == "=" and "effect" in (s.at(e - 3), s.at(e - 2))


def apply_renames(s, tables, mapping, fault):
    new = {}
    for w, occ in tables.items():
        for k, kind in occ:
            if kind == "pun":
                new[k] = f"{w} = {mapping.get(w, w)}"
            elif w in mapping:
                new[k] = mapping[w]
    if fault and new:
        # 試験の有効性を確かめるために、最後の 1 つの出現を書き換えずに残す
        del new[max(new)]
    return s.replace_tokens(new)


def t_rename(s, rng, names, opts):
    low, up = rename_targets(s, names)
    both = {**low, **up}
    if any(kind == "pun" for occ in low.values() for _, kind in occ):
        yield "pun", s.src, apply_renames(s, low, {}, False)
    if both:
        m = {w: f"zq{i}_" for i, w in enumerate(sorted(low))}
        m.update({w: f"Zq{i}_" for i, w in enumerate(sorted(up))})
        yield "fresh", s.src, apply_renames(s, both, m, opts.fault == "rename")
    m = {}
    for table in (low, up):
        ws = sorted(table)
        if len(ws) > 1:
            # 1 つの巡回にするので、どの綴りも変わる
            order = ws[:]
            rng.shuffle(order)
            m.update(zip(order, order[1:] + order[:1]))
    if m:
        yield "perm", s.src, apply_renames(s, both, m, opts.fault == "rename")


# ---- 型の読み取り(付録 A.7) ----


class NotAType(Exception):
    pass


def kind_sigs(s):
    """型、newtype、エフェクトの宣言から、名前ごとの (パラメータのカインドの列, 結果のカインド) の表を作る。

    カインドは、パラメータに書いた形だけで決まる(§3.2)ので、字句から読める。
    [_] を付けたパラメータは HK、エフェクトの結果は Label と書く。
    同じ名前に、形の違う宣言が 2 つあるときと、形を読めないときは、値を None にする。
    """
    out = {}
    for k, t in enumerate(s.toks):
        if t.kind != "id" or t.text not in ("type", "newtype", "effect"):
            continue
        if k + 1 >= len(s.toks) or not is_upper(s.toks[k + 1]):
            continue  # type class と type instance
        name, j, params = s.at(k + 1), k + 2, []
        if s.at(j) == "[" and j in s.partner:
            for a, b in s.split(j + 1, s.partner[j]):
                if s.at(a + 1) == "[":
                    params.append("HK")
                elif b == a + 3 and s.at(a + 1) == ":" and s.at(a + 2) in ROW_KINDS:
                    params.append(s.at(a + 2))
                else:
                    params.append("Type")
            j = s.partner[j] + 1
        result = "Label" if t.text == "effect" else "Type"
        if t.text == "type" and s.at(j) == ":":
            result = s.at(j + 1) if s.at(j + 1) in ("Type", "EffectRow") else None
        sig = (tuple(params), result)
        out[name] = sig if result and out.get(name, sig) == sig else None
    return out


def parse_type(s, k, sigs=None, want="Type"):
    """k 番目のトークンから型を読む。(次の番号, 部分式の列 [(a, b, 種類, カインド)], 名前のカインド) を返す。

    want は、読む式を書いた位置のカインドである。
    部分式のカインドと、型引数を付けない名前のカインド(番号からカインドへの表)は、書いた位置から決める(§3.2)。
    型構成子と型エイリアスへの型引数の位置は、宣言の表 sigs で決め、表から決められない位置は None にする。
    """
    parts, kinds = [], {}
    sigs = sigs or {}
    close = s.partner.get

    def items(j, end, one):
        while j < end:
            j = one(j)
            if s.at(j) == ",":
                j += 1
            elif j != end:
                raise NotAType
        return end + 1

    def plain(k):
        return ty(k, "Type")

    def targs(j, end, wants):
        i = 0
        while j < end:
            w = wants[i] if wants is not None and i < len(wants) else None
            a = j
            if s.at(j) == "_":
                j += 1
            elif w in ("RecordRow", "VariantRow"):
                n = len(parts)
                j = ty(j, "Type")
                retag(a, j, w)
                if w == "VariantRow" and all(s.at(x) in ("(", ")", "{", "}") for x in range(a, j)):
                    parts[n:] = [(x, y, kind, None) for x, y, kind, _ in parts[n:]]  # 空の行と読む {}
            else:
                j = ty(j, w)
            i += 1
            if s.at(j) == ",":
                j += 1
            elif j != end:
                raise NotAType
        return end + 1

    def retag(a, b, row_kind):
        """レコード型の行(RecordRow)か、ヴァリアント型の行(VariantRow)を求める位置に書いた式のカインドを決め直す。

        型パラメータは row_kind、エイリアス(レコード型やヴァリアント型に展開されるもの)は Type である。
        グループ化の括弧で囲んだ式は、囲まない式と同じに扱い、括弧ごとの部分式にも同じカインドを付ける。
        """
        outer = {(a, b)}
        while s.at(a) == "(" and close(a) == b - 1:
            a, b = a + 1, b - 1
            outer.add((a, b))
        name = s.at(a)
        w = row_kind
        if name in sigs:
            w = None if sigs[name] is None else "Type"
        if b == a + 1 and a in kinds:
            kinds[a] = w
        if any(p[:2] == (a, b) and p[2] in ("name", "app") for p in parts):
            parts[:] = [(*p[:3], w) if p[:2] in outer else p for p in parts]

    def ty(k, want):
        if s.at(k) == "(" and s.at(close(k, -2) + 1) == "=>":
            end = close(k)
            items(k + 1, end, plain)
            j = plain(end + 2)
            returns_arrow = s.at(end + 2) == "(" and s.at(close(end + 2, -2) + 1) == "=>"
            kind = "arrow"
            if s.at(j) == "@" and not returns_arrow:
                j = row(j + 1)
            else:
                kind = "bare_arrow"  # @ を省略した矢印か、矢印を返す矢印
            parts.append((k, j, kind, want))
            return j
        j = app(k, want)
        if s.at(j) == "|":
            while s.at(j) == "|":
                last = j + 1
                j = app(last, "Type")
            retag(last, j, "VariantRow")
            parts.append((k, j, "union", want))
        return j

    def app(k, want):
        if k >= len(s.toks):
            raise NotAType
        t = s.toks[k]
        if t.text == "(" and t.kind == "op":
            end = close(k, -1)
            # カンマのない (A) はグループ化なので、中の式は括弧の位置のカインドで読む。ほかはタプルである
            grouped = not any(s.parent[x] == k and s.at(x) == "," for x in range(k + 1, end))
            j = items(k + 1, end, (lambda x: ty(x, want)) if grouped else plain)
            parts.append((k, j, "paren", want if want == "Type" else None))
        elif t.text == "{" and t.kind == "op":
            j = brace(k, want)
            parts.append((k, j, "brace", want))
        elif t.kind == "hash":
            j = k + 1
            if s.at(j) == "(":
                j = items(j + 1, close(j, -1), plain)
            parts.append((k, j, "case", want))
        elif t.kind == "id" and t.text not in KEYWORDS:
            j = k + 1
            while s.at(j) == ".":
                j += 2
            qualified = j > k + 1
            if s.at(j) == "[":
                sig = None if qualified else sigs.get(s.at(k))
                j = targs(j + 1, close(j, -1), sig[0] if sig else None)
                parts.append((k, j, "app", want))
            else:
                kinds[k] = None if qualified else want
                parts.append((k, j, "name", want))
        else:
            raise NotAType
        return j

    def brace(k, want):
        """波括弧を読む。want が Type ならレコード型、EffectRow ならエフェクト行である。"""
        end, j = close(k, -1), k + 1
        inner = want if want in ("Type", "EffectRow") else None
        while j < end:
            if s.at(j) == "extends":
                a = j + 1
                j = ty(a, inner)
                if want == "Type":
                    retag(a, j, "RecordRow")
            elif s.at(j + 1) == ":":
                j = ty(j + 2, "Type" if want == "Type" else None)
            else:
                n = len(parts)
                j = app(j, "EffectRow" if want == "EffectRow" else None)
                del parts[n:]  # 行のラベルは部分式に数えない
            if s.at(j) == ",":
                j += 1
            elif s.at(j) != "extends" and j != end:
                raise NotAType
        return end + 1

    def row(k):
        """@ の右のエフェクト行を読む。行の全体を 1 つの部分式に数え、中の要素は数えない。"""
        n = len(parts)
        j = brace(k, "EffectRow") if s.at(k) == "{" else app(k, "EffectRow")
        del parts[n:]
        if j > k + 1:
            parts.append((k, j, "row", "EffectRow"))
        return j

    return ty(k, want), parts, kinds


def type_sites(s, sigs=None):
    """型を書く位置を、(先頭の番号, 部分式の列, 宣言の種類, pub か, 値束縛の注釈の先頭か, 名前のカインド) の列で返す。"""
    out, stmt, pub, done = [], "", False, -1
    for k, t in enumerate(s.toks):
        if t.kind == "id" and t.text in ("let", "newtype", "type", "effect", "extern", "val", "with"):
            stmt, pub = t.text, s.at(k - 1) == "pub"
        if k < done or t.kind != "op":
            continue
        e = s.parent[k]
        start = None
        if t.text == ":" and not (e >= 0 and s.at(e) == "[") and stmt != "type":
            start = k + 1
        elif t.text == "=" and stmt == "type" and e == -1:
            start = k + 1
        if start is None:
            continue
        want = "Type"
        if t.text == "=" and s.at(k - 2) == ":":
            want = s.at(k - 1)  # 型エイリアスの結果のカインドの注釈
        try:
            done, parts, kinds = parse_type(s, start, sigs, want)
        except (NotAType, IndexError, TypeError):
            continue
        head = stmt == "let" and s.at(k - 2) in ("let", "rec", "and")
        out.append((start, parts, stmt, pub, head, kinds))
    return out


# ---- ラベルの並べ替え(§18.3) ----


def shuffled(items, label, rng):
    """同じラベルどうしの前後を変えずに並べ替える。異なるラベルが 2 種類以上なければ None を返す。"""
    labels = [label(x) for x in items]
    if len(set(labels)) < 2:
        return None
    order = labels[:]
    while order == labels:
        rng.shuffle(order)
    rest = {}
    for l, x in zip(labels, items):
        rest.setdefault(l, []).append(x)
    return [rest[l].pop(0) for l in order]


def row_aliases(s):
    """: EffectRow と注釈した型エイリアスの名前。モジュールの中の宣言も含む。

    行の要素に書くと、展開して現れるラベルの並びになる。
    """
    out = set()
    for k, t in enumerate(s.toks):
        if t.text == "EffectRow" and s.at(k - 1) == ":":
            j = k - 2
            if s.at(j) == "]":
                j = next(o for o, c in s.partner.items() if c == j) - 1
            out.add(s.at(j))
    return out


def head_name(s, a):
    """要素の先頭の名前。修飾名では最後の名前を返す。"""
    while s.at(a + 1) == ".":
        a += 2
    return s.at(a)


def label_groups(s):
    """並べ替えられる要素の並びを、区間の列の列で返す。"""
    out = []
    rows = row_aliases(s)
    types = type_sites(s)
    for _, parts, *_ in types:
        for a, b, kind, _ in parts:
            if kind == "union":
                items = s.split(a, b, "|")
                if all(s.toks[x].kind == "hash" for x, _ in items[:-1]):
                    # 途中に書いたエイリアスは、展開すると同じラベルを含むことがある
                    out.append([(x, y) for x, y in items if s.toks[x].kind == "hash"])
            elif kind == "brace":
                out.append(brace_items(s, a))
    for k, t in enumerate(s.toks):
        if t.text == "@" and s.at(k + 1) == "{":
            out.append(brace_items(s, k + 1))
        if t.text == "case" and t.kind == "id":
            # 節のパターンは、ガードの if か => まで続く
            j = k + 1
            while j < len(s.toks) and not (s.parent[j] == s.parent[k] and s.at(j) in ("if", "=>")):
                if s.at(j) == "{" and s.toks[j].kind == "op":
                    out.append(brace_items(s, j))
                j += 1
        if t.text == "let" and s.at(k + 1) == "{" and k + 1 in s.partner:
            if s.at(s.partner[k + 1] + 1) in ("=", ":"):
                out.append(brace_items(s, k + 1))
    return [g for g in out if len(g) > 1 and not any(head_name(s, x) in rows for x, _ in g)]


def brace_items(s, k):
    """波括弧の中の要素。extends と ... から後ろは除く。"""
    end = s.partner.get(k)
    if end is None:
        return []
    for j in range(k + 1, end):
        if s.parent[j] == k and s.at(j) in ("extends", "..."):
            end = j
            break
    return s.split(k + 1, end)


def t_label(s, rng, names, opts):
    cur, pos, changed = s, -1, False
    while True:
        # 外側の並びを先に変え、その内側は、書き換えた後のソースで探し直す
        groups = sorted(g for g in label_groups(cur) if cur.toks[g[0][0]].start > pos)
        if not groups:
            break
        g = groups[0]
        pos = cur.toks[g[0][0]].start
        if opts.fault == "label":
            # 同じラベルどうしも区別せずに入れ替える
            new = [cur.text(*x) for x in reversed(g)]
        else:
            new = shuffled([cur.text(*x) for x in g], lambda x: re.match(r"#?\w+", x).group(), rng)
        if new is None:
            continue
        nxt = Source(cur.replace_spans([(a, b, x) for (a, b), x in zip(g, new)]))
        if not nxt.ok:
            break
        changed = changed or nxt.src != cur.src
        cur = nxt
    if changed:
        yield "label", s.src, cur.src


# ---- 型エイリアス(§18.4) ----


def add_decl(s, decl):
    """import より後ろの、最初の文の前に宣言を足す。import があるときは None を返す。"""
    if s.at(0) == "from":
        return None
    i = s.toks[0].start
    return s.src[:i] + decl + s.src[i:]


def t_base(s, rng, names, opts):
    """基本型をすべてエイリアスに替える。"""
    used, new = set(), {}
    for k, t in enumerate(s.toks):
        if t.text not in BASE_TYPES or t.kind != "id":
            continue
        if s.at(k - 1) in ("type", "newtype", "effect", "class", "module", "|", ".", "import") or s.at(k + 1) in (".", "("):
            continue
        e, target = s.parent[k], False
        while e >= 0:
            # インスタンスの対象は、エイリアスに置き換えられない
            target = target or s.at(e) == "[" and s.at(e - 2) in ("instance", "]")
            e = s.parent[e]
        if target:
            continue
        new[k] = "Zq" + t.text
        used.add(t.text)
    decl = "".join(f"type Zq{u} = {u}\n" for u in sorted(used))
    before = add_decl(s, decl) if used else None
    if before is not None:
        yield "base", before, add_decl(Source(s.replace_tokens(new)), decl)


def t_alias(s, rng, names, opts):
    """型の部分式を 1 つずつエイリアスに替える。

    作るエイリアスの結果のカインドは、置き換える式を書いた位置から決める。
    パラメータのカインドは、置き換える式の中でそのパラメータを書いた位置から決める。
    エイリアスに書いた形がカインドを決める(§3.2、§3.3)ので、注釈を書かないと、行やリージョンを渡せない。
    """
    _, prelude_upper = names
    declared, modules, holes, tparams = set(), set(), {}, set()
    sigs = {**BUILTIN_SIGS, **opts.prelude_sigs, **kind_sigs(s)}
    for k, t in enumerate(s.toks):
        if not is_upper(t):
            continue
        p = s.at(k - 1)
        if p in ("type", "newtype", "effect", "class"):
            (declared if s.parent[k] == -1 else modules).add(t.text)
        b = s.at(s.parent[k]) if s.parent[k] >= 0 else ""
        if b == "[" and s.at(k + 1) == "[" and s.at(k + 2) == "_":
            holes[t.text] = s.text(k + 1, s.partner[k + 1] + 1)
    for name, text in holes.items():
        # F[_] の形に書いた型パラメータは、Type を取って Type を返す(§3.2)
        sigs.setdefault(name, (("Type",) * text.count("_"), "Type"))
    for k, t in enumerate(s.toks):
        # 宣言の名前の後ろの [ ... ] に並ぶ型パラメータ
        if t.text == "[" and (s.at(k - 2) in ("let", "rec", "and", "type", "newtype", "class", "val") or s.at(k - 1) == "instance"):
            for a, _ in s.split(k + 1, s.partner.get(k, k + 1)):
                tparams.add(s.at(a))
    shadowed = tparams & (declared | modules | set(prelude_upper))
    sites = []
    for start, parts, stmt, pub, head, kinds in type_sites(s, sigs):
        if stmt in ("type", "effect"):
            continue  # 操作の型と、エイリアスの宣言の右辺
        for a, b, kind, want in parts:
            inner = [q for q in parts if a <= q[0] and q[1] <= b]
            if kind == "name" or any(q[2] == "bare_arrow" for q in inner) and (pub or a == start and head):
                continue  # 名前だけの式と、@ を省略した矢印を含む pub の注釈と値束縛の先頭
            if want not in ("Type", "EffectRow"):
                continue  # リージョンの位置にはエイリアスを書けない。カインドを字句から決められない位置も除く
            if kind == "union" and a > start and s.at(a - 1) == "|" or kind == "case" and "|" in (s.at(a - 1), s.at(b)):
                continue
            sites.append((a, b, want, kinds))
    rng.shuffle(sites)
    made = 0
    for a, b, want, kinds in sites:
        if made == opts.alias_per_file:
            break
        params, ok = {}, True
        for k in range(a, b):
            t = s.toks[k]
            if t.kind != "id" or t.text in KEYWORDS or t.text == "_":
                continue
            if is_lower(t) and s.at(k + 1) == ":":
                continue
            if s.at(k + 1) == "." or s.at(k - 1) == "." and k > a or t.text in modules | shadowed:
                ok = False  # 修飾名、モジュールの中の型、型と同じ綴りの型パラメータ
                break
            if is_upper(t) and t.text not in tparams:
                continue
            if s.at(k + 1) == "[":
                ok = False  # 型引数を付けた型パラメータ
                break
            params.setdefault(t.text, set()).add(kinds.get(k))
        heads = []
        for p, ks in params.items():
            kd = next(iter(ks))
            if len(ks) > 1 or kd is None or kd == "HK" and p not in holes:
                ok = False  # パラメータのカインドを、書いた位置から 1 つに決められない
            elif kd == "HK":
                heads.append(p + holes[p])
            else:
                heads.append(p if kd == "Type" else f"{p}: {kd}")
        if not ok:
            continue
        body = re.sub(r"\s+", " ", re.sub(r"//[^\n]*", "", s.text(a, b)))
        result = "" if want == "Type" else f": {want}"
        if opts.fault == "kind":
            # 試験の有効性を確かめるために、カインドの注釈を書かない
            heads, result = [re.sub(r": \w+$", "", h) for h in heads], ""
        decl = "type ZqAlias" + (f"[{', '.join(heads)}]" if heads else "") + f"{result} = {body}\n"
        use = "ZqAlias" + (f"[{', '.join(params)}]" if params else "")
        before = add_decl(s, decl)
        if before is None:
            return
        made += 1
        yield "alias", before, add_decl(Source(s.replace_spans([(a, b, use)])), decl)


# ---- 文と再帰群の並べ替え(§18.2) ----

Stmt = namedtuple("Stmt", "a b kind binds words")


def statement(s, a, b):
    """文の種類と、束縛する綴りと、現れる綴りを調べる。

    種類は、fun(初期化で式を評価しない宣言)、val(評価する文)、instance、module、with、import である。
    """
    words = {t.text.lstrip("#") for t in s.toks[a:b] if t.kind in ("id", "hash") and t.text not in KEYWORDS}
    k = a + 1 if s.at(a) == "pub" else a
    head = s.at(k)
    if head == "let" and s.at(k + 1) == "rec":
        return Stmt(a, b, "fun", {s.at(x) for x, _ in rec_members(s, k, b)}, words)
    if head == "let" and s.toks[k + 1].kind == "id" and s.at(k + 2) in ("(", "[") and is_lower(s.toks[k + 1]):
        return Stmt(a, b, "fun", {s.at(k + 1)}, words)
    if head == "let":
        e = next((j for j in range(k, b) if s.at(j) == "=" and s.parent[j] == s.parent[k]), b)
        return Stmt(a, b, "val", {t.text for t in s.toks[k + 1 : e] if is_lower(t)}, words)
    if head == "type" and s.at(k + 1) == "instance":
        return Stmt(a, b, "instance", set(), words)
    if head in ("type", "newtype", "effect"):
        # 宣言が束縛する名前を多めに数え、現れる綴りをすべて束縛とみなす
        return Stmt(a, b, "fun", words - BUILTIN_TYPES, words)
    if head == "extern":
        return Stmt(a, b, "fun", {s.at(k + 3)}, words)
    if head in ("module", "with"):
        return Stmt(a, b, head, words, words)
    return Stmt(a, b, "import" if head == "from" else "val", set(), words)


def rec_members(s, k, b):
    """let の番号 k から始まる再帰群の束縛の区間を返す。区間は名前から始まる。"""
    out, a = [], k + 2
    for j in range(k + 2, b):
        if s.parent[j] == s.parent[k] and s.at(j) == "and":
            out.append((a, j))
            a = j + 1
    return out + [(a, b)]


def t_swap(s, rng, names, opts):
    sts = [statement(s, a, b) for a, b in s.statements()]
    for i, st in enumerate(sts):
        if st.kind == "with":
            # with と、その後ろの文は対象にしない
            rest = [x for x in sts[i:]]
            sts = sts[:i]
            break
    else:
        rest = []
    everything = sts + rest
    owner = {}
    for i, st in enumerate(everything):
        for n in st.binds:
            owner.setdefault(n, set()).add(i)
    instances = {i for i, st in enumerate(everything) if st.kind in ("instance", "module")}

    def reach(i):
        """i 番目の文から、参照を繰り返したどって現れる綴り。"""
        seen, todo, words = {i}, [i], set()
        while todo:
            st = everything[todo.pop()]
            words |= st.words
            for j in set().union(*(owner.get(n, set()) for n in st.words)) | instances:
                if j not in seen:
                    seen.add(j)
                    todo.append(j)
        return words

    for i in range(len(sts) - 1):
        x, y = sts[i], sts[i + 1]
        kinds = {x.kind, y.kind}
        # インスタンス宣言と隣の文の組は、文がインスタンスを使うかどうかを綴りから判別できないので、
        # 条件 1 を外すときだけ作る
        inst = opts.fault == "cond1" and "instance" in kinds and kinds & {"fun", "val"} and kinds <= {"fun", "val", "instance"}
        if not inst and not kinds <= {"fun", "val"}:
            continue
        broken = set()
        if inst or x.binds & reach(i + 1) or y.binds & reach(i):
            broken.add("cond1")
        if x.binds & y.binds:
            broken.add("cond2")
        if x.kind == y.kind == "val":
            broken.add("cond3")
        # 同じ名前を束縛する 2 つの文は、参照を綴りで数えるので、条件 1 にも反する
        allowed = {"cond1", "cond2"} if opts.fault == "cond2" else {opts.fault}
        if broken - allowed or opts.fault in ("cond1", "cond2", "cond3") and opts.fault not in broken:
            continue
        a, b = s.text(x.a, x.b), s.text(y.a, y.b)
        yield "swap", s.src, s.replace_spans([(x.a, x.b, b), (y.a, y.b, a)])


def full_signature(s, a, b):
    """関数束縛が完全なシグネチャ(§6.3)を持つか。判別できなければ False を返す。"""
    level, k = s.parent[a], a + 1
    if s.at(k) == "[":
        k = s.partner[k] + 1
    if s.at(k) != "(":
        return False
    end = s.partner[k]
    if not all(any(s.at(j) == ":" and s.parent[j] == k for j in range(x, y)) for x, y in s.split(k + 1, end)):
        return False
    head = []
    for j in range(end + 1, b):
        if s.parent[j] == level and s.at(j) == "=":
            break
        if s.parent[j] == level:
            head.append(s.at(j))
    return bool(head) and head[0] == ":" and "@" in head and "=>" not in head


def t_rec(s, rng, names, opts):
    for k, t in enumerate(s.toks):
        if t.text != "let" or s.at(k + 1) != "rec":
            continue
        # 群の終わりは、同じ深さの次の文の手前である
        end = k + 2
        while end < len(s.toks):
            outside = s.parent[end] < k and s.parent[end] != s.parent[k]
            if outside or s.parent[end] == s.parent[k] and (s.at(end) == ";" or end > k + 3 and s.separates(end)):
                break
            if s.toks[end].text in (")", "]", "}") and s.toks[end].kind == "op" and s.partner.get(s.parent[k]) == end:
                break
            end += 1
        members = rec_members(s, k, end)
        if len(members) < 2:
            continue
        loose = {s.at(a) for a, b in members if not full_signature(s, a, b)}
        excluded = any(loose & {x.text for x in s.toks[a + 1 : b]} - {s.at(a)} for a, b in members)
        if excluded != (opts.fault == "group"):
            continue  # 完全なシグネチャのない束縛を、群のほかの束縛が参照する
        texts = [s.text(a, b) for a, b in members]
        orders = [texts[::-1]]
        if len(set(texts)) > 2:
            order = texts[:]
            while order in (texts, texts[::-1]):
                rng.shuffle(order)
            orders.append(order)
        for order in orders:
            if order != texts:
                yield "rec", s.src, s.replace_spans([(a, b, x) for (a, b), x in zip(members, order)])


TRANSFORMS = {
    "rename": (t_rename, ("fresh", "perm", "pun")),
    "label": (t_label, ("label",)),
    "base": (t_base, ("base",)),
    "alias": (t_alias, ("alias",)),
    "swap": (t_swap, ("swap",)),
    "rec": (t_rec, ("rec",)),
}
KINDS = [k for _, ks in TRANSFORMS.values() for k in ks]
BOTH_ACCEPTED = {"swap", "rec"}  # 受理を保証しない変換
# 逆向きも同じ節の変換になるので、拒否から受理に変わる組も違反になる変換
TWO_WAY = {"label", "base", "alias"}

# ---- 実行と比較 ----


def run(cmd, flags, path, timeout):
    """(終了コード, 標準出力) を返す。時間切れの終了コードは None である。"""
    try:
        r = subprocess.run(
            cmd + flags + [path], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=timeout
        )
        return r.returncode, r.stdout
    except subprocess.TimeoutExpired as e:
        return None, e.stdout or b""


def accepted(r):
    """評価まで進んだか。時間切れは、評価を始めていたとみなす。"""
    return r[0] in (None, 0, 3)


def judge(kind, p, q):
    """前の結果 p と後の結果 q を比べ、(判定, 両方とも受理されたか) を返す。"""
    both = accepted(p) and accepted(q)
    if p[0] is None and q[0] is None:
        if not p[1] or not q[1]:
            return "incomparable", both
        short, long = sorted((p[1], q[1]), key=len)
        return ("timeout" if long.startswith(short) else "DIFF"), both
    if {p[0], q[0]} - {None, 0, 1, 3}:
        return "DIFF", both  # 構文エラーや内部エラーは、型検査での拒否ではない。2 つの結果が同じでも違いに数える
    if p == q:
        return "same", both
    if both or accepted(p) and kind not in BOTH_ACCEPTED or accepted(q) and kind in TWO_WAY:
        return "DIFF", both
    return ("order" if kind in BOTH_ACCEPTED else "newly"), both


def main():
    ap = argparse.ArgumentParser(formatter_class=argparse.RawDescriptionHelpFormatter, description=__doc__)
    ap.add_argument("--impl", action="append", required=True, help="比べるコマンド(空白で区切る)")
    ap.add_argument("--work", required=True, help="作ったプログラムを置くディレクトリ")
    ap.add_argument("--corpus", default=os.path.join(HERE, "corpus"))
    ap.add_argument("--prelude", default=os.path.join(HERE, "..", "..", "diktor", "lib", "prelude.kel"))
    ap.add_argument("--only", action="append", choices=KINDS, help="変換の種類(繰り返せる)")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--timeout", type=float, default=20)
    ap.add_argument("--alias-per-file", type=int, default=5)
    ap.add_argument(
        "--fault", choices=["rename", "label", "cond1", "cond2", "cond3", "group", "kind"], help="条件を 1 つ外して変換する"
    )
    opts = ap.parse_args()
    names = prelude_names(opts.prelude)
    opts.prelude_sigs = kind_sigs(Source(open(opts.prelude, encoding="utf-8").read()))
    kinds = set(opts.only or KINDS)
    os.makedirs(opts.work, exist_ok=True)

    count, pairs = Counter(), []
    for line in open(os.path.join(opts.corpus, "index.tsv"), encoding="utf-8"):
        if line.startswith("#"):
            continue
        path, _, flags = line.rstrip("\n").split("\t")
        flags = [] if flags == "?" else flags.split()
        if flags not in ([], ["--no-prelude"]):
            count["飛ばした: オプション"] += 1
            continue
        try:
            src = open(os.path.join(opts.corpus, path), encoding="utf-8", newline="").read()
        except UnicodeDecodeError:
            count["飛ばした: UTF-8 でない"] += 1
            continue
        s = Source(src)
        if not s.ok:
            count["飛ばした: 字句か括弧の対応"] += 1
            continue
        count["変換を試した"] += 1
        for fn, ks in TRANSFORMS.values():
            if kinds.isdisjoint(ks):
                continue
            rng = random.Random(f"{opts.seed}:{path}:{ks[0]}")
            for kind, before, after in fn(s, rng, names, opts):
                if kind not in kinds:
                    continue
                if before == after:
                    count[f"前後が同じ: {kind}"] += 1
                    continue
                pairs.append((path, kind, flags, before, after, src))
    print("プログラム:", ", ".join(f"{k} {v}" for k, v in sorted(count.items())))

    original = {}  # (コマンド, コーパスのパス) から、変換する前のプログラムの結果

    def compare(job):
        i, (path, kind, flags, before, after, src) = job
        base = os.path.join(opts.work, f"{path[:-4].replace('/', '__')}.{kind}{i}")
        files = (base + ".a.kel", base + ".b.kel")
        for f, text in zip(files, (before, after)):
            with open(f, "w", encoding="utf-8", newline="") as h:
                h.write(text)
        out = []
        for impl in opts.impl:
            cmd = shlex.split(impl)
            for limit in (opts.timeout, opts.timeout * 4):
                p, q = (run(cmd, flags, f, limit) for f in files)
                # 片方だけの時間切れは、制限時間を延ばしてもう 1 度比べる
                if (p[0] is None) == (q[0] is None):
                    break
            verdict, both = judge(kind, p, q)
            if before == src:
                o = p
            else:
                # 前のプログラムは、宣言を足したものである。コーパスのプログラムの結果も調べる
                if (impl, path) not in original:
                    with open(base + ".o.kel", "w", encoding="utf-8", newline="") as h:
                        h.write(src)
                    original[impl, path] = run(cmd, flags, base + ".o.kel", opts.timeout)
                    os.remove(base + ".o.kel")
                o = original[impl, path]
            if verdict == "DIFF" and p == q and o[0] == p[0] and o[0] in CORPUS_ABNORMAL:
                verdict = "broken"  # 変換する前から同じ構文エラーか未実装なので、変換によるものではない
            elif verdict != "DIFF" and accepted(o) and not accepted(p):
                verdict = "DECL"  # 足した宣言が拒否された。前も後も拒否になるので、何も比べていない
            out.append((impl, p, q, verdict, both))
        keep = any(v in ("DIFF", "DECL") for *_, v, _ in out)
        if not keep:
            for f in files:
                os.remove(f)
        return path, kind, files, out

    table = {impl: {k: Counter() for k in KINDS} for impl in opts.impl}
    failed = 0
    with concurrent.futures.ThreadPoolExecutor(opts.jobs) as ex:
        for path, kind, files, out in ex.map(compare, enumerate(pairs)):
            for impl, p, q, verdict, both in out:
                c = table[impl][kind]
                if verdict in ("DIFF", "DECL") and (path, kind) in KNOWN:
                    verdict = "known"
                c["pairs"] += 1
                c["both"] += both
                c[verdict] += 1
                if verdict == "DECL":
                    failed += 1
                    print(f"宣言で拒否: {files[0]}: 足した宣言のないプログラムは受理され、足すと {p[0]} で終わる [{impl}]")
                if verdict == "DIFF":
                    failed += 1
                    print(f"違い: {files[0]} と {os.path.basename(files[1])}: {p[0]} {p[1][:40]!r} と {q[0]} {q[1][:40]!r} [{impl}]")
    for impl in opts.impl:
        print(f"\n{impl}")
        print("種類   組     両方受理  違い  既知  片方だけ受理  拒否から受理  両方時間切れ  比べられない  元が異常  宣言で拒否")
        for k in KINDS:
            c = table[impl][k]
            if c["pairs"]:
                print(
                    f"{k:6} {c['pairs']:5}  {c['both']:8}  {c['DIFF']:4}  {c['known']:4}  {c['order']:12}  {c['newly']:12}"
                    f"  {c['timeout']:12}  {c['incomparable']:12}  {c['broken']:8}  {c['DECL']:10}"
                )
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
