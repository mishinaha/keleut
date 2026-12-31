"""tsvstat の正しさを確かめる例と、時間計測の前に用意する TSV。"""

import shutil

from tsvstat_dist import HEADER, INDEX, cases


def checks():
    tests = cases()

    def table(data, rows, columns, report):
        prefix = f"Rows\t{rows}\nColumns\t{columns}\nMalformed rows\t0\n\n"
        return [], data.encode(), 0, prefix + HEADER + report, ""

    tests["short-help"] = ["-h"], *tests["help"][1:]
    tests["extra"] = ["--help", "雪"], *tests["usage"][1:]
    tests["escape"] = table(
        "\\\t\x1b\r\0\u0085", 0, 2,
        "\\\\\t0\t0\t-\t-\t-\t-\n\\x1B\\x0D\\x00\\x85\t0\t0\t-\t-\t-\t-\n",
    )
    tests["labels"] = table(
        "a\ta\t\n \t\"3\"\t\n# 1\te\u0301\t\n", 2, 3,
        "a\t0\t2\t1\t3\t0/2\t-\na\t0\t2\t2\t3\t0/2\t-\n\t2\t0\t-\t-\t-\t-\n",
    )
    tests["integers"] = table(
        "a\tb\tc\td\n"
        "9223372036854775807\t-9223372036854775808\t+9223372036854775807\t9223372036854775808\n"
        "1\t-1\t-9223372036854775808\t-9223372036854775809\n"
        "-1\t1\t+01\t\n", 3, 4,
        "a\t0\t3\t1\t19\t3/3\toverflow\nb\t0\t3\t1\t20\t3/3\toverflow\n"
        "c\t0\t3\t3\t20\t3/3\t0\nd\t1\t2\t19\t20\t0/2\t-\n",
    )
    tests["decimal"] = table(
        "n\n+\n-\n1_000\n１\n 3\n0x10\n++2\n" + "0" * 5000 + "7\n" + "9" * 5000, 9, 1,
        "n\t0\t9\t1\t5001\t1/9\t7\n",
    )
    tests["bare-cr"] = table("\n\nx\r", 2, 1, "\t1\t1\t2\t2\t0/1\t-\n")
    tests["crlf"] = table(
        "x\n" + "a" * 65533 + "\r\n3\r\n", 2, 1, "x\t0\t2\t1\t65533\t1/2\t3\n",
    )
    for label, tail in [("surrogate", b"\xed\xa0\x80"), ("truncated", b"\xf0\x9f")]:
        tests[label] = ([], b"col\n12\n" + "💡".encode() + tail, 65, "",
                        "tsvstat: 3 行目のバイト位置 4 で UTF-8 が不正です\n")
    return tests


def mixed(out, rows):
    """6 列の表。100 行ごとに列数が 1 個足りない行と 1 個多い行を入れる。"""
    out.write(b"# id\tcity\tdelta\tprice\tlabel\tnote\n")
    for i in range(rows):
        fields = [
            str(100000 + i),
            ("大阪", "札幌", "東京", "福岡", "長崎")[i % 5],
            f"{i % 2001 - 1000:+d}" if i % 11 else "?",
            str(i * 139 % 100000) if i % 7 else "",
            f"item-{i % 1301:04d}",
            ("", "青い空💡", "ok", "e\u0301")[i % 4],
        ]
        if i % 100 == 98:
            fields.pop()
        elif i % 100 == 99:
            fields.append("extra")
        out.write(("\t".join(fields) + "\n").encode())


# 先頭の行を除くと、全て 2 MiB。列数、文字の幅、数値変換、行長を変える。
SHAPES = {
    "ascii": (8, b"abcdefghijklmno"),
    "utf8": (8, "あいうえお".encode()),
    "numbers": (8, b"-12345678901234"),
    "wide": (32, b"abc"),
    "long": (1, b"a" * (2**20 - 1)),
}
SCALES = {"small": 16384, "mixed": 131072, "large": 524288}
CASES = ("help", "empty", "index", "small", "mixed", *SHAPES, "large")


def generate(name, path):
    if name == "index":
        shutil.copyfile(INDEX, path)
    elif name in ("help", "empty"):
        path.write_bytes(b"")
    elif name in SCALES:
        with path.open("wb") as out:
            mixed(out, SCALES[name])
    else:
        width, value = SHAPES[name]
        row = b"\t".join([value] * width) + b"\n"
        count, remainder = divmod(2 << 20, len(row))
        assert remainder == 0
        path.write_bytes(b"\t".join([b"x"] * width) + b"\n" + row * count)
