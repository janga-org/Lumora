# Third-party notices

[English](THIRD-PARTY-NOTICES.md) · [한국어](THIRD-PARTY-NOTICES.ko.md)

Lumora is built on these Rust crates (direct dependencies). Each is used under
the license shown; the full texts ship with the crates' sources on crates.io.
Transitive dependencies use MIT, Apache-2.0, Zlib, BSD, BSL-1.0 or Unlicense
terms; run `cargo metadata` for the complete list.

| Crate | Version | License | Source |
| --- | --- | --- | --- |
| winit | 0.30 | Apache-2.0 | https://github.com/rust-windowing/winit |
| wgpu | 24 | MIT OR Apache-2.0 | https://github.com/gfx-rs/wgpu |
| softbuffer | 0.4 | MIT OR Apache-2.0 | https://github.com/rust-windowing/softbuffer |
| ab_glyph | 0.2 | Apache-2.0 | https://github.com/alexheretic/ab-glyph |
| fontdb | 0.23 | MIT | https://github.com/RazrFalcon/fontdb |
| image | 0.25 | MIT OR Apache-2.0 | https://github.com/image-rs/image |
| arboard | 3 | MIT OR Apache-2.0 | https://github.com/1Password/arboard |
| base64 | 0.22 | MIT OR Apache-2.0 | https://github.com/marshallpierce/rust-base64 |
| bytemuck | 1 | Zlib OR Apache-2.0 OR MIT | https://github.com/Lokathor/bytemuck |
| pollster | 0.4 | Apache-2.0 OR MIT | https://github.com/zesterer/pollster |
| serde | 1 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| toml | 0.8 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| unicode-width | 0.2 | MIT OR Apache-2.0 | https://github.com/unicode-rs/unicode-width |
| libc | 0.2 | MIT OR Apache-2.0 | https://github.com/rust-lang/libc |
| dirs | 6 | MIT OR Apache-2.0 | https://github.com/soc/dirs-rs |
| log | 0.4 | MIT OR Apache-2.0 | https://github.com/rust-lang/log |
| env_logger | 0.11 | MIT OR Apache-2.0 | https://github.com/rust-cli/env_logger |
| muda (macOS only) | 0.22 | MIT OR Apache-2.0 | https://github.com/tauri-apps/muda |

Fonts are not bundled: Lumora loads fonts installed on the system.

Protocol references (behavior only, no code copied): xterm control sequences
(ctlseqs), the Kitty terminal graphics protocol, iTerm2 inline images,
DEC Sixel and ReGIS (VT330/VT340 manuals), Tektronix 4010/4014 manuals.
