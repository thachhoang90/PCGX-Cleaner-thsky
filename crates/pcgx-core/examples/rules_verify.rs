//! Kiểm một tệp luật đã ký bằng khóa công khai chỉ định, giống cách app kiểm bản tải về.
//! cargo run -p pcgx-core --example rules_verify -- <tệp khóa công khai> <tệp luật> <hệ điều hành>
use pcgx_core::rules_update::{parse_pubkey, verify};
use pcgx_core::{Env, Protector};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let key = parse_pubkey(&std::fs::read_to_string(&a[1]).unwrap()).expect("khóa công khai không hợp lệ");
    let json = std::fs::read(&a[2]).unwrap();
    let sig = std::fs::read_to_string(format!("{}.sig", a[2])).unwrap();
    let env = Env::from_system();
    let prot = Protector::builtin_for(&a[3], &env);
    match verify(&json, &sig, &key, &a[3], "0", &env, &prot) {
        Ok(set) => println!("Hợp lệ: bộ luật {} có {} luật", set.version, set.rules.len()),
        Err(e) => {
            println!("Không hợp lệ: {e}");
            std::process::exit(1);
        }
    }
}
