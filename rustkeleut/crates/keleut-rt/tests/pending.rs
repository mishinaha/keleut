//! 退避した状態ワードの表のテスト。
//!
//! メモリ不足の状態ワード(`ERROR(OutOfMemory)`)の退避が、コンテキストに 1 個だけある常設の値を返すことを確かめる。

use keleut_lir::Program;
use keleut_rt::effect::Pending;
use keleut_rt::{Rt, Stop};

fn oom() -> Pending {
    Pending::Error(Stop::OutOfMemory)
}

#[test]
fn メモリ不足の状態語の退避は常設の値を返す() {
    let prog = Program::empty();
    let mut rt = Rt::new(&prog, 100).unwrap();
    let n = rt.saved.len();
    // 何度退避しても同じ値が返り、表は伸びない。
    let a = rt.pending_box(oom()).unwrap();
    let b = rt.pending_box(oom()).unwrap();
    assert!(a == b);
    assert_eq!(rt.saved.len(), n);
    // 取り出しても、項目にはメモリ不足の状態ワードが残る。
    for _ in 0..3 {
        assert!(matches!(
            rt.pending_unbox(a),
            Ok(Pending::Error(Stop::OutOfMemory))
        ));
        assert!(rt.pending_is_error(a).unwrap());
    }
    // 値をどこからも指していなくても、GC は項目も添字も回収しない。
    rt.collect().unwrap();
    rt.collect().unwrap();
    assert!(rt.pending_is_error(a).unwrap());
    assert!(matches!(
        rt.pending_unbox(a),
        Ok(Pending::Error(Stop::OutOfMemory))
    ));
    assert!(rt.pending_box(oom()).unwrap() == a);
    assert_eq!(rt.saved.len(), n);
}

#[test]
fn ほかの状態語の退避は常設の項目を使わない() {
    let prog = Program::empty();
    let mut rt = Rt::new(&prog, 100).unwrap();
    let a = rt.pending_box(oom()).unwrap();
    // メモリ不足でない ERROR は、退避のたびに別の項目に置き、取り出すと項目が空になる。
    let d = rt.pending_box(Pending::Error(Stop::DepthLimit(7))).unwrap();
    let e = rt.pending_box(Pending::Error(Stop::DepthLimit(8))).unwrap();
    assert!(d != a && e != a && d != e);
    assert!(matches!(
        rt.pending_unbox(d),
        Ok(Pending::Error(Stop::DepthLimit(7)))
    ));
    assert!(matches!(rt.pending_unbox(d), Ok(Pending::None)));
    // GC がほかの項目を回収した後も、常設の項目は残り、回収された添字は常設の項目と重ならない。
    rt.collect().unwrap();
    for i in 0..8 {
        let w = rt.pending_box(Pending::Error(Stop::DepthLimit(i))).unwrap();
        assert!(w != a);
        assert!(matches!(
            rt.pending_unbox(w),
            Ok(Pending::Error(Stop::DepthLimit(_)))
        ));
        // 取り出した項目は空になる。常設の項目と同じ添字なら、ここで偽になる。
        assert!(rt.pending_is_error(a).unwrap());
        rt.collect().unwrap();
    }
    // 表の項目を読んで確かめる(取り出す側は、常設の値では表を読まない)。
    assert!(rt.pending_is_error(a).unwrap());
    assert!(matches!(
        rt.pending_unbox(a),
        Ok(Pending::Error(Stop::OutOfMemory))
    ));
}
