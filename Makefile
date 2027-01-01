# SPDX-License-Identifier: GPL-2.0-or-later
.PHONY: check test measure boot clean

# Everything except the measurements and the boot.
check:
	./dev sh -c 'cargo fmt --check && \
	    cargo clippy --all-targets -- -D warnings && \
	    cargo build --lib --target x86_64-unknown-none && \
	    cargo test && \
	    cd kernel && cargo fmt --check && \
	    cargo clippy --target-dir /work/build/target-kernel -- -D warnings'

test:
	./dev cargo test

# Takes 2.7 GB of memory and about a minute. Each inner loop starts a cache line: the search of the
# bitmap takes up to 1.8 times as long where the compiler happens to lay it across two of them.
measure:
	./dev sh -c 'RUSTFLAGS="-Cllvm-args=-x86-experimental-pref-innermost-loop-alignment=6" cargo run --release --example measure'

# In QEMU with the loader of uefi-elf-loader. Needs /dev/kvm.
boot:
	tools/boot.sh kvm 256

clean:
	rm -rf build
