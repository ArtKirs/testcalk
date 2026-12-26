//! Минимальная замена `Scrt1.o` (glibc `crt1.S`) для окружений без libc6-dev.
//!
//! Песочницы KASAB-HITL не содержат C-тулчейна: `cargo test` падал на линковке
//! («linker `cc` not found» — FAIL feedback итерации 1, KAS-CCEC0412). Репозиторий
//! линкуется напрямую `rust-lld` из sysroot (см. `.cargo/config.toml`), и без
//! драйвера gcc в элементе не оказывается точки входа `_start`.
//!
//! `_start` повторяет секвенцию glibc `crt1.S` (≥ 2.34) для x86-64:
//! `__libc_start_main(main, argc, argv, init=NULL, fini=NULL, rtld_fini, stack_end)`.
//! Важно: после передачи 7-го (стекового) аргумента `stack_end` кладётся второй
//! `pushq %rsp` — как в glibc `crt1.S`: стек на `call __libc_start_main` обязан быть
//! выровнен по 16 байт (один push оставляет `rsp ≡ 8 (mod 16)` — внутри glibc
//! `movaps` падает с SIGSEGV).
//! Дальше рантайм идёт штатно: бинарь ссылается на настоящую libc.so.6, поведение
//! calk не меняется. std в зависимостях не нужен — staticlib содержит только
//! ассемблерный объект (объявлен не `no_std` лишь потому, что core-статикбибли
//! требуют nightly `-Zbuild-std`).
//!
//! Пересборка артефакта (нужен после `cargo clean` / свежного клона):
//!
//! ```text
//! cargo build --offline --release --manifest-path build-support/libcrt/Cargo.toml \
//!     --target-dir build-support/libcrt/target
//! ```
//!
//! `.cargo/config.toml` ссылается на собранный файл по пути
//! `build-support/libcrt/target/release/librustc_start_crt.a`.

use core::arch::global_asm;

global_asm!(
    r#"
    .text
    .globl _start
    .type _start,@function
_start:
    xorl  %ebp, %ebp                  /* конец цепочки фреймов */
    movq  %rdx, %r9                   /* rtld_fini */
    popq  %rsi                        /* argc */
    movq  %rsp, %rdx                  /* argv */
    andq  $-16, %rsp                  /* выравнивание стека */
    pushq %rdx                        /* stack_end — 7-й аргумент через стек */
    pushq %rsp                        /* повторное выравнивание: на call rsp ≡ 0 (mod 16),
                                         как в glibc crt1.S; без этого movaps внутри
                                         __libc_start_main падает с SIGSEGV */
    xorl  %r8d, %r8d                  /* fini  = NULL (glibc >= 2.34) */
    xorl  %ecx, %ecx                  /* init  = NULL */
    movq  main@GOTPCREL(%rip), %rdi   /* main */
    call  __libc_start_main@PLT
    hlt
    .size _start, .-_start
    .section .note.GNU-stack,"",@progbits
    "#,
    options(att_syntax),
);
