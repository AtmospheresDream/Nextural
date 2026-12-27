#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
core::arch::global_asm!(
    ".symver older_hypot, hypot@GLIBC_2.2.5",
    ".pushsection .text.__wrap_hypot, \"ax\", @progbits",
    ".globl __wrap_hypot",
    ".type __wrap_hypot, @function",
    "__wrap_hypot:",
    "jmp older_hypot@PLT",
    ".size __wrap_hypot, . - __wrap_hypot",
    ".popsection",
);

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
core::arch::global_asm!(
    ".pushsection .text.__wrap___isoc23_strtoul, \"ax\", @progbits",
    ".globl __wrap___isoc23_strtol",
    ".type __wrap___isoc23_strtol, @function",
    "__wrap___isoc23_strtol:",
    "jmp strtol@PLT",
    ".size __wrap___isoc23_strtol, . - __wrap___isoc23_strtol",
    ".globl __wrap___isoc23_strtoul",
    ".type __wrap___isoc23_strtoul, @function",
    ".globl __wrap___isoc23_strtoull",
    ".type __wrap___isoc23_strtoull, @function",
    "__wrap___isoc23_strtoul:",
    "__wrap___isoc23_strtoull:",
    "jmp strtoul@PLT",
    ".size __wrap___isoc23_strtoul, . - __wrap___isoc23_strtoul",
    ".size __wrap___isoc23_strtoull, . - __wrap___isoc23_strtoull",
    ".popsection",
);
