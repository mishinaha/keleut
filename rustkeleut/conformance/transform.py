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
          新しい綴りは、ソースの識別子とプレリュードの名前のどれとも違うものを選ぶ
          (base と alias が足すエイリアスの名前も同じ)
  perm    改名。変数の綴りどうし、型パラメータの綴りどうしを入れ替える(§18.1)
  pun     フィールドの省略記法を {a = a} の形に書き直す(§18.1 の改名の準備)
  swap    トップレベルの隣り合う 2 つの文を入れ替える(§18.2)
  rec     再帰群の束縛を並べ替える(§18.2)
  label   型とレコードのパターンのラベルを並べ替える(§18.3)。並べ替えられる並びを、全部同時に並べ替える
          型は、注釈、型エイリアスの右辺、コンストラクタのフィールドに書いたものである
          パターンは、case の節、let と with の左辺、関数束縛と無名関数の引数に書いたものである
  label1  label と同じ並びを、1 つだけ並べ替える。並びが 2 つ以上あるプログラムで、並びごとに 1 組を作る
          全部同時に並べ替えると、2 つの変化が打ち消し合うことがあるからである
  base    基本型を型エイリアスに置き換える(§18.4)
          基本型の綴りを宣言し直すか、型パラメータに使うプログラムは見送る(「見送った」に数える)
  alias   型の部分式を型エイリアスに置き換える(§18.4)

結果の比べ方
  fresh、perm、pun では、前が受理されれば、後も受理され、標準出力と終了コードが同じである。
  label、label1、base、alias では、逆向きも変換なので、受理されるかどうかも、標準出力と終了コードも同じである。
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

§18 の保証の外の検査
  診断と警告のメッセージは、評価の結果に含まれない(§18)。次の 3 つは §18 の違反ではないが、
  型検査が書いた順に依存する箇所の手掛かりになるので、違いと同じく、組を残して終了コード 1 で終わる。
  診断が違う    label、label1、base の、前も後も拒否される組で、標準エラーの診断を比べる。
                ファイル名と位置を除き、base のエイリアスの名前を基本型に戻し、行ごとに単語を整列して比べる。
                警告の行は、最初の「。」までを比べる(反例は比べない)。
                違えば、拒否の理由が入れ替わっていないかを調べる。
  警告が違う    前も後も受理される組で、警告の種類(⚠ で始まる行の最初の「。」まで)の多重集合を比べる。
  式を評価しない宣言どうしの組で受理が変わる
                swap の組のうち、2 つの文がどちらも初期化で式を評価しない宣言(関数束縛、let rec、
                type、newtype、effect、extern)で、参照をたどっても式を評価する文に届かない組では、
                受理されるかどうかも比べる。§18.2 は受理を保証しないので、順序に依存する判断の候補である。
  残すと決めた違いは、検査ごとの表 KNOWN_DIAG、KNOWN_WARN、KNOWN_FUN に載せる。
  表の「拒否どうし」は、前も後も終了コード 1 で、標準出力も同じ組の数である。
  表の「警告のある組」は、受理どうしの組のうち、前か後に警告のある組の数で、「警告が違う」と「既知の警告」の組を含む。

--fault は、条件を 1 つ外して変換する。違いを検出できることを確かめるときに使う。
  条件を外した組は、診断も警告も受理も変わって当然なので、--fault を付けた実行では、
  §18 の保証の外の検査を行わない。--fault label を付けた実行では、label1 の組を作らない。
  rename        1 つの出現だけ、名前を変えない
  label         同じラベルどうしも入れ替える
  cond1〜cond3  §18.2 の条件 1〜3 のどれかに反する 2 つの文だけを入れ替える
                cond1 では、インスタンス宣言と隣の文も入れ替える
  kind          alias が作るエイリアスに、カインドの注釈を書かない(「宣言で拒否」が出る)

比べて違いか「宣言で拒否」か §18 の保証の外の検査の違いがあれば、その組を DIR に残して終了コード 1 で終わる。
保証の外の検査で残した組には、2 つの標準エラーを書いたファイル(.diag)を添える。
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

    def alias_keyword(self, k):
        """ファイル別名の as を、変数名としての as と区別する。"""
        return self.at(k) == "as" and self.at(k - 2) == "import" and self.toks[k - 1].kind == "str"

    def separates(self, k):
        """k-1 番目と k 番目のトークンの間が、文の区切りになるか(付録 A.3)。どちらも括弧の外にあるとする。"""
        a, b = self.toks[k - 1], self.toks[k]
        ends = a.kind in ("id", "num", "str", "hash") and (a.text not in KEYWORDS or a.text in ("true", "false"))
        ends = ends or a.text in (")", "]", "}", "???")
        begins = b.kind in ("id", "num", "str", "hash") and b.text not in KEYWORDS or b.text in STARTERS
        if b.text == "import":
            # from "…" の続きの import と、別のファイルに別名を付ける import を分ける。
            begins = k + 1 < len(self.toks) and self.toks[k + 1].kind == "str"
        if self.alias_keyword(k) or self.alias_keyword(k - 1):
            return False
        return ends and begins and self.newline_between(k - 1, k)

    def statements(self, a=0, end=None, level=-1):
        """トップレベルの文の区間 [(a, b)] を返す。

        a、end、level を渡すと、level 番目の開き括弧が囲む区間 a〜end の直下の文を返す。
        """
        out = []
        end = len(self.toks) if end is None else end
        for k in range(a, end):
            if self.parent[k] != level or self.toks[k].text in (")", "]", "}") and self.toks[k].kind == "op":
                continue
            if self.at(k) == ";":
                if a < k:
                    out.append((a, k))
                a = k + 1
            elif k > a and self.separates(k):
                out.append((a, k))
                a = k
        if a < end:
            out.append((a, end))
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
    if s.alias_keyword(k):
        return "other"  # import "…" as M の as は文脈キーワード
    if p in ("val", "perform", "import") or n == ".":
        return "other" if n != "." or p in ("val", "perform", "import") else "var"
    if b == "{" and s.at(e - 1) == "import":
        return "other"
    if b == "{":
        if p == "with" and e == k - 3 and n == "=":
            return "label"  # レコードの更新 {r with a = 1}
        if p == "with" and e == k - 3 and n in (",", "}"):
            return "pun"  # レコードの更新の、with の直後の省略記法 {r with a, b = 1}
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
            if (p == ":" and b == "[") or s.alias_keyword(k - 1):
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


def taken_spellings(s, names):
    """新しい名前に使えない綴り。ソースの識別子と、プレリュードの名前である。"""
    return {t.text for t in s.toks if t.kind == "id"} | names[0] | names[1]


def numbered(prefix, taken):
    """prefix に番号と _ を付けた綴りのうち、taken にないものを、番号の小さい順に作る。"""
    i = 0
    while True:
        w = f"{prefix}{i}_"
        if w not in taken:
            yield w
        i += 1


def unused(stem, taken):
    """taken にない綴りを返す。stem がすでにあれば、番号と _ を付ける。"""
    return stem if stem not in taken else next(numbered(stem, taken))


def t_rename(s, rng, names, opts):
    low, up = rename_targets(s, names)
    both = {**low, **up}
    if any(kind == "pun" for occ in low.values() for _, kind in occ):
        yield "pun", s.src, apply_renames(s, low, {}, False)
    if both:
        # 新しい綴りは、ソースの識別子とプレリュードの名前のどれとも違うものを選ぶ
        taken = taken_spellings(s, names)
        m = dict(zip(sorted(low), numbered("zq", taken)))
        m.update(zip(sorted(up), numbered("Zq", taken)))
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
    """型を書く位置を、(先頭の番号, 部分式の列, 宣言の種類, pub か, 名前のカインド) の列で返す。

    宣言の種類の ctor は、コンストラクタの名前のないフィールドの型である。
    """
    out, stmt, pub, done = [], "", False, -1
    groups = {}
    for k, t in enumerate(s.toks):
        if t.kind == "id" and t.text in ("let", "newtype", "type", "effect", "extern", "val", "with", "and"):
            stmt = t.text
            if stmt == "and":
                # 同じブロックの let rec の公開指定を引き継ぐ。
                stmt, pub = "let", groups.get(s.parent[k], False)
            elif stmt == "let":
                offset = 3 if s.at(k - 2) == "extern" else 1
                pub = groups[s.parent[k]] = s.at(k - offset) == "pub"
            elif stmt != "val":
                # クラスの val は type class に付いた公開指定を引き継ぐ。
                pub = s.at(k - 1) == "pub"
        if k < done or t.kind != "op":
            continue
        e = s.parent[k]
        if t.text == "(" and stmt == "newtype" and e == -1 and is_upper(s.toks[k - 1]) and s.at(k - 2) in ("=", "|") and k in s.partner:
            # トップレベルの newtype のコンストラクタの、名前のないフィールドの型
            for a, b in s.split(k + 1, s.partner[k]):
                if any(s.at(j) == ":" and s.parent[j] == k for j in range(a, b)):
                    continue
                try:
                    _, parts, kinds = parse_type(s, a, sigs, "Type")
                except (NotAType, IndexError, TypeError):
                    continue
                out.append((a, parts, "ctor", pub, kinds))
            continue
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
        out.append((start, parts, stmt, pub, kinds))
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
        if t.text == "(" and t.kind == "op" and k in s.partner and param_list(s, k):
            # 関数束縛と無名関数の引数のパターンは、引数の型の注釈の : の手前までである
            for a, b in s.split(k + 1, s.partner[k]):
                b = next((j for j in range(a, b) if s.at(j) == ":" and s.parent[j] == k), b)
                out += [brace_items(s, j) for j in range(a, b) if s.at(j) == "{" and s.toks[j].kind == "op"]
        if t.text == "with" and t.kind == "id":
            # with の左辺のパターンは、同じ深さの = か : まで続く。レコードの更新の with では、この区間はラベルだけである
            j = k + 1
            while j < len(s.toks) and s.parent[j] >= s.parent[k] and not (s.parent[j] == s.parent[k] and s.at(j) in ("=", ":")):
                if s.at(j) == "{" and s.toks[j].kind == "op":
                    out.append(brace_items(s, j))
                j += 1
    # 同じ並びを 2 つの規則が拾うことがあるので、重複を除く
    out = sorted({tuple(g) for g in out})
    return [list(g) for g in out if len(g) > 1 and not any(head_name(s, x) in rows for x, _ in g)]


def param_list(s, k):
    """k 番目の ( が、関数束縛(let、let rec、and)か無名関数(fn)の引数の並びを開くか。"""
    if s.at(k - 1) == "fn":
        return True
    h = k - 1
    if s.at(h) == "]":
        h = next((o for o, c in s.partner.items() if c == h), 0) - 1  # 型パラメータの並びの前
    return h >= 1 and is_lower(s.toks[h]) and s.at(h - 1) in ("let", "rec", "and")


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
    # 全部を同時に変えると、2 つの変化が打ち消し合うことがある。並びが 2 つ以上あるときは、1 つだけを並べ替えた組も作る
    groups = sorted(label_groups(s))
    if len(groups) > 1 and opts.fault != "label":
        for g in groups:
            new = shuffled([s.text(*x) for x in g], lambda x: re.match(r"#?\w+", x).group(), rng)
            if new is None:
                continue
            one = s.replace_spans([(a, b, x) for (a, b), x in zip(g, new)])
            if Source(one).ok and one != s.src:
                yield "label1", s.src, one


# ---- 型エイリアス(§18.4) ----


def add_decl(s, decl):
    """先頭の import を元の順序で残し、その後の最初の文の前に宣言を足す。"""
    for k, _ in s.statements():
        if s.at(k) not in ("from", "import"):
            i = s.toks[k].start
            return s.src[:i] + decl + s.src[i:]
    return None


def binder(s, k):
    """k 番目の [ が、宣言の名前の後ろの型パラメータの並びを開くか。"""
    return s.at(k - 2) in ("let", "rec", "and", "type", "newtype", "class", "val", "effect") or s.at(k - 1) == "instance"


def t_base(s, rng, names, opts):
    """基本型をすべてエイリアスに替える。

    基本型の綴りを宣言し直すか、型パラメータに使うファイルは見送る。出現がどの宣言を指すかを、字句から決められないからである。
    """
    used, new = set(), {}
    for k, t in enumerate(s.toks):
        if t.text not in BASE_TYPES or t.kind != "id":
            continue
        b = s.at(s.parent[k]) if s.parent[k] >= 0 else ""
        if s.at(k - 1) in ("type", "newtype", "effect", "class", "module") or s.alias_keyword(k - 1) or b == "[" and binder(s, s.parent[k]):
            opts.skipped["見送った: base(基本型の綴りの宣言)"] += 1
            return
    taken = taken_spellings(s, names)
    alias = {u: unused("Zq" + u, taken) for u in BASE_TYPES}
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
        new[k] = alias[t.text]
        used.add(t.text)
    decl = "".join(f"type {alias[u]} = {u}\n" for u in sorted(used))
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
        if t.text == "[" and binder(s, k):
            for a, _ in s.split(k + 1, s.partner.get(k, k + 1)):
                tparams.add(s.at(a))
    shadowed = tparams & (declared | modules | set(prelude_upper))
    sites = []
    for start, parts, stmt, pub, kinds in type_sites(s, sigs):
        if stmt in ("type", "effect", "ctor"):
            continue  # 操作の型と、エイリアスの宣言の右辺と、コンストラクタの名前のないフィールドの型
        for a, b, kind, want in parts:
            inner = [q for q in parts if a <= q[0] and q[1] <= b]
            if kind == "name" or pub and any(q[2] == "bare_arrow" for q in inner):
                continue  # 公開宣言で @ が欠けた矢印を非公開の別名に移すと、その誤りが消える
            if want not in ("Type", "EffectRow"):
                continue  # リージョンの位置にはエイリアスを書けない。カインドを字句から決められない位置も除く
            if kind == "union" and a > start and s.at(a - 1) == "|" or kind == "case" and "|" in (s.at(a - 1), s.at(b)):
                continue
            sites.append((a, b, want, kinds))
    rng.shuffle(sites)
    fresh = unused("ZqAlias", taken_spellings(s, names))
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
        decl = f"type {fresh}" + (f"[{', '.join(heads)}]" if heads else "") + f"{result} = {body}\n"
        use = fresh + (f"[{', '.join(params)}]" if params else "")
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
    return Stmt(a, b, "import" if head in ("from", "import") else "val", set(), words)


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
    reached = {}  # 文の番号から、参照をたどって届く文の番号の集合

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
        reached[i] = seen
        return words

    def closure(i):
        if i not in reached:
            reach(i)
        return reached[i]

    def evaluates(st):
        """文が、初期化で式を評価するか。

        モジュールは、直下の文(入れ子のモジュールでは、その直下の文)のどれかが評価すれば、評価するとみなす。
        関数の本体の中の let は、初期化では評価しないので数えない。本体を読めないモジュールは、評価するとみなす。
        """
        if st.kind in ("val", "with"):
            return True
        if st.kind != "module":
            return False
        k = next((j for j in range(st.a, st.b) if s.at(j) == "{" and s.toks[j].kind == "op"), None)
        if k is None or k not in s.partner or s.at(k - 2) != "module":
            return True
        return any(evaluates(statement(s, a, b)) for a, b in s.statements(k + 1, s.partner[k], k))

    evaluating = {i for i, st in enumerate(everything) if evaluates(st)}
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
        # 2 つとも初期化で式を評価しない宣言で、参照をたどっても式を評価する文に届かない組には、印を付ける
        pure = x.kind == y.kind == "fun" and not evaluating & (closure(i) | closure(i + 1))
        yield "swap", s.src, s.replace_spans([(x.a, x.b, b), (y.a, y.b, a)]), pure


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
        # 完全なシグネチャを持たない束縛も、群全体の終わりまで単相のまま共有する。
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
    "label": (t_label, ("label", "label1")),
    "base": (t_base, ("base",)),
    "alias": (t_alias, ("alias",)),
    "swap": (t_swap, ("swap",)),
    "rec": (t_rec, ("rec",)),
}
KINDS = [k for _, ks in TRANSFORMS.values() for k in ks]
BOTH_ACCEPTED = {"swap", "rec"}  # 受理を保証しない変換
# 逆向きも同じ節の変換になるので、拒否から受理に変わる組も違反になる変換
TWO_WAY = {"label", "label1", "base", "alias"}

# ---- §18 の保証の外の検査 ----
#
# 診断と警告のメッセージは、評価の結果に含まれない(§18)。次の 3 つの違いは §18 の違反ではないが、
# 型検査が書いた順に依存する箇所の手掛かりになるので、違いと同じく組を残して終了コード 1 で終わる。
# 残すと決めた違いは、検査ごとの表に (番号を除いたコーパスのパス, 変換の種類): 理由 の形で載せる。
# コーパスの番号は、試験に小例を足すとずれるので、キーに入れない。
# swap、label1、alias は 1 つずつ変える種類なので、1 つのキーが、そのファイルのその種類の組の全部を、
# その検査に限って既知にする。載せるときは、理由に、載せた時点の組の数を書く。

# 拒否どうしの組で診断を比べる変換。名前を変えず、変化が打ち消し合うことのある種類である
DIAG = {"label", "label1", "base"}
ROW = "行の要素を書いた順に調べるので、誤りが 2 つある行では、先に書いた要素の誤りを報告する(1 組)"
EFF = "エフェクト行の位置に書いた Type の型への診断は、基本型とエイリアスで文が違う(1 組)"
# 残すと決めた、拒否どうしの組の診断の違い
KNOWN_DIAG = {
    ("invariants/labelkindtype_a.kel", "label"): ROW,
    ("invariants/labelkindtype_b.kel", "label"): ROW,
    ("invariants/labelidtype_a.kel", "label"): ROW,
    ("invariants/labelidtype_b.kel", "label"): ROW,
    ("kind_annot/arg1.kel", "base"): EFF,
    ("kind_annot/arg4.kel", "base"): EFF,
    ("kind_annot/unused1.kel", "base"): EFF,
    ("kinds/kinderr2.kel", "base"): EFF,
}
# 残すと決めた、式を評価しない宣言どうしの組の受理の違い(swap)
KNOWN_FUN = {}
# 残すと決めた、受理どうしの組の警告の違い
KNOWN_WARN = {}
# 検査の名前から、(既知の表, 既知の数を数える名前, 報告の文)
CHECKS = {
    "diag": (KNOWN_DIAG, "known_diag", "診断が違う(§18 の保証の外。拒否の理由が入れ替わっていないかを調べる)"),
    "fun": (
        KNOWN_FUN,
        "known_fun",
        "式を評価しない宣言どうしの組で受理が変わる(§18.2 は受理を保証しない。違反ではなく、順序に依存する判断の候補である)",
    ),
    "warn": (KNOWN_WARN, "known_warn", "警告が違う(§18 の保証の外。警告の種類と個数が、変換で変わる)"),
}

# ---- 実行と比較 ----


def run(cmd, flags, path, timeout):
    """(終了コード, 標準出力, 標準エラー) を返す。時間切れの終了コードは None で、標準エラーは空である。"""
    try:
        r = subprocess.run(
            cmd + flags + [path], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout
        )
        return r.returncode, r.stdout, r.stderr
    except subprocess.TimeoutExpired as e:
        return None, e.stdout or b"", b""


WORD = re.compile(r"\w+|\S")
# 診断の行の、ファイル名と位置。import したファイルの警告は、位置を持たない
PLACE = re.compile(r"(?<!\S)\S*\.kel:(\d+:\d+)?")
# base が作るエイリアスの綴り(unused が番号を付けたものを含む)
BASE_ALIAS = re.compile(r"\bZq(" + "|".join(BASE_TYPES) + r")(\d+_)?\b")


def without_place(line):
    """行から、ファイル名と位置を除く。長い行は、先頭の 4,096 文字だけを見る。"""
    return PLACE.sub("", line[:4096]) + line[4096:] if ".kel:" in line else line


def diagnostics(err):
    """標準エラーの行を、ファイル名と位置を除き、行ごとに単語を整列して返す。

    単語を整列するのは、型の表示の中のラベルの順と、それに伴う型変数の名前の振り直しを、違いに数えないためである。
    base が作ったエイリアスの名前は、基本型の名前に戻す。
    警告の行(⚠ で始まる行)は、warnings と同じく、最初の「。」までを比べる。
    「。」より後ろの反例は、ラベルを並べ替えると、別の値に替わることがあるからである。
    1 行の中で語が入れ替わるだけの違いは、見逃す。
    """
    out = []
    for line in err.decode("utf-8", "replace").splitlines():
        if line.startswith("⚠"):
            line = line.split("。")[0]
        line = BASE_ALIAS.sub(r"\1", without_place(line))
        out.append(" ".join(sorted(WORD.findall(line))))
    return out


def warnings(err):
    """標準エラーの警告の種類を、整列した列で返す。種類は、⚠ で始まる行の最初の「。」までである。

    「。」より後ろの反例と説明は、文の順で入れ替わることがあるので比べない。節の番号と操作の名前は、そのまま比べる。
    """
    lines = err.decode("utf-8", "replace").splitlines()
    return sorted(without_place(line.split("。")[0]) for line in lines if line.startswith("⚠"))


def outside(kind, pure, p, q, verdict, both):
    """§18 の保証の外の検査を行い、違いのあった検査の名前("diag"、"fun"、"warn")を返す。

    違いがなければ、警告のある受理どうしの組では "warned"、ほかでは "" を返す。
    表の「警告のある組」は、"warned" の組に、警告が違う組と既知の警告の組を足した数である。
    p と q は run の結果、verdict と both は judge の結果、pure は式を評価しない宣言どうしの組の印である。
    """
    if pure and verdict == "order":
        return "fun"
    if verdict != "same" or p[0] is None:
        return ""
    if p[0] == 1 and kind in DIAG and diagnostics(p[2]) != diagnostics(q[2]):
        return "diag"
    if both and (p[2] or q[2]):
        a, b = warnings(p[2]), warnings(q[2])
        return "warn" if a != b else "warned" if a else ""
    return ""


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
        "--fault", choices=["rename", "label", "cond1", "cond2", "cond3", "kind"], help="条件を 1 つ外して変換する"
    )
    opts = ap.parse_args()
    opts.skipped = Counter()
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
            for kind, before, after, *pure in fn(s, rng, names, opts):
                if kind not in kinds:
                    continue
                if before == after:
                    count[f"前後が同じ: {kind}"] += 1
                    continue
                pairs.append((path, kind, flags, before, after, src, pure == [True]))
    count.update(opts.skipped)
    print("プログラム:", ", ".join(f"{k} {v}" for k, v in sorted(count.items())))

    original = {}  # (コマンド, コーパスのパス) から、変換する前のプログラムの結果

    def compare(job):
        i, (path, kind, flags, before, after, src, pure) = job
        base = os.path.join(opts.work, f"{path[:-4].replace('/', '__')}.{kind}.{i}")
        files = (base + ".a.kel", base + ".b.kel")
        for f, text in zip(files, (before, after)):
            with open(f, "w", encoding="utf-8", newline="") as h:
                h.write(text)
        out = []
        for impl in opts.impl:
            cmd = shlex.split(impl)
            for limit in (opts.timeout, opts.timeout * 4):
                pe, qe = (run(cmd, flags, f, limit) for f in files)
                # 片方だけの時間切れは、制限時間を延ばしてもう 1 度比べる
                if (pe[0] is None) == (qe[0] is None):
                    break
            p, q = pe[:2], qe[:2]
            verdict, both = judge(kind, p, q)
            if before == src:
                o = p
            else:
                # 前のプログラムは、宣言を足したものである。コーパスのプログラムの結果も調べる
                if (impl, path) not in original:
                    with open(base + ".o.kel", "w", encoding="utf-8", newline="") as h:
                        h.write(src)
                    original[impl, path] = run(cmd, flags, base + ".o.kel", opts.timeout)[:2]
                    os.remove(base + ".o.kel")
                o = original[impl, path]
            if verdict == "DIFF" and p == q and o[0] == p[0] and o[0] in CORPUS_ABNORMAL:
                verdict = "broken"  # 変換する前から同じ構文エラーか未実装なので、変換によるものではない
            elif verdict != "DIFF" and accepted(o) and not accepted(p):
                verdict = "DECL"  # 足した宣言が拒否された。前も後も拒否になるので、何も比べていない
            # 条件を外した組は、診断も警告も受理も変わって当然なので、保証の外の検査は行わない
            extra = "" if opts.fault else outside(kind, pure, pe, qe, verdict, both)
            if extra in CHECKS and (re.sub(r"/\d+-", "/", path), kind) in CHECKS[extra][0]:
                extra = CHECKS[extra][1]
            if extra in CHECKS:
                with open(base + f".{len(out)}.diag", "w", encoding="utf-8") as h:
                    h.write(f"{impl}: {CHECKS[extra][2]}\n")
                    for f, r in zip(files, (pe, qe)):
                        h.write(f"--- {os.path.basename(f)}: 終了コード {r[0]}\n{r[2].decode('utf-8', 'replace')}")
            out.append((impl, p, q, verdict, both, extra))
        keep = any(v in ("DIFF", "DECL") or x in CHECKS for *_, v, _, x in out)
        if not keep:
            for f in files:
                os.remove(f)
        return path, kind, files, pure, out

    table = {impl: {k: Counter() for k in KINDS} for impl in opts.impl}
    failed = 0
    with concurrent.futures.ThreadPoolExecutor(opts.jobs) as ex:
        for path, kind, files, pure, out in ex.map(compare, enumerate(pairs)):
            for n, (impl, p, q, verdict, both, extra) in enumerate(out):
                c = table[impl][kind]
                if verdict in ("DIFF", "DECL") and (path, kind) in KNOWN:
                    verdict = "known"
                c["pairs"] += 1
                c["both"] += both
                c[verdict] += 1
                c["rejected"] += verdict == "same" and p[0] == 1
                c["pure"] += pure
                c[extra] += 1
                c["warned_all"] += extra in ("warned", "warn", "known_warn")
                if extra in CHECKS:
                    failed += 1
                    diag = f"{os.path.basename(files[0])[:-6]}.{n}.diag"
                    print(f"{CHECKS[extra][2]}: {files[0]} と {os.path.basename(files[1])}(標準エラーは {diag}) [{impl}]")
                if verdict == "DECL":
                    failed += 1
                    print(f"宣言で拒否: {files[0]}: 足した宣言のないプログラムは受理され、足すと {p[0]} で終わる [{impl}]")
                if verdict == "DIFF":
                    failed += 1
                    print(f"違い: {files[0]} と {os.path.basename(files[1])}: {p[0]} {p[1][:40]!r} と {q[0]} {q[1][:40]!r} [{impl}]")
    for impl in opts.impl:
        print(f"\n{impl}")
        print(
            "種類   組     両方受理  違い  既知  片方だけ受理  拒否から受理  両方時間切れ  比べられない  元が異常  宣言で拒否"
            "  拒否どうし  診断が違う  既知の診断  警告のある組  警告が違う  既知の警告  宣言どうしの組  受理が変わる  既知の受理"
        )
        for k in KINDS:
            c = table[impl][k]
            if not c["pairs"]:
                continue

            def cell(name, width, on=True):
                """保証の外の検査の列。その検査を行わない種類と、--fault を付けた実行では - を書く。"""
                return f"{c[name]:{width}}" if on and not opts.fault else " " * (width - 1) + "-"

            print(
                f"{k:6} {c['pairs']:5}  {c['both']:8}  {c['DIFF']:4}  {c['known']:4}  {c['order']:12}  {c['newly']:12}"
                f"  {c['timeout']:12}  {c['incomparable']:12}  {c['broken']:8}  {c['DECL']:10}  {c['rejected']:10}"
                f"  {cell('diag', 10, k in DIAG)}  {cell('known_diag', 10, k in DIAG)}"
                f"  {cell('warned_all', 12)}  {cell('warn', 10)}  {cell('known_warn', 10)}"
                f"  {cell('pure', 14, k == 'swap')}  {cell('fun', 12, k == 'swap')}  {cell('known_fun', 10, k == 'swap')}"
            )
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
