# dji-log-parser

[![crates](https://img.shields.io/crates/v/dji-log-parser.svg)](https://crates.io/crates/dji-log-parser)
[![docs.rs](https://docs.rs/dji-log-parser/badge.svg)](https://docs.rs/dji-log-parser)
[![npm](https://img.shields.io/npm/v/dji-log-parser-js.svg)](https://www.npmjs.com/package/dji-log-parser-js)

dji-log-parser is a Rust library that reads DJI flight logs (`DJIFlightRecord_*.txt`), for data
analysis, forensics, incident investigation or flight review. It supports every log version, from
the Phantom 3 and Inspire 1 to the latest drones, encrypted logs included, and decodes them into
normalized frames: position, attitude, speeds, batteries, RC, camera, gimbal, obstacle avoidance,
RTK…

| Package | Kind | Role | Get it |
|---|---|---|---|
| **[dji‑log‑parser](dji-log-parser/README.md)** | Library | The parser, in Rust | [crates.io](https://crates.io/crates/dji-log-parser) |
| **[dji‑log‑parser‑js](dji-log-parser-js/README.pkg.md)** | Binding | JavaScript bindings of the parser | [npm](https://www.npmjs.com/package/dji-log-parser-js) |

## Features

- **All log versions**, from 1 to 14, checked on a [corpus](dji-log-parser/tests/corpus/README.md)
  of about 200 real logs
- **Encrypted logs** (version 13+), with the keychains fetched from the DJI API and saved for
  offline use
- **Normalized frames**, the same for all versions, about 10 per second: position, attitude,
  speeds, batteries and their cells, RC, camera, gimbal, obstacle avoidance, RTK, tips and warnings
  of the app
- **Raw records**, for the data the frames don't hold
- **Aircraft details**: model, serial numbers of the components, firmware versions, totals of the
  flight
- **JSON** with serde: frames, records and details all serialize
- **Photos and thumbnails** embedded in the logs, as JPEG records
- **Large logs** read record by record, without keeping them in memory

## Getting started

```bash
cargo add dji-log-parser
```

```rust
let parser = DJILog::from_bytes(std::fs::read("DJIFlightRecord.txt")?)?;
let frames = parser.frames(None)?;
```

See the [library README](dji-log-parser/README.md) and the
[documentation](https://docs.rs/dji-log-parser).

## Bindings

The bindings wrap the same Rust parser for other languages: they read the same logs and give the
same frames, records and details.

### JavaScript

[dji-log-parser-js](dji-log-parser-js/README.pkg.md) is the parser compiled to WebAssembly, for
Node and browsers, with TypeScript types.

```bash
npm install dji-log-parser-js
```

```js
import { DJILog } from "dji-log-parser-js";

const parser = new DJILog(buffer);
const frames = parser.frames();
```

See the [npm package README](dji-log-parser-js/README.pkg.md).

## Encrypted logs

Logs version 13 and later need an API key from DJI to be decrypted: see
[how to obtain one](docs/encryption.md).

## Supported aircraft

The corpus has logs of the Phantom 3, 4 and 4 Pro, Inspire 1 and 2, Spark, Mavic Pro, Air, Air 2S,
2, 2 Enterprise, 3 Enterprise and 4 Pro, Mini 2, 4 Pro and 5 Pro, Neo 2, Matrice 30, 350 RTK and
600 Pro, among others. Logs of other aircraft are read as well, as long as their log version is
supported.

## License

dji-log-parser is available under the MIT license. See the [LICENSE](LICENSE) file for more info.
