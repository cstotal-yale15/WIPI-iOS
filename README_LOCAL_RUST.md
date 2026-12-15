# WIPI iOS 로컬 Rust 사전 컴파일 재시험

기존 `macos-26-intel` + `cancel-in-progress: false` 워크플로를 기반으로 `local` 모드를 추가한 신규 재시험 패키지입니다. 삭제된 기존 PowerShell 원본의 복원본은 아닙니다. 최신 WIPI 소스의 Cargo 경로와 release-ios 설정을 사용합니다. 게임 소스나 치트 기능은 변경하지 않습니다.

## 1. 준비

1. ZIP을 풉니다. `.github/workflows/build-ipa.yml`만 기존 GitHub 저장소 `cstotal-yale15/WIPI-iOS`의 동일 경로에 덮어쓰고 커밋/푸시합니다. 로컬 저장소도 해당 커밋과 일치해야 합니다.
2. YAML 업로드로 시작되는 일반 자동 빌드는 원래대로 유지됩니다. 로컬 빌드만 시험하려면 해당 **일반 빌드**를 취소해도 됩니다. `local` 빌드 자체는 취소하지 마십시오.
3. `Build_Local_Rust.ps1`과 `Run_Local_Rust.bat`는 같은 폴더에 둡니다. 저장소 외부에 두어도 됩니다. BAT를 더블클릭하고 필요하면 로컬 Git 저장소 루트 경로를 입력합니다. 기존 Git, Rustup, Cargo 환경을 사용합니다. 추가 도구를 자동 설치하지 않습니다.

## 2. 동작

- 로컬 HEAD와 origin의 main/master가 일치하는지, 추적 중인 소스 변경 및 미추적 Rust 소스가 없는지 검사합니다. 소스가 변경된 경우 먼저 필요한 소스만 커밋/푸시하십시오. 게임 원본, 로그, 세이브, 비밀정보는 절대 올리지 마십시오.
- `cargo build --locked --profile release-ios --target aarch64-apple-ios -p wipi_ios --timings`를 실행합니다. iOS deployment target 16.0을 지정하며 기존 Cargo target을 유지합니다. Fat LTO 및 opt-level 3은 기존 Cargo 설정 그대로입니다. Apple SDK를 설치하거나 위조하지 않습니다.
- 생성 파일 두 개와 로그는 `%LOCALAPPDATA%\WIPI-LocalBuild\` 아래에 저장합니다. Rust 아카이브와 메타데이터만 GitHub Release에 전달합니다. 공개 저장소에는 이 프로젝트의 합법적인 에뮬레이터 코드로 컴파일한 라이브러리만 전달하십시오.
- 기존 `gh`가 설치되어 있고 인증된 경우, 스크립트가 `rust-local-<커밋 SHA>` prerelease에 두 파일을 올리고 `local`, `macos-26-intel`로 Actions 실행을 요청합니다. 새 설치 또는 신규 회원가입은 자동 수행하지 않습니다.
- `gh`가 없거나 인증되지 않은 경우, 로컬 컴파일까지만 성공 처리하고 브라우저 수동 업로드 안내를 출력합니다. 브라우저에서도 기존 GitHub 계정만 사용하면 됩니다.

### 브라우저 수동 업로드

1. https://github.com/cstotal-yale15/WIPI-iOS/releases/new 에서 출력된 정확한 태그 `rust-local-<커밋 SHA>`를 생성하고 Target은 해당 커밋의 main/master로 선택합니다. 이미 같은 태그 Release가 있으면 그 Release를 수정합니다.
2. `libwipi_ios.a`, `wipi-rust-manifest.json` 두 파일을 첨부하고 pre-release로 게시합니다. 스크립트가 출력한 commit과 Target이 일치하는지 확인합니다. 로그 및 다른 파일은 첨부하지 않습니다.
3. https://github.com/cstotal-yale15/WIPI-iOS/actions/workflows/build-ipa.yml 에서 Run workflow → 같은 브랜치 → `mode=local`, `runner=macos-26-intel` → Run workflow.
4. 소스가 새로 변경되면 새 커밋을 대상으로 다시 컴파일/업로드합니다. 과거 실패한 일반 빌드의 Re-run은 local 모드 시험이 아닙니다.

### 로컬 컴파일만 원하는 경우

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Build_Local_Rust.ps1 -CompileOnly
```

## 3. 성공 판정

| 위치 | 메시지 | 의미 |
|---|---|---|
| Windows | LOCAL_BUILD_OK | Cargo 및 아카이브 생성 성공 |
| Windows | LOCAL_RELEASE_UPLOAD_OK | gh로 두 파일 업로드 성공 |
| Windows | ACTION_REQUEST_OK | 실행 요청 접수 (러너 배정 성공 아님) |
| Actions | LOCAL_RUST_MANIFEST_OK | 커밋/파일 크기/SHA256/설정 정보 일치 |
| Actions | LOCAL_RUST_ARCHIVE_OK | macOS에서 ARM64 아카이브 확인 |
| Actions | LOCAL_RUST_REUSED: Cargo skipped | Xcode pre-build에서 Cargo 생략 |
| Actions | BUILD SUCCEEDED | Xcode 빌드/링크 성공 |
| Releases | WipiEmulator.ipa | 최종 unsigned IPA 게시 성공 |

`local` 모드에서 라이브러리가 없거나 검증 실패하면 Rust 전체 빌드로 자동 전환하지 않고 실패합니다. 오류의 원인을 분리하기 위한 의도적인 설계입니다. `build` 모드는 기존 일반 빌드/캐시를 유지하며 `probe`도 유지합니다. 러너 자동 취소는 비활성화되어 있습니다.

## 4. 실패 시 전달할 자료

- 로컬 실패: `%LOCALAPPDATA%\WIPI-LocalBuild\Build_*.log` 및 `Cargo_*.log`의 해당 실행 파일을 이 대화에 첨부합니다. 공개 Release에는 올리지 않습니다.
- Actions 실패: 실행의 전체 로그 ZIP을 내려받아 이 대화에 첨부합니다. 러너 배정 실패라면 Actions Annotations도 함께 보내십시오.
- 최초 로컬 성공 후 실제 IPA 설치/게임 실행까지 확인해야 합니다. 이번 패키지는 Windows PowerShell 실행 및 GitHub 실빌드가 미검증이며, 삭제된 스크립트의 특수 환경 설정이 필요했는지도 아직 확인할 수 없습니다. 로컬/러너 시간은 새 측정값으로 비교합니다.
