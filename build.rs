//! Инфраструктурный build-скрипт (см. `.cargo/config.toml`).
//!
//! Назначение — обход дефекта песочницы KASAB-HITL: в контейнере нет C-тулчейна
//! (`cc`, libc6-dev), и `cargo test` падал на линковке («error: linker `cc` not
//! found» — FAIL feedback итерации 1, KAS-CCEC0412). Все линковочные флаги
//! (rust-lld, shim-каталог `libc.so`-скриптов, `_start`-архив, PT_INTERP)
//! заданы статично в `.cargo/config.toml`; здесь только самодиагностика, чтобы
//! поломка обхода была видна как человекочитаемое предупреждение, а не как
//! необъяснимая ошибка линковки.
//!
//! Бизнес-логика calk в этом файле не трогается и трогаться не должна.

use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-changed=.cargo/config.toml");
    println!("cargo::rerun-if-changed=build-support");

    // Собранный `_start` для прямой линковки без Scrt1.o.
    let crt = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("build-support/libcrt/target/release/librustc_start_crt.a");
    if !crt.exists() {
        println!(
            "cargo::warning=нет {}: пересоберите `cargo build --offline --release \
             --manifest-path build-support/libcrt/Cargo.toml --target-dir build-support/libcrt/target`",
            crt.display()
        );
    }
    // Shim dev-симлинков glibc.
    let shim = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("build-support/linker-shim/libc.so");
    if !shim.exists() {
        println!(
            "cargo::warning=нет {}: обход linker `cc` not found неполон",
            shim.display()
        );
    }
}
