"""examples/tsvstat.kel と同じ入力を集計する Python 版。"""

import os
import sys

USAGE = "usage: tsvstat [-h | --help] < input.tsv\n"
MIN = -(1 << 63)
MAX = (1 << 63) - 1


def write(stream, text):
    try:
        stream.buffer.write(text.encode("utf-8"))
        stream.buffer.flush()
    except OSError:
        # 終了時にもう一度バッファをフラッシュして終了コードが変わるのを防ぐ。
        os._exit(74)


def fail(status, text):
    write(sys.stderr, text)
    sys.exit(status)


def read_line(number):
    try:
        raw = sys.stdin.buffer.readline()
    except OSError:
        fail(74, f"tsvstat: {number} 行目で標準入力を読めません\n")
    if not raw:
        return None
    if raw.endswith(b"\n"):
        raw = raw[:-1].removesuffix(b"\r")
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError as err:
        fail(65, f"tsvstat: {number} 行目のバイト位置 {err.start} で UTF-8 が不正です\n")


def integer(s):
    digits = s[1:] if s[0] in "+-" else s
    if not digits.isascii() or not digits.isdecimal():
        return None
    # int の桁数制限にかからないように、先頭の 0 を除いてから範囲を調べる。
    digits = digits.lstrip("0")
    if len(digits) > 19:
        return None
    n = int(digits or "0")
    if s[0] == "-":
        n = -n
    return n if MIN <= n <= MAX else None


def escape(c):
    if c == "\\":
        return "\\\\"
    if ord(c) < 32 or 127 <= ord(c) < 160:
        return f"\\x{ord(c):02X}"
    return c


class Column:
    __slots__ = ("count", "shortest", "longest", "integers", "total")

    def __init__(self):
        self.count = self.shortest = self.longest = self.integers = self.total = 0

    def add(self, s):
        if not s:
            return
        length = len(s)
        if not self.count or length < self.shortest:
            self.shortest = length
        if length > self.longest:
            self.longest = length
        self.count += 1
        n = integer(s)
        if n is not None:
            self.integers += 1
            if self.total is not None:
                x = self.total + n
                self.total = x if MIN <= x <= MAX else None

    def report(self, name, valid):
        label = "".join(map(escape, name))
        lengths = f"{self.shortest}\t{self.longest}" if self.count else "-\t-"
        ratio = f"{self.integers}/{self.count}" if self.count else "-"
        total = "overflow" if self.total is None else str(self.total) if self.integers else "-"
        return f"{label}\t{valid - self.count}\t{self.count}\t{lengths}\t{ratio}\t{total}\n"


def main():
    if sys.argv[1:] in (["-h"], ["--help"]):
        write(sys.stdout, USAGE + "標準入力の UTF-8 の TSV を読み、先頭行を列名として列ごとに集計します。\n")
        return
    if len(sys.argv) > 1:
        fail(64, USAGE)
    header = read_line(1)
    names = [] if header is None else header.removeprefix("\ufeff").removeprefix("# ").split("\t")
    columns = [Column() for _ in names]
    rows = bad = 0
    first = ""
    while names and (line := read_line(rows + 2)) is not None:
        rows += 1
        fields = line.split("\t")
        if len(fields) != len(names):
            if bad == 0:
                first = f"First malformed line\t{rows + 1}\nFields on that line\t{len(fields)}\n"
            bad += 1
            continue
        for col, s in zip(columns, fields):
            col.add(s)
    output = [f"Rows\t{rows}\nColumns\t{len(names)}\nMalformed rows\t{bad}\n{first}",
              "\nColumn\tEmpty\tNon-empty\tMin chars\tMax chars\tIntegers\tSum\n"]
    for name, col in zip(names, columns):
        output.append(col.report(name, rows - bad))
    write(sys.stdout, "".join(output))


if __name__ == "__main__":
    main()
