# 외부 라이브러리 고지

[English](THIRD-PARTY-NOTICES.md) · [한국어](THIRD-PARTY-NOTICES.ko.md)

Lumora 는 아래 Rust 크레이트(직접 의존성)를 사용합니다. 각 크레이트는 표에 적힌
라이선스로 사용하며, 전문은 crates.io 의 각 크레이트 소스에 들어 있습니다.
간접 의존성은 MIT, Apache-2.0, Zlib, BSD, BSL-1.0, Unlicense 조건을 따릅니다.
전체 목록은 `cargo metadata` 로 볼 수 있습니다.

| 크레이트 | 버전 | 라이선스 | 출처 |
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
| muda (맥 전용) | 0.22 | MIT OR Apache-2.0 | https://github.com/tauri-apps/muda |

글꼴은 함께 배포하지 않으며, 시스템에 설치된 글꼴을 읽어 씁니다.

참고한 프로토콜 문서 (동작만 참고했고 코드는 가져오지 않음): xterm 제어 문자열
(ctlseqs), Kitty 터미널 그래픽 프로토콜, iTerm2 인라인 그림, DEC Sixel 과 ReGIS
(VT330/VT340 설명서), Tektronix 4010/4014 설명서.
