# atlbroker

<!-- badges: start -->
[![Release](https://img.shields.io/github/v/release/algotradelib/atlbroker)](https://github.com/algotradelib/atlbroker/releases/latest)
[![rust-check](https://github.com/algotradelib/atlbroker/actions/workflows/rust-check.yaml/badge.svg?branch=main)](https://github.com/algotradelib/atlbroker/actions/workflows/rust-check.yaml?query=branch%3Amain)
[![codecov](https://codecov.io/gh/algotradelib/atlbroker/graph/badge.svg)](https://codecov.io/gh/algotradelib/atlbroker)
<!-- badges: end -->

Third-party brokers for [algotradelib](https://github.com/algotradelib/algotradelib).
You describe a broker's API in a TOML file; `atlbroker` checks it and writes a C++ header for the library from it.

Status: in development; the format may change before the first release.

```sh
atlbroker check api.toml # read and check a spec
atlbroker build api.toml # write its C++ header
atlbroker info api.toml # its login fields, options, market and intervals, as JSON
atlbroker reference # the format reference
atlbroker guide # the agent skill, for writing a spec
```

Claude Code and Codex install that skill as the plugin `atlbroker` of [algotradelib/skills](https://github.com/algotradelib/skills), whose README has the commands.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/algotradelib/install/main/install.sh | sh -s -- atlbroker
```

The [installer](https://github.com/algotradelib/install) has the supported systems and the options.
With Rust, `cargo install --git https://github.com/algotradelib/atlbroker` builds it instead.

## Acknowledgements

This project was developed with the assistance of generative AI tools.

## Disclaimer

atlbroker is released under the MIT license; see [LICENSE](LICENSE).
The software is provided as is, without warranty of any kind, and the authors are not liable for any loss, including trading losses, arising from its use.
Nothing in this repository is investment advice.
