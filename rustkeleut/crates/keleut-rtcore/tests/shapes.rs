//! シェイプ表を、Rust で書いた単純なモデルと比較する。操作の並びは乱数で作る。
//!
//! モデルはシェイプを昇順のラベルの並びとして持ち、同じ並びに同じ番号を振る。
//! 表は小さな容量から始めるので、表をコピーして拡張する経路も通る。

use std::collections::HashMap;

use keleut_rtcore::{ShapeId, ShapeTable};

struct Model {
    shapes: Vec<Vec<u32>>,
    ids: HashMap<Vec<u32>, u32>,
}

impl Model {
    fn intern(&mut self, l: Vec<u32>) -> u32 {
        if let Some(&id) = self.ids.get(&l) {
            return id;
        }
        let id = self.shapes.len() as u32;
        self.shapes.push(l.clone());
        self.ids.insert(l, id);
        id
    }
}

#[test]
fn shapes_match_model() {
    let mut t = ShapeTable::with_capacity(1, 0).unwrap();
    let mut m = Model {
        shapes: vec![vec![]],
        ids: HashMap::from([(vec![], 0)]),
    };
    let mut st: u64 = 0x9E3779B97F4A7C15;
    let mut rnd = move |n: u64| {
        st ^= st << 13;
        st ^= st >> 7;
        st ^= st << 17;
        st % n
    };
    let mut pos = Vec::new();
    for _ in 0..200_000 {
        let n = m.shapes.len() as u64;
        let id = rnd(n) as u32;
        let label = rnd(12) as u32;
        match rnd(4) {
            0 => {
                // 書いた順のラベル(重複を含む)からシェイプを作る。
                let k = rnd(8) as usize;
                let written: Vec<u32> = (0..k).map(|_| rnd(12) as u32).collect();
                let got = t.intern(&written, &mut pos).unwrap();
                let mut sorted = written.clone();
                sorted.sort();
                assert_eq!(got.0, m.intern(sorted.clone()));
                // i 番目に書いたフィールドの位置は、同じラベルの中では書いた順(先に書いたものが外側)になる。
                for (i, &l) in written.iter().enumerate() {
                    let before = written[..i].iter().filter(|&&x| x == l).count();
                    let lb = sorted.partition_point(|&x| x < l);
                    assert_eq!(pos[i] as usize, lb + before);
                }
            }
            1 => {
                let (got, p) = t.extend(ShapeId(id), label).unwrap();
                let mut l = m.shapes[id as usize].clone();
                let lb = l.partition_point(|&x| x < label);
                l.insert(lb, label);
                assert_eq!(p as usize, lb);
                assert_eq!(got.0, m.intern(l));
            }
            2 => {
                let got = t.restrict(ShapeId(id), label).unwrap();
                let l = &m.shapes[id as usize];
                match l.iter().position(|&x| x == label) {
                    None => assert_eq!(got, None),
                    Some(i) => {
                        let mut l = l.clone();
                        l.remove(i);
                        let (gid, p) = got.expect("restrict");
                        assert_eq!(p as usize, i);
                        assert_eq!(gid.0, m.intern(l));
                    }
                }
            }
            _ => {
                let l = &m.shapes[id as usize];
                assert_eq!(t.labels(ShapeId(id)), &l[..]);
                assert_eq!(
                    t.find(ShapeId(id), label),
                    l.iter().position(|&x| x == label).map(|i| i as u32)
                );
            }
        }
        assert_eq!(t.count() as usize, m.shapes.len());
    }
    assert!(m.shapes.len() > 1000);
    for (id, l) in m.shapes.iter().enumerate() {
        assert_eq!(t.labels(ShapeId(id as u32)), &l[..]);
    }
}

/// 昇順の並びは、書いた順がそのまま正準なレイアウトになる。
/// 最後の 1 個だけが昇順を崩す並びは、安定なソートの結果と同じになる。
#[test]
fn long_ascending_labels() {
    let n = 16_000u32;
    let mut t = ShapeTable::with_capacity(4, 0).unwrap();
    let mut pos = Vec::new();
    // 2 個ずつ同じラベルが続く昇順の並び。
    let up: Vec<u32> = (0..n).map(|i| i / 2).collect();
    let id = t.intern(&up, &mut pos).unwrap();
    assert_eq!(t.labels(id), &up[..]);
    assert!(pos.iter().enumerate().all(|(i, &p)| p as usize == i));
    assert_eq!(pos.len(), up.len());

    let mut broken = up.clone();
    broken.push(0);
    let id2 = t.intern(&broken, &mut pos).unwrap();
    let mut sorted = broken.clone();
    sorted.sort();
    assert_ne!(id, id2);
    assert_eq!(t.labels(id2), &sorted[..]);
    // 最後に書いたラベル 0 は、先に書いた 2 個のラベル 0 の内側に入る。
    assert_eq!(&pos[..3], &[0, 1, 3]);
    assert_eq!(pos[n as usize - 1], n);
    assert_eq!(pos[n as usize], 2);
    // 書いた順が違っても、並びが同じなら同じシェイプになる。
    assert_eq!(t.intern(&sorted, &mut pos).unwrap(), id2);
}

/// 同じラベルだけの長い並び(大きなタプルのシェイプ)は、書いた順がそのまま外側からの順になる。
/// 登録の時間が個数の 2 乗に比例すると、この個数では 10 分以上かかり、試験が終わらないことで分かる。
#[test]
fn long_equal_labels() {
    let labels = vec![7u32; 2_000_000];
    let mut t = ShapeTable::with_capacity(4, 0).unwrap();
    let mut pos = Vec::new();
    let id = t.intern(&labels, &mut pos).unwrap();
    assert_eq!(t.labels(id), &labels[..]);
    assert!(pos.iter().enumerate().all(|(i, &p)| p as usize == i));
    assert_eq!(pos.len(), labels.len());
    assert_eq!(t.find(id, 7), Some(0));
    assert_eq!(t.intern(&labels, &mut pos).unwrap(), id);
}
