# TachoMac

[English](README.md) | 한국어

Apple Silicon Mac의 CPU, GPU, 메모리 사용량을 보여주는 가벼운 모니터입니다. 순수 Rust로 만들었고, 웹뷰 없이 네이티브 AppKit으로 바탕화면 위젯과 메뉴바를 그립니다.

<p align="center">
  <img src="docs/images/cluster.png" width="360" alt="자동차 계기판 모양: 큰 메모리 계기와 작은 CPU, GPU 계기">
</p>

## 기능

- 메뉴에서 바꿀 수 있는 **세 가지 위젯 모양**
- CPU, GPU, 메모리를 보여주는 **메뉴바 표시**
- `18.5 / 24GB`처럼 **사용량 / 전체 용량으로 표시하는 메모리**
- **바탕화면 고정 또는 항상 위** 배치, 모든 데스크탑(Space)에 표시
- **로그인 시 자동 실행**
- **영어와 한국어** 화면
- **관리자 권한과 네트워크 접속 불필요**

| 3연 계기 | 숫자와 60초 추이 그래프 |
|---|---|
| <img src="docs/images/triple.png" width="420" alt="같은 크기의 계기 세 개"> | <img src="docs/images/history.png" width="330" alt="현재 값과 60초 추이 그래프"> |

## 요구 사항

- Apple Silicon Mac
- macOS 27 이상
- 빌드할 때: 최신 stable Rust(1.94로 개발)와 Xcode Command Line Tools

## 설치

아직 배포용 파일이 없으므로 소스에서 빌드합니다.

```bash
git clone https://github.com/rocosrex/TachoMac.git
cd TachoMac
scripts/bundle.sh
cp -R dist/TachoMac.app /Applications/
open /Applications/TachoMac.app
```

스크립트는 Apple Development 인증서가 있으면 그것으로, 없으면 ad-hoc으로 서명합니다.

## 사용법

위젯을 드래그해 옮기면 위치가 저장됩니다. 나머지는 모두 메뉴바 항목에 있습니다. 앱은 영어로 시작하며, `Language` > `한국어`를 고르면 아래처럼 한국어로 바뀝니다.

| 메뉴 | 동작 |
|---|---|
| `메모리 18.5 / 24GB (77%)` | 메모리 사용량 표시 |
| `위젯 보이기` | 위젯을 보이거나 숨김 |
| `위젯 모양` | `자동차 계기판`, `3연 계기`, `숫자와 추이 그래프` 중 선택 |
| `항상 위에 표시` | 위젯을 다른 창 위에 유지 |
| `로그인 시 자동 실행` | 로그인할 때 TachoMac 실행 |
| `언어(Language)` | `English`(기본), `한국어`, `시스템 언어 따르기` 중 선택 |
| `TachoMac 종료` | 앱 종료 |

읽지 못한 값은 `--`로 표시합니다.

## 측정 방법

| 항목 | 출처 | 의미 |
|---|---|---|
| CPU | Mach `host_statistics64` | 전체 코어 평균 |
| GPU | IOKit `IOAccelerator` | 드라이버의 `Device Utilization %` |
| 메모리 | Mach `host_statistics64` | 앱, 고정(wired), 압축 메모리의 합 |

GPU 통계는 Apple이 문서로 보장하지 않아 macOS 업데이트로 사라질 수 있습니다. 그래도 나머지 두 항목은 계속 동작합니다.

## 자원 사용량

M4 Pro, 모니터 2대, 자동차 계기판 모양에서 10분간 측정한 평균입니다.

| CPU (코어 1개 기준) | 메모리 |
|---|---|
| 0.51% | 19MB |

부담을 줄이기 위해 2초마다 측정하고 메뉴바는 6초마다 갱신합니다. 애니메이션을 쓰지 않으며, 위젯이 숨겨지거나 완전히 가려지면 그리지 않고, 잠자기 중에는 멈춥니다.

## 개발

```bash
cargo run --release -p tacho-app
cargo test
cargo clippy --all-targets -- -D warnings
```

`cargo test`는 실제 시스템 값을 읽으므로 Apple Silicon Mac에서 실행해야 합니다. 로그인 시 자동 실행은 `.app`으로 실행할 때만 동작합니다.

| 경로 | 내용 |
|---|---|
| `crates/tacho-metrics` | UI에 의존하지 않는 측정 라이브러리 |
| `crates/tacho-app` | AppKit 앱 |
| `docs/specs` | [설계 문서](docs/specs/2026-12-23-tachomac-design.ko.md)와 [최초 구현 계획](docs/specs/2026-12-23-tachomac-implementation-plan.ko.md) |

## 라이선스

[MIT](LICENSE)
