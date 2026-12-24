# Glacier Kernel - Makefile task front-end (Fusion 1.0.0).
#
# All real logic lives in scripts/glacier.ps1; this Makefile only delegates so
# there is a single source of truth. Boot targets build a UEFI+GRUB 2 EFI ISO
# using project-local pinned tooling and validate it in QEMU/OVMF.

PS := powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1

.PHONY: help boottools doctor check fmt fmt-check clippy test probes build verify iso qemu qemu-debug clean

help:
	@$(PS) help

boottools:
	@$(PS) boottools

doctor:
	@$(PS) doctor

check:
	@$(PS) check

fmt:
	@$(PS) fmt

fmt-check:
	@$(PS) fmt-check

clippy:
	@$(PS) clippy

test:
	@$(PS) test

probes:
	@$(PS) probes

build:
	@$(PS) build

verify:
	@$(PS) verify

iso:
	@$(PS) iso

qemu:
	@$(PS) qemu

qemu-debug:
	@$(PS) qemu-debug

clean:
	@$(PS) clean
