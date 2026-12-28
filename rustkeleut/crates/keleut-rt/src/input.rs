//! REPL とプログラムで共有する標準入力。先読みしたバイトは同じバッファに残す。

use std::io::{ErrorKind, Read};

/// プロセスの開始時に標準入力(fd 0)が閉じていたかどうかを表す。
///
/// Rust の標準ライブラリは `main` の前に、閉じている fd 0〜2 を `/dev/null` で開き直すので、
/// `main` の中から読むと、閉じていた標準入力は入力の終わりに見える。
/// REPL は読み取りエラーで終了し、プログラムには入力の失敗を返す。
/// 同じ動作にするために、標準ライブラリの初期化より前に実行される `.init_array` の関数で fd 0 を調べておく
/// (CLI が標準出力を調べるのと同じ方法である)。
static STDIN_CLOSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(target_os = "linux")]
mod stdin_probe {
    unsafe extern "C" {
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    }

    /// `fcntl` のコマンド `F_GETFD`(ファイル記述子フラグを読む)の値。
    const F_GETFD: i32 = 1;

    extern "C" fn probe() {
        // SAFETY: fd 0 のファイル記述子フラグを読むだけで、何も変えない。
        if unsafe { fcntl(0, F_GETFD) } == -1 {
            super::STDIN_CLOSED.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    #[used]
    #[unsafe(link_section = ".init_array")]
    static PROBE: extern "C" fn() = probe;
}

/// 起動前から閉じていた標準入力を空の入力と区別する。
pub fn stdin_closed() -> bool {
    STDIN_CLOSED.load(std::sync::atomic::Ordering::Relaxed)
}

/// 標準入力から 1 バイト読む。EOF は -1、読み取りの失敗は -2。
pub(crate) fn read_byte() -> i32 {
    if stdin_closed() {
        return -2;
    }
    let mut byte = [0];
    let mut waits = 0u64;
    let mut stdin = std::io::stdin().lock();
    loop {
        match stdin.read_exact(&mut byte) {
            Ok(()) => return i32::from(byte[0]),
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => return -1,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                // 空の非ブロッキングパイプでは、出力と同じく少し待って再試行する。
                waits = (waits + 1).min(50);
                std::thread::sleep(std::time::Duration::from_millis(waits));
            }
            Err(_) => return -2,
        }
    }
}
