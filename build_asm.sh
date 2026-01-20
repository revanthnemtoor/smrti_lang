#!/bin/bash
set -e

echo "Assembling..."
nasm -f elf64 out.asm -o out.o

echo "Linking..."
ld out.o -o hello_world

echo "Done! Run ./hello_world to see the result."
