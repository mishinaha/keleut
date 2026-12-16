//! 比較の前に行う、結果の正規化である。
//!
//! 診断の本文は日本語のメッセージで、LangSpec §18 はこれを評価の結果に含めていない。
//! そこで、期待出力と結果の両方の行に、次の規則を上から順に適用してから比較する。
//!
//! - IRSpec 付録 B の 3 番、4 番、9 番の実行時エラーは、メッセージに `<値>` を書く。
//!   この実行時エラーの行と、`cancel` 節の中で起きたこの実行時エラーを処理系が抑制したときに書く抑制の記録の行は、`<値>` のレコードのフィールドをラベルの順に並べ替える(`kconform::fieldsort::sort_line`)。
//!   付録 B が、ラベルの異なるフィールドどうしの順序をリーダに任せているからである。
//!   長い `<値>` をリーダが途中で打ち切っていて、残った部分にレコードがあるときは、並べ替えではそろえられないので、最初のレコードより後ろを除く。
//!   実行時エラーの行は、この後で種別名の後ろを切り捨てるので、並べ替えで変わるのは抑制の記録の行だけである。
//! - 警告の行(先頭が `⚠ `)は、本文を捨てて `⚠` だけを残す。
//!   行は消さないので、件数と、標準出力との前後関係が残る。
//! - 診断の種別名(`型エラー`、`構文エラー`、`字句エラー`、`実行時エラー`、`import エラー`、`未実装`)に `: ` が続く行は、その種別名の後ろを切り捨てる。
//!   位置(`ファイル:行:桁`)と種別名は残る。
//!
//! 標準出力と標準エラーは、cram と同じく 1 本にまとめて読むので、前後関係もそのまま比較できる。

/// 診断の種別名。
const KINDS: &[&str] = &[
    "型エラー",
    "構文エラー",
    "字句エラー",
    "実行時エラー",
    "import エラー",
    "未実装",
];

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.len() > hay.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

/// 1 行を正規化する。
/// 行は、`.t` に書く形式(先頭に空白 2 個が付く)でも、空白を除いた内容だけでもよい。
pub fn line(l: &[u8]) -> Vec<u8> {
    let sorted = kconform::fieldsort::sort_line(l);
    let l = &sorted[..];
    let (indent, rest) = if l.starts_with(b"  ") {
        l.split_at(2)
    } else {
        l.split_at(0)
    };
    let warn = "⚠ ".as_bytes();
    if rest.starts_with(warn) {
        let mut v = indent.to_vec();
        v.extend_from_slice("⚠".as_bytes());
        return v;
    }
    let mut best: Option<(usize, usize)> = None;
    for k in KINDS {
        let mut pat = k.as_bytes().to_vec();
        pat.extend_from_slice(b": ");
        if let Some(i) = find(rest, &pat) {
            // 種別名の直前は、行の先頭か区切り(空白、`:`)でなければならない。
            let ok = i == 0 || matches!(rest[i - 1], b' ' | b':');
            if ok && best.is_none_or(|(j, _)| i < j) {
                best = Some((i, k.len()));
            }
        }
    }
    match best {
        Some((i, n)) => {
            let mut v = indent.to_vec();
            v.extend_from_slice(&rest[..i + n]);
            v
        }
        None => l.to_vec(),
    }
}

/// 複数の行を、1 行ずつ正規化する。
pub fn lines(ls: &[Vec<u8>]) -> Vec<Vec<u8>> {
    ls.iter().map(|l| line(l)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(s: &str) -> String {
        String::from_utf8(line(s.as_bytes())).unwrap()
    }

    #[test]
    fn 種別の語の後ろを切る() {
        assert_eq!(
            n("  ! bad.kel:1:5: 型エラー: 注釈された型を満たしません"),
            "  ! bad.kel:1:5: 型エラー"
        );
        assert_eq!(
            n("  実行時エラー: 未実装のプリミティブ: nosuch"),
            "  実行時エラー"
        );
        assert_eq!(n("a.kel:2:1: 構文エラー: x"), "a.kel:2:1: 構文エラー");
    }

    #[test]
    fn 警告は印だけを残す() {
        assert_eq!(n("  ⚠ match が非網羅的です"), "  ⚠");
    }

    #[test]
    fn 打ち切りの記録のレコードを並べ替える() {
        assert_eq!(
            n(
                "  cancel 節で例外が抑制されました: パターンに値が一致しません: {c = 3, a = 1, b = 2}"
            ),
            "  cancel 節で例外が抑制されました: パターンに値が一致しません: {a = 1, b = 2, c = 3}"
        );
        // レコードを含まない抑制の記録の行は変わらないので、行の全体を比較することになる。
        assert_eq!(
            n("  cancel 節で例外が抑制されました: ゼロ除算です"),
            "  cancel 節で例外が抑制されました: ゼロ除算です"
        );
        // 実行時エラーの行は、レコードを含んでいても種別名の後ろを切り捨てる。
        assert_eq!(
            n("  実行時エラー: パターンに値が一致しません: {b = 1, a = 2}"),
            "  実行時エラー"
        );
    }

    #[test]
    fn 診断でない行は変えない() {
        assert_eq!(n("  [1, 2]"), "  [1, 2]");
        assert_eq!(n("  x型エラー: y"), "  x型エラー: y");
    }
}
