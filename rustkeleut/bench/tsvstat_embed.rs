//! tsvstat の KIR を組み込み、インタプリタで実行する配布実験。tsvstat_dist.py からビルドする。

use keleut_interp::{RunOptions, run_program};
use keleut_rt::alloc::{self, Stage};
use std::process::ExitCode;

#[global_allocator]
static ALLOC: alloc::Wrap = alloc::Wrap;

const KIR: &[u8] = include_bytes!(env!("TSVSTAT_KIR"));

fn load() -> Result<keleut_lir::Program, u8> {
    alloc::set_input(alloc::Input::Kir);
    let _site = alloc::conv_site(alloc::Site::Kir);
    let limits = kir::Limits::default().fit_address_space();
    let read = kir::read_kir_with(KIR, &limits);
    alloc::conv_checkpoint(Stage::KirRead);
    let kir_error = |e: kir::Error| {
        eprintln!("tsvstat: {e}");
        e.exit_code() as u8
    };
    let program = read.map_err(kir_error)?;
    let verified = kir::verify_with(&program, &limits);
    alloc::conv_checkpoint(Stage::KirVerify);
    verified.map_err(kir_error)?;
    let lir = keleut_lir::lower_with(&program, limits.max_nest);
    alloc::conv_checkpoint(Stage::Lower);
    lir.map_err(|e| {
        eprintln!("tsvstat: {e}");
        e.exit_code() as u8
    })
}

fn main() -> ExitCode {
    if let Err(e) = alloc::init() {
        eprintln!("tsvstat: {e}");
        return ExitCode::from(64);
    }
    let mut args = Vec::new();
    for arg in std::env::args_os().skip(1) {
        let Ok(arg) = arg.into_string() else {
            eprintln!("tsvstat: 引数が UTF-8 ではありません");
            return ExitCode::from(64);
        };
        args.push(arg);
    }
    let options = RunOptions {
        args: args.into(),
        ..RunOptions::default()
    };
    ExitCode::from(match load() {
        Ok(program) => run_program(&program, &options),
        Err(code) => code,
    })
}
