// Compares the numbers of a native build with those of a browser build, bit by bit.
//
//   node compare.mjs <output of the native build> <wasm file>

import { readFileSync } from "node:fs";

const [nativeFile, wasmFile] = process.argv.slice(2);
const { instance } = await WebAssembly.instantiate(readFileSync(wasmFile));
const { memory, text_address, text_length } = instance.exports;

// The first call computes the text and can move the memory, so the buffer is read last.
const [address, length] = [text_address(), text_length()];
const text = new TextDecoder().decode(new Uint8Array(memory.buffer, address, length));

const native = readFileSync(nativeFile, "utf8").trimEnd().split("\n");
const wasm = text.trimEnd().split("\n");
const different = [];
for (let line = 0; line < Math.max(native.length, wasm.length); line++) {
  if (native[line] !== wasm[line]) {
    different.push(`  native ${native[line]}\n  wasm   ${wasm[line]}`);
  }
}

// Without numbers, there would be nothing that could differ.
if (native.length < 100 || different.length > 0) {
  console.error(`${different.length} of ${native.length} numbers differ`);
  console.error(different.slice(0, 10).join("\n"));
  process.exit(1);
}
console.log(`${native.length} numbers have the same bits, native and in wasm`);
