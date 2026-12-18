# 공통 미니게임 메모리 수집 개선 (WIPIMEM2)

기준: SupplyAutoSuccess_Source. 공급 치트 자체, 기존 세이브/메모리 치트 및 로그 정책은 변경하지 않음. 파이프 미니게임 스킵 치트는 아직 구현하지 않음.

## 실기기 수집

1. 파이프 미니게임 진입 직전 일시정지 → 설정의 짜요3 디버깅 → 0. 진입 직전 (기준 저장).
2. 미니게임 진입 후 아무 파이프도 맞추기 전에 1번 저장.
3. 하나를 성공시킬 때마다 즉시 일시정지 후 1번 저장을 반복. 가능하면 마지막 하나를 맞추기 직전에도 저장.
4. 성공 직후 2번 저장. 실패 사례만 가능하다면 3번 저장. 별도 실패 실험은 필수가 아님.
5. 저장 기록 전체 ZIP 만들기 → 공유. 그래픽/API 추적은 필요할 때 별도 시작 및 저장하며, 이번에는 켜지 않아도 됨. 원본 파일은 기기에 남음.

단계 0은 새 수집 그룹을 시작하고, 이후 1은 여러 번 저장할 수 있다. 그룹 ID와 순번이 기록되어 파일명 정렬에 의존하지 않는다. 성공 여부는 사용자가 누른 단계로 표시되며 자동 성공 판정은 아니다. 게임 종료 후 새 그룹이 필요하다.

## 개선 범위와 제한

- 기존 CSV의 100,000행 제한과 16 MiB 수집 제한을 제거하고 `GuestMemory.data_ranges()`가 보고한 전체 범위를 각 시점에 원본 바이트로 한 번만 저장. 이미지 매핑 및 현재 사용 중인 힙 범위이며, 호스트 메모리/에뮬레이터 전체 주소 공간/스택까지 포함한다는 뜻은 아님.
- 변경되지 않은 값, 신규 범위, 해제된 범위의 이전 값까지 오프라인 비교 가능. 자료형 해석은 분석 시점에 선택.
- 범위가 다르게 잘려도 절대 주소로 비교. 읽기 실패/short read는 미확인으로 표시하고 0으로 대체하지 않음.
- ZIP32 내보내기의 128 MiB 파일 제한을 고려하여 전체 파일 최대 96 MiB. 이보다 큰 캡처는 잘라서 성공시키지 않고 전체 거부. 읽기 실패는 요청/실제 바이트 수로 UI에 표시. 저장 공간 부족 시 실패 메시지.
- 반복 스냅샷은 연속적인 쓰기 명령 추적이 아님. 기존 단일 주소 watch 기능은 유지. 후보 확정 후 별도 추적 가능.
- 게임 모드 원시값은 알려진 루트와 대상이 범위 안에 있고 루트가 일치할 때만 기록; 모드 숫자를 미니게임 이름으로 자동 판정하지 않음.
- 기존 CSV도 ZIP에 포함되지만 이전에 누락된 정보는 복원 불가. 실제 그래픽 로그는 별도로 저장하며 기존 ZIP 내보내기 허용 범위 유지.

## 파일 형식 (little endian)

32-byte header: `WIPIMEM2` (8), group ID u64, sequence u32, stage u32, raw mode u32 (0xffffffff unknown), range count u32.
각 범위: start u32, length u32; 범위 시작부터 최대 4096 bytes 단위로 read count u32와 실제 읽은 prefix bytes. read count < requested chunk이면 나머지는 unknown. 범위는 주소순이며 중첩 없음.
24-byte footer: `WIPIEND2` (8), requested bytes u64, captured bytes u64. 전체 길이 및 footer 검증 필요.

## 로컬 분석 (Python 3.10+; 의존성 없음)

```
python minigame_snapshots.py <private_debug_zip> --address 0x1830c0:4 --address 0x17d4a0:4 --address 0x182f70:1
python minigame_snapshots.py <private_debug_zip> --diff-csv private_diff.csv
python -m unittest -v test_minigame_snapshots.py
```

`--diff-csv`는 변경된 바이트 구간만 출력하고 새/해제/읽기 실패 전환도 구분한다. 같은 그룹의 연속 저장을 비교하며 순번 누락을 경고한다. 주소 예시는 미확정 후보이고 치트 쓰기 주소로 사용하지 않는다. 분석기는 여러 스냅샷을 메모리에 로드하므로 매우 큰 ZIP에서는 한 그룹씩 별도 분석 권장.

**보안:** 원본 메모리 기록에 게임 코드/이미지/세이브 내용 등이 있을 수 있다. 기기 및 비공개 분석용 ZIP에만 저장. `.wmem`, 실제 로그, 분석 결과 CSV, 상용 게임 파일은 GitHub 공개 저장소·IPA·소스 전달 ZIP에 포함하지 않는다. 이 디렉터리에는 분석 코드와 합성 테스트만 제공.

## 변경 파일 / 빌드 담당자 전달

- Rust: `rust/wipi_core/src/minigame.rs`, `rust/wipi_core/src/session.rs` (재컴파일 필요).
- Swift: `ios/WipiEmulator/Tycoon3Diagnostics.swift`, `ios/WipiEmulator/DebugLogArchive.swift`.
- 분석 도구: `tools/minigame_snapshots.py`, `tools/test_minigame_snapshots.py`, 이 문서.
- 기존 C ABI 및 빌드 관리 파일 변경 없음. 전체 소스도 기존 저장소 위에 덮어쓸 용도이며 빌드 관리 파일은 이전 소스 패키지와 동일하게 제외되어 있음.
- Swift 문법 검사, Python 합성 데이터 테스트 수행. Rust 단위 테스트 소스 포함(이 환경에는 Rust 컴파일러 없음); Rust 컴파일, iOS 빌드, 실제 기기 수집 미검증.
