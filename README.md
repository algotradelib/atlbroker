# atlbroker

<!-- badges: start -->
[![rust-check](https://github.com/algotradelib/atlbroker/actions/workflows/rust-check.yaml/badge.svg?branch=main)](https://github.com/algotradelib/atlbroker/actions/workflows/rust-check.yaml?query=branch%3Amain)
[![codecov](https://codecov.io/gh/algotradelib/atlbroker/graph/badge.svg)](https://codecov.io/gh/algotradelib/atlbroker)
<!-- badges: end -->

A tool to bring a third-party broker to [algotradelib](https://github.com/algotradelib/algotradelib).
You write the broker's API in one TOML file, from its own document: its hosts, its login, and a section for each call a basic broker makes (quote, bars, holdings, instrument, buying power, place, cancel, working orders and order history).
`atlbroker` checks the file, and will write a C++ header for the library from it.
What an order's outcome means is the tool's fixed logic, never the file's.
The library's built-in brokers are written by hand and do not use it.

Status: in development, before its first release; the format may change without notice, and the C++ header is not written yet.

```sh
atlbroker check api.toml # read and check a spec
atlbroker info api.toml # its login fields, options, market and intervals, as JSON
atlbroker reference # the format reference
```

## Install

```sh
cargo install --git https://github.com/algotradelib/atlbroker
```

## Acknowledgements

This project was developed with the assistance of generative AI tools.

## Disclaimer

atlbroker is released under the MIT license; see [LICENSE](LICENSE).
The software is provided as is, without warranty of any kind, and the authors are not liable for any loss, including trading losses, arising from its use.
Nothing in this repository is investment advice.
