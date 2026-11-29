# Local reader provenance

This is wasmparser 0.263.0 from wasm-tools revision
`7a2fa422cdf9aeeaf488a2acac8bc94a078bfa32`, extended with the uwvm packed-wire
memtag grammar, independent feature gate and typed operator validation. It is
not an unmodified upstream release. The canonical crate SHA-256 is
`4f5fa0a054ae153606df820eb0a84213e28cda41bbe04ba2628e71b6ba100fcb`.

The private features use bits 62 (ADM) and 63 (MTE). Memory declarations, the 24 registered operators and their validation follow the [SDK wrwat source](https://github.com/UlteSoft/uwvm2-ros-sdk-v2/tree/505aecb91980df83d7fef242474ee660abd3d9cb/src/compilers/wrwat/vendor/wasmparser-memtag). The memory-index reader additionally enforces the [frozen VM single-memory encoding](https://github.com/UlteSoft/uwvm2-ros/blob/eb265a1bc11edb73ebf0cf470bab9bace817f06d/src/uwvm2/validation/standard/wasm3/memory_immediate.h). The original packed instruction reader derives from wasm-git commit `42e2c5e48ec657853b8d435342e8fdb617101538`.

Memtag globals v2 metadata validation belongs to the enclosing project;
this reader alone, like upstream wasmparser, treats custom payloads as opaque.

Canonical and modified file hashes are in `../wasmparser-upstream.json`.
