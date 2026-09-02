# abidec-rs

Static ABI return-data decoder for fixed-width words. No dynamic offsets, no contract calls, no dependencies.

## Why

Debugging a revert or a raw eth_call usually means turning a 32-byte word into a number, address, bool, or short byte string. This CLI does that one job and rejects non-canonical payloads instead of guessing.

## Behavior

- Accepts comma-separated types and one hex payload.
- Supports `uint<M>`, `int<M>`, `address`, `bool`, and `bytes<N>`.
- Treats `uint` and `int` as 256-bit aliases.
- Rejects dynamic types, arrays, tuples, and length mismatches.
- Enforces canonical padding: zero-padded address, clean bool, right-padded `bytesN`.
- Prints one `type value` line per decoded word.

## Usage

```sh
abidec uint256,address 0x000000000000000000000000000000000000000000000000000000000000002a000000000000000000000000d8da6bf26964af9d7eed9e03e53415d37aa96045
```

```text
uint256 42
address 0xd8da6bf26964af9d7eed9e03e53415d37aa96045
```

Data must contain exactly 32 bytes per requested type. A passing decode means the blob is canonical static ABI data.

## Tests

```sh
cargo test
```

Unit tests live beside the decoder in `src/abi.rs` and cover padding, signed values, and malformed words.

## Limits

- No tuples, arrays, or dynamic `bytes`/`string`.
- No RPC access or transaction building.
- Uint and int widths are limited to multiples of 8 from 8 to 256.
