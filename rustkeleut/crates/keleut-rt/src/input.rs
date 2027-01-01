//! REPL とプログラムで共有する標準入力。先読みしたバイトは同じバッファに残す。

use crate::error::Stop;
use keleut_lir::N_ALLOC_MAX;
use std::io::{BufRead, ErrorKind, Read};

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
                wait(&mut waits);
            }
            Err(_) => return -2,
        }
    }
}

fn wait(waits: &mut u64) {
    *waits = (*waits + 1).min(50);
    std::thread::sleep(std::time::Duration::from_millis(*waits));
}

/// 標準ライブラリの `Source.Line` に対応する。誤りの位置は行頭からのバイト数。
#[derive(Debug, PartialEq)]
pub(crate) enum Line<T> {
    Text(T),
    Eof,
    InvalidUtf8(i32),
    IoError,
}

/// LF までを読み、文字列を一度だけ作る。行がバッファ内に収まれば直接 `make` に渡す。
/// 収まらない場合だけ部分行を保存する。バッファの末尾で途切れた UTF-8 の文字は
/// 次の断片と一緒に検査する。LF が継続バイトの位置に来たときも LF まで消費する。
pub(crate) fn read_line<T>(
    input: &mut impl BufRead,
    make: impl FnOnce(&[u8]) -> Result<T, Stop>,
) -> Result<Line<T>, Stop> {
    let mut pending = Vec::new();
    let mut valid = 0;
    let mut waits = 0;
    loop {
        let buf = match input.fill_buf() {
            Ok(buf) => buf,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                wait(&mut waits);
                continue;
            }
            Err(_) => return Ok(Line::IoError),
        };
        if buf.is_empty() {
            return if valid < pending.len() {
                Ok(Line::InvalidUtf8(valid as i32))
            } else if pending.is_empty() {
                Ok(Line::Eof)
            } else {
                make(&pending).map(Line::Text)
            };
        }
        waits = 0;
        let lf = buf.iter().position(|&b| b == b'\n');
        let taken = lf.map_or(buf.len(), |i| i + 1);
        let old_len = pending.len();
        let bytes = if old_len == 0 && lf.is_some() {
            &buf[..taken]
        } else {
            pending.try_reserve(taken).map_err(|_| Stop::OutOfMemory)?;
            pending.extend_from_slice(&buf[..taken]);
            &pending
        };
        match std::str::from_utf8(&bytes[valid..]) {
            Ok(_) => valid = bytes.len(),
            Err(e) => {
                valid += e.valid_up_to();
                if let Some(n) = e.error_len() {
                    // error_len は不正な先頭なら 1、継続の誤りならその直前までの長さ。
                    // Utf8.read と同じく、誤りが確定したバイトも 1 バイト消費する。
                    let used = if (0xc2..=0xf4).contains(&bytes[valid]) {
                        n + 1
                    } else {
                        1
                    };
                    input.consume(valid + used - old_len);
                    return Ok(Line::InvalidUtf8(valid as i32));
                }
            }
        }
        if lf.is_some() {
            let line = &bytes[..bytes.len() - 1];
            let result = make(line.strip_suffix(b"\r").unwrap_or(line));
            input.consume(taken);
            return result.map(Line::Text);
        }
        // バッファの最後が CR なら、次の LF と一緒に取り除く場合がある。
        if bytes.len() > N_ALLOC_MAX as usize + 1 {
            return Err(Stop::OutOfMemory);
        }
        input.consume(taken);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, BufReader};

    fn next(input: &mut impl BufRead) -> Line<String> {
        read_line(input, |bytes| {
            Ok(std::str::from_utf8(bytes).unwrap().to_owned())
        })
        .unwrap()
    }

    #[test]
    fn 改行と多バイト文字のどこで区切っても同じ行を返す() {
        let text = "\u{feff}雪💡\0\u{80}\u{7ff}\u{800}\u{d7ff}\u{e000}\u{10000}\u{10ffff}";
        let data = format!("\r\n{text}\r\r\n\n終\r");
        for size in 1..=data.len() + 1 {
            let mut input = BufReader::with_capacity(size, data.as_bytes());
            assert_eq!(next(&mut input), Line::Text(String::new()));
            assert_eq!(next(&mut input), Line::Text(format!("{text}\r")));
            assert_eq!(next(&mut input), Line::Text(String::new()));
            assert_eq!(next(&mut input), Line::Text("終\r".to_owned()));
            assert_eq!(next(&mut input), Line::Eof);
        }
    }

    #[test]
    fn 誤りが確定したバイトまでを消費する() {
        for bad in [
            &b"\x80"[..],
            b"\xc0",
            b"\xc1",
            b"\xf5",
            b"\xff",
            b"\xc2X",
            b"\xe0\x9f",
            b"\xed\xa0",
            b"\xe1\x80\n",
            b"\xf0\x8f",
            b"\xf4\x90",
            b"\xf0\x90A",
            b"\xf4\x8f\x80\xff",
        ] {
            let data = ["前💡".as_bytes(), bad, b"Qtail\n"].concat();
            for size in 1..=data.len() {
                let mut input = BufReader::with_capacity(size, data.as_slice());
                assert_eq!(next(&mut input), Line::InvalidUtf8(7), "{bad:?} {size}");
                let mut byte = [0];
                input.read_exact(&mut byte).unwrap();
                assert_eq!(byte, *b"Q");
                assert_eq!(next(&mut input), Line::Text("tail".to_owned()));
            }
        }
        for truncated in [&b"\xc2"[..], b"\xe0\xa0", b"\xf0\x90\x80"] {
            let data = [&b"abc"[..], truncated].concat();
            let mut input = BufReader::with_capacity(1, data.as_slice());
            assert_eq!(next(&mut input), Line::InvalidUtf8(3));
            assert_eq!(next(&mut input), Line::Eof);
        }
    }

    #[test]
    fn 一時的な中断から再開し文字の途中の読み取り失敗を区別する() {
        struct Pipe(std::vec::IntoIter<Result<u8, ErrorKind>>);
        impl Read for Pipe {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let Some(byte) = self.0.next() else {
                    return Ok(0);
                };
                buf[0] = byte?;
                Ok(1)
            }
        }
        let events = vec![
            Ok(0xc2),
            Err(ErrorKind::Interrupted),
            Err(ErrorKind::WouldBlock),
            Ok(0x80),
            Ok(b'\n'),
            Ok(0xe0),
            Err(ErrorKind::Other),
            Ok(b'X'),
        ];
        let mut input = BufReader::new(Pipe(events.into_iter()));
        assert_eq!(next(&mut input), Line::Text("\u{80}".to_owned()));
        assert_eq!(next(&mut input), Line::IoError);
        assert_eq!(next(&mut input), Line::Text("X".to_owned()));
        assert_eq!(next(&mut input), Line::Eof);
    }
}
