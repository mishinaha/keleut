// crates/keleut-wasm/src/launch.rs の変更の骨組み。コンパイルしていない。
/// 残っている一時ディレクトリを削除してよい、最後の更新からの経過時間。
const STALE_AGE: std::time::Duration = std::time::Duration::from_secs(600);

/// ディレクトリの更新時刻が [`STALE_AGE`] 以上前なら真を返す。
///
/// 更新時刻を読めないときと、更新時刻が現在より後のとき(時計のずれ)は偽を返す。
fn is_old(m: &std::fs::Metadata) -> bool {
    m.modified()
        .ok()
        .and_then(|t| std::time::SystemTime::now().duration_since(t).ok())
        .is_some_and(|d| d >= STALE_AGE)
}
// sweep_stale の削除の条件:
//   r != 0 && errno == ESRCH
//     && e.metadata().is_ok_and(|m| m.is_dir() && is_old(&m))     // DirEntry::metadata はシンボリックリンクをたどらない

#[cfg(test)]
mod sweep_tests {
    use super::*;
    /// Linux の PID の上限(4,194,304)より大きいので、どの名前空間にも存在しない。
    const DEAD: i32 = i32::MAX;
    #[test]
    fn 作ったプロセスがなく_更新時刻が古いものだけを削除する() {
        let base = std::env::temp_dir().join(format!("keleut-sweep-test-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let now = std::time::SystemTime::now();
        let hour = std::time::Duration::from_secs(3600);
        let mk = |name: String, t: std::time::SystemTime| {
            let p = base.join(name);
            std::fs::create_dir(&p).unwrap();
            std::fs::write(p.join("main.mjs"), "").unwrap();      // 更新時刻が変わるので、set_modified より前に書く
            std::fs::File::open(&p).unwrap().set_modified(t).unwrap();
            p
        };
        let old = mk(format!("{TEMP_PREFIX}{DEAD}-0-1"), now - hour);
        let keep = [
            mk(format!("{TEMP_PREFIX}{DEAD}-0-2"), now),                       // 新しい
            mk(format!("{TEMP_PREFIX}{DEAD}-0-3"), now + hour),                // 未来
            mk(format!("{TEMP_PREFIX}{}-0-4", std::process::id()), now - hour), // 自分
            mk(format!("{TEMP_PREFIX}x-0-5"), now - hour),                     // PID を読めない
            mk("other-1".to_string(), now - hour),                             // 接頭辞が違う
        ];
        sweep_stale(&base);
        assert!(!old.exists());
        for p in &keep { assert!(p.exists(), "{}", p.display()); }
        let _ = std::fs::remove_dir_all(&base);
    }
}
